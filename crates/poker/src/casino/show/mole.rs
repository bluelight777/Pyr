//! Mole Money (0.18): what's dug stays dug.
//!
//! Six shafts side by side, and over each a hatch. With every spin tools fall through them: each strikes the block that's on top as often as it's good for, and goes on with what's under it. Ore pays
//! what's in it. Under every four blocks there's a chest, and it's seen from the first blow on: wood, iron, gold or diamond. Open, it pays, and the shaft goes on down to the next.
//!
//! The ground stays as it's been left, from one spin to the next and from one day to the next (each bet has its own, and each way to spin): a diamond chest that's two blocks away is still two blocks away tomorrow. So
//! there's no spin that does nothing, and nothing's told that isn't so.
//!
//! Three lamps are the lift. In the deep it's all ore and better tools, and it goes on for as long as chests are opened: three spins, and three again with every chest. Each makes all that's
//! paid down there worth once more. How the ground is down there is theirs to say, and every gallery is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 6;
/// Places over each shaft, for what falls.
pub const HATCH: usize = 3;
pub const CELLS: usize = COLS * HATCH;
/// Blocks over each chest.
pub const BLOCKS: usize = 4;

/// What lies in the hatches: column by column, each from its top.
pub type Yard = [u8; CELLS];

pub const NONE: u8 = 0;
/// One blow.
pub const SPADE: u8 = 1;
/// Two.
pub const PICK: u8 = 2;
/// Four.
pub const HAMMER: u8 = 3;
/// It blows up: so many in its own shaft, and half as many in those beside it.
pub const TNT: u8 = 4;
/// Through nearly anything.
pub const DRILL: u8 = 5;
/// Three are the lift.
pub const LAMP: u8 = 6;
const TOOLS: usize = 7;

/// How many blows each is good for.
pub const BLOWS: [u32; TOOLS] = [0, 1, 2, 4, 8, 24, 0];

/// Dirt, clay, stone; copper, silver, gold and ruby: how many blows each takes, and what's in it (hundredths of the bet).
pub const BLOCK: [(u32, u32); 7] = [(3, 0), (4, 0), (6, 0), (6, 12), (8, 30), (10, 100), (12, 300)];
/// Wood, iron, gold, diamond.
pub const KINDS: usize = 4;

/// The ground over a chest, from the top down: four sorts of it for each kind of chest.
const LAYERS: [[[u8; BLOCKS]; 4]; KINDS] = [
    [[0, 1, 0, 2], [0, 0, 3, 1], [1, 0, 2, 3], [0, 3, 1, 2]],
    [[0, 1, 2, 3], [1, 3, 2, 1], [0, 2, 4, 2], [1, 2, 3, 2]],
    [[1, 2, 4, 2], [2, 3, 2, 4], [1, 4, 5, 2], [2, 2, 4, 3]],
    [[2, 4, 2, 5], [2, 5, 4, 2], [1, 5, 2, 6], [2, 4, 5, 4]],
];
/// And down in the deep.
const DEEP: [[[u8; BLOCKS]; 4]; KINDS] = [
    [[3, 3, 3, 4], [3, 4, 3, 3], [4, 3, 3, 3], [3, 3, 4, 3]],
    [[3, 4, 3, 4], [4, 3, 4, 3], [3, 4, 4, 3], [4, 3, 3, 4]],
    [[4, 4, 4, 5], [4, 5, 4, 4], [3, 5, 4, 4], [4, 4, 5, 4]],
    [[4, 5, 4, 6], [5, 4, 6, 4], [4, 6, 5, 4], [5, 5, 4, 5]],
];

/// A shaft: which chest's at the bottom of it, the sort of ground that's over that, and how many blows it's had.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shaft {
    pub chest: u8,
    pub sort: u8,
    pub blows: u32,
    pub deep: bool,
}

impl Shaft {
    /// The blocks over the chest, from the top down.
    pub fn blocks(&self) -> [u8; BLOCKS] {
        (if self.deep { DEEP } else { LAYERS })[self.chest as usize][self.sort as usize]
    }

    /// Which block's on top now (none: it's the chest), and how many blows that's had.
    pub fn top(&self) -> (Option<usize>, u32) {
        let mut left = self.blows;
        for (i, b) in self.blocks().into_iter().enumerate() {
            let takes = BLOCK[b as usize].0;
            if left < takes {
                return (Some(i), left);
            }
            left -= takes;
        }
        (None, left)
    }

    /// How many blows it takes till the chest is open.
    pub fn takes(&self) -> u32 {
        self.blocks().into_iter().map(|b| BLOCK[b as usize].0).sum()
    }
}

/// All six.
pub type Ground = [Shaft; COLS];

/// The ground, as the machine keeps it: ten bits a shaft, and one that says there is any.
pub fn pack(g: &Ground) -> u64 {
    g.iter().enumerate().fold(1 << 62, |n, (i, s)| n | (s.chest as u64 | (s.sort as u64) << 2 | (s.blows.min(63) as u64) << 4) << (i * 10))
}

/// And as it was before that: none, if it never was, or if it's no ground there could be.
pub fn unpack(n: u64) -> Option<Ground> {
    if n >> 62 != 1 {
        return None;
    }
    let g: Ground = std::array::from_fn(|i| {
        let b = n >> (i * 10);
        Shaft { chest: (b & 3) as u8, sort: (b >> 2 & 3) as u8, blows: (b >> 4 & 63) as u32, deep: false }
    });
    g.iter().all(|s| s.blows < s.takes()).then_some(g)
}

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// How often each tool falls, by hundred-thousandths of a place: up here, with an hour of overtime, down in each of the galleries, and in each with the lift loaded.
    pub falls: [[u32; TOOLS]; 8],
    /// How often each kind of chest comes, by thousandths: up here, and in each of the galleries.
    pub chests: [[u32; KINDS]; 4],
    /// What's in each: what it pays, and how often (by thousandths).
    pub prizes: [&'static [(u32, u32)]; KINDS],
    /// Down there all of it's worth so many times as much, in each gallery.
    pub rich: [u32; 3],
    /// How many spins there are till a chest has to have been opened.
    pub lives: u32,
    /// The most there ever are.
    pub longest: u32,
    /// What a round's paid at the most, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    falls: [
        [0, 10_000, 6_400, 2_700, 700, 240, 2_088],
        [0, 15_000, 9_600, 4_050, 1_050, 360, 2_413],
        [0, 3_655, 3_655, 2_284, 548, 228, 0],
        [0, 3_681, 3_681, 2_301, 552, 230, 0],
        [0, 3_641, 3_641, 2_276, 546, 228, 0],
        [0, 3_504, 3_504, 2_190, 526, 219, 0],
        [0, 3_438, 3_438, 2_149, 516, 215, 0],
        [0, 3_215, 3_215, 2_010, 482, 201, 0],
    ],
    chests: [[640, 270, 75, 15], [780, 200, 20, 0], [520, 360, 105, 15], [300, 400, 230, 70]],
    prizes: [
        &[(15, 400), (25, 290), (40, 190), (70, 90), (120, 27), (300, 3)],
        &[(50, 340), (75, 270), (110, 210), (200, 120), (400, 48), (1_000, 12)],
        &[(150, 340), (300, 290), (450, 200), (800, 120), (1_800, 42), (5_000, 8)],
        &[(800, 380), (1_500, 290), (2_400, 200), (5_000, 100), (12_000, 26), (40_000, 4)],
    ],
    rich: [12, 8, 5],
    lives: 3,
    longest: 40,
    most: 500_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Dig", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Overtime", mark: "", says: "Half as many tools again, and more lamps.", price: 150, spins: true },
    super::Play { name: "The lift", mark: "", says: "The bonus, right away.", price: 6_000, spins: false },
    super::Play { name: "The lift, loaded", mark: "x5", says: "The bonus, with everything worth five times as much from the start.", price: 18_000, spins: false },
];

/// One thing after another, in a shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A blow, by what fell from that place of the hatch.
    Blow { by: u8 },
    /// It broke: which of the four, and what was in it.
    Breaks { block: u8, pays: u32 },
    /// The chest's open, and that's in it.
    Opens { kind: u8, prize: u32 },
    /// The shaft goes on down: what's there now.
    Goes { chest: u8, sort: u8 },
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The ground as it is before anything's dug (new, or as it was left).
    Ground { ground: Ground },
    /// The canary sings: she only does when there's something in it.
    Sings,
    /// Tools fall through the hatches.
    Fresh { yard: Yard },
    /// They dig, each in its shaft, all of them at once.
    Dig { steps: Vec<Vec<Step>> },
    /// The dynamite in that place goes off.
    Blast { from: u8, steps: Vec<Vec<Step>> },
    /// The drill in that place goes down.
    Drill { from: u8, steps: Vec<Step> },
    /// The spin's over, and what it's won (with what that's times down there).
    Over { won: u64, times: u32 },
    /// Lamps enough, here.
    Lamps { at: u32 },
    /// The lift's there: which gallery is to be said.
    Lift { times: u32 },
    /// Down they go.
    Down { way: u8, times: u32, ground: Ground },
    /// One of the spins down there begins: which it is, and how many are left with it.
    Spin { n: u32, left: u32 },
    /// Chests were opened: everything's worth that now, and there are so many spins again.
    Again { times: u32, left: u32 },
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

/// The next storey of a shaft: `of` whose chests they are (0: up here; the galleries from 1).
fn storey(r: &Rules, of: usize, d: &mut impl Draw) -> Shaft {
    Shaft { chest: pick(&r.chests[of], 1_000, d) as u8, sort: d.below(4) as u8, blows: 0, deep: of > 0 }
}

/// A whole new ground, dug into a little here and there: nobody begins at the very top.
fn fresh(r: &Rules, of: usize, d: &mut impl Draw) -> Ground {
    std::array::from_fn(|_| {
        let s = storey(r, of, d);
        Shaft { blows: d.below(s.takes()), ..s }
    })
}

/// So many blows in a shaft, by `by`: what comes of them.
fn digs(r: &Rules, of: usize, s: &mut Shaft, by: u8, blows: u32, out: &mut Vec<Step>, won: &mut u64, opened: &mut u32, d: &mut impl Draw) {
    for _ in 0..blows {
        let (block, had) = s.top();
        let i = block.expect("there's a block on top");
        let (takes, pays) = BLOCK[s.blocks()[i] as usize];
        s.blows += 1;
        out.push(Step::Blow { by });
        if had + 1 < takes {
            continue;
        }
        // (Down there it's all worth more.)
        let rich = if of == 0 { 1 } else { r.rich[of - 1] };
        let pays = pays * rich;
        *won += pays as u64;
        out.push(Step::Breaks { block: i as u8, pays });
        if i + 1 < BLOCKS {
            continue;
        }
        let list = r.prizes[s.chest as usize];
        let which = pick_prize(list, d);
        let prize = list[which].0 * rich;
        *won += prize as u64;
        *opened += 1;
        out.push(Step::Opens { kind: s.chest, prize });
        *s = storey(r, of, d);
        out.push(Step::Goes { chest: s.chest, sort: s.sort });
    }
}

fn pick_prize(list: &[(u32, u32)], d: &mut impl Draw) -> usize {
    let mut n = d.below(1_000);
    for (i, (_, w)) in list.iter().enumerate() {
        if n < *w {
            return i;
        }
        n -= w;
    }
    list.len() - 1
}

/// How a spin came out.
struct Spun {
    won: u64,
    opened: u32,
    lamps: u32,
    at: u32,
}

/// One spin. `of`: whose ground it is; `sure`: something has to be opened by it (the mole sees to that himself).
fn spin(r: &Rules, falls: usize, of: usize, ground: &mut Ground, sure: bool, times: u32, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Spun {
    let weights = &r.falls[falls];
    let some: u32 = weights.iter().sum();
    let mut yard: Yard = [NONE; CELLS];
    for y in &mut yard {
        let n = d.below(100_000);
        if n < some {
            let mut n = n;
            for (i, w) in weights.iter().enumerate() {
                if n < *w {
                    *y = i as u8;
                    break;
                }
                n -= w;
            }
        }
    }
    if sure {
        // (Where there's the least to dig, if nothing that's there would get to it.)
        let c = (0..COLS).min_by_key(|c| ground[*c].takes() - ground[*c].blows).unwrap();
        yard[c * HATCH + HATCH - 1] = DRILL;
    }
    let lamps = (0..CELLS).filter(|i| yard[*i] == LAMP).fold(0u32, |m, i| m | 1 << i);
    let (mut won, mut opened) = (0, 0);
    // What comes of it is known before it's told: she sings, or she doesn't.
    let mut told: Vec<Beat> = Vec::with_capacity(4);
    let mut steps: Vec<Vec<Step>> = vec![Vec::new(); COLS];
    for c in 0..COLS {
        for row in (0..HATCH).rev() {
            let t = yard[c * HATCH + row];
            if matches!(t, SPADE | PICK | HAMMER) {
                digs(r, of, &mut ground[c], row as u8, BLOWS[t as usize], &mut steps[c], &mut won, &mut opened, d);
            }
        }
    }
    if steps.iter().any(|s| !s.is_empty()) {
        told.push(Beat::Dig { steps });
    }
    for i in (0..CELLS).filter(|i| yard[*i] == TNT) {
        let c = i / HATCH;
        let mut steps: Vec<Vec<Step>> = vec![Vec::new(); COLS];
        for (k, blows) in [(c.checked_sub(1), BLOWS[TNT as usize] / 2), (Some(c), BLOWS[TNT as usize]), (Some(c + 1), BLOWS[TNT as usize] / 2)] {
            if let Some(k) = k.filter(|k| *k < COLS) {
                digs(r, of, &mut ground[k], (i % HATCH) as u8, blows, &mut steps[k], &mut won, &mut opened, d);
            }
        }
        told.push(Beat::Blast { from: i as u8, steps });
    }
    for i in (0..CELLS).filter(|i| yard[*i] == DRILL) {
        let mut steps = Vec::new();
        let c = i / HATCH;
        let blows = if sure { BLOWS[DRILL as usize].max(ground[c].takes() - ground[c].blows) } else { BLOWS[DRILL as usize] };
        digs(r, of, &mut ground[c], (i % HATCH) as u8, blows, &mut steps, &mut won, &mut opened, d);
        told.push(Beat::Drill { from: i as u8, steps });
    }
    let big = lamps.count_ones() >= 3 || won >= 1_000 || yard.contains(&DRILL);
    if big && of == 0 && d.below(100) < 70 {
        tape.add(|| Beat::Sings);
    }
    tape.add(|| Beat::Fresh { yard });
    for b in told {
        tape.add(|| b);
    }
    won *= times as u64;
    tape.add(|| Beat::Over { won, times });
    Spun { won, opened, lamps: lamps.count_ones(), at: lamps }
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many lamps (fewer than three: there's no lift).
    pub lamps: u32,
    /// The ground, as it's kept.
    pub kept: u64,
}

pub fn play(r: &Rules, kept: u64, overtime: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut ground = unpack(kept).unwrap_or_else(|| fresh(r, 0, d));
    tape.add(|| Beat::Ground { ground });
    let s = spin(r, usize::from(overtime), 0, &mut ground, false, 1, d, tape);
    let mut paid = s.won;
    let mut lamps = s.lamps;
    if paid >= r.most {
        (paid, lamps) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if lamps >= 3 {
        tape.add(|| Beat::Lamps { at: s.at });
        tape.add(|| Beat::Lift { times: begins(lamps) });
    }
    After { paid, lamps, kept: pack(&ground) }
}

/// What everything's worth from the start down there, with so many lamps.
pub fn begins(lamps: u32) -> u32 {
    if lamps == LOADED { 5 } else { lamps.saturating_sub(2).max(1) }
}

/// Down in the deep, in this gallery (`way`) of the three; `paid` is what the round's won before it.
pub fn down(r: &Rules, way: usize, lamps: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let mut ground = fresh(r, way + 1, d);
    let (mut times, mut left, mut paid, mut n, mut any) = (begins(lamps), r.lives, paid, 0, false);
    tape.add(|| Beat::Down { way: way as u8, times, ground });
    while left > 0 && n < r.longest {
        n += 1;
        tape.add(|| Beat::Spin { n, left });
        let s = spin(r, if lamps == LOADED { 5 } else { 2 } + way, way + 1, &mut ground, left == 1 && !any, times, d, tape);
        paid += s.won;
        left -= 1;
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
        if s.opened > 0 {
            any = true;
            times += s.opened;
            left = r.lives;
            tape.add(|| Beat::Again { times, left });
        }
    }
    paid
}

/// Lamps as the lift's been paid for, by how it was.
const BOUGHT: [u32; 2] = [3, LOADED];
/// As many as there never are.
const LOADED: u32 = 99;

/// A part of a round: the spin (or none, where the lift's been paid for); then the deep, by the way that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Lift { times: begins(with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept, ..Default::default() }
        }
        None => {
            let a = play(r, b.kept, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.lamps >= 3 { 3 } else { 0 }, with: a.lamps, kept: a.kept, ..Default::default() }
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
                "tool" => r.falls[at[0]][at[1]] = v[0],
                "lamp" => r.falls[at[0]][LAMP as usize] = v[0],
                "blows" => r.falls[at[0]].iter_mut().take(6).for_each(|f| *f = (*f * v[0] + 500) / 1_000),
                "chests" => r.chests[at[0]] = v.try_into().unwrap(),
                "rich" => r.rich = v.try_into().unwrap(),
                "lives" => r.lives = v[0],
                "only" => {}
                _ => panic!("{name}"),
            }
        }
        r
    }

    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        if play >= 2 {
            return Over { paid: down(r, way, BOUGHT[play - 2], 0, d, &mut Silent), kept, bonus: true };
        }
        let a = super::play(r, kept, play == 1, d, &mut Silent);
        let bonus = a.lamps >= 3;
        Over { paid: if bonus { down(r, way, a.lamps, a.paid, d, &mut Silent) } else { a.paid }, kept: a.kept, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        #[derive(Default)]
        struct Got {
            all: Sum,
            chests: [u64; KINDS],
            prizes: [u64; KINDS],
            ore: u64,
            lamps: [u64; 8],
            blows: u64,
        }
        for over in [false, true] {
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let a = super::play(&r, kept, over, &mut d, &mut tape);
                        kept = a.kept;
                        g.all.add(a.paid);
                        g.lamps[a.lamps.min(7) as usize] += 1;
                        let steps = tape.iter().flat_map(|b| match b {
                            Beat::Dig { steps } | Beat::Blast { steps, .. } => steps.concat(),
                            Beat::Drill { steps, .. } => steps.clone(),
                            _ => Vec::new(),
                        });
                        for s in steps {
                            match s {
                                Step::Blow { .. } => g.blows += 1,
                                Step::Breaks { pays, .. } => g.ore += pays as u64,
                                Step::Opens { kind, prize } => {
                                    g.chests[kind as usize] += 1;
                                    g.prizes[kind as usize] += prize as u64;
                                }
                                _ => {}
                            }
                        }
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.ore += a.ore;
                    g.blows += a.blows;
                    for (x, y) in g.chests.iter_mut().zip(a.chests).chain(g.prizes.iter_mut().zip(a.prizes)).chain(g.lamps.iter_mut().zip(a.lamps)) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            g.all.says(if over { "overtime" } else { "the ordinary game" });
            println!("  {:.2} blows a spin; ore {:.4}; {}", g.blows as f64 / all, g.ore as f64 / all / 100.0, (0..KINDS).map(|k| format!("{}: 1 in {:.1}, {:.2} each ({:.4})", ["wood", "iron", "gold", "diamond"][k], all / g.chests[k].max(1) as f64, g.prizes[k] as f64 / g.chests[k].max(1) as f64 / 100.0, g.prizes[k] as f64 / all / 100.0)).collect::<Vec<_>>().join("; "));
            let often: Vec<f64> = (3..8).map(|m| g.lamps[m] as f64 / all).collect();
            println!("  the lift 1 in {:.1}", 1.0 / often.iter().sum::<f64>());
            for way in 0..3 {
                let mut worth = g.all.mean();
                for (i, lamps) in [3u32, 4, 5, LOADED].into_iter().enumerate() {
                    if over && lamps == LOADED {
                        continue;
                    }
                    let mut s = Sum::default();
                    let m = n / if i == 0 { 20 } else { 100 };
                    lab::many(t, move |k| {
                        let (r, mut d, mut s) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default());
                        (0..m).for_each(|_| s.add(down(&r, way, lamps, 0, &mut d, &mut Silent)));
                        s
                    }, |a| s.and(&a));
                    worth += often.get(i).filter(|_| lamps != LOADED).copied().unwrap_or(0.0) * s.mean();
                    if i == 0 {
                        s.says(&format!("way {way}"));
                        println!("    under {}", s.low());
                    } else {
                        println!("    {lamps} lamps: {:.2} ±{:.2}", s.mean(), s.err());
                    }
                }
                println!("    all of it: {worth:.4}{}", if over { format!(" for 1.5: {:.4}", worth / 1.5) } else { String::new() });
            }
        }
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: how much falls in each of the galleries, the lamps, and how much with the lift loaded.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 20_000), rules());
        let many = |r: &Rules, half: usize, way: usize, with: u32, price: u64| {
            let (was, had) = (r.clone(), r.falls[half]);
            let x = lab::solve(&format!("gallery {way}, {with} lamps, the tools"), price as f64 * 0.0099, 0.2, 4.0, move |x| {
                let mut r = was.clone();
                r.falls[half] = had.map(|f| (f as f64 * x).round() as u32);
                lab::worth(n, move |d| down(&r, way, with, 0, d, &mut Silent))
            });
            had.map(|f| (f as f64 * x).round() as u32)
        };
        for way in 0..3 {
            r.falls[2 + way] = many(&r, 2 + way, way, 3, PLAYS[2].price);
        }
        for over in [false, true] {
            let (was, half) = (r.clone(), usize::from(over));
            let x = lab::solve(&format!("lamps, overtime {over}"), PLAYS[half].price as f64 * 0.0099, 1_000.0, 4_500.0, move |x| {
                let mut r = was.clone();
                r.falls[half][LAMP as usize] = x as u32;
                whole(&r, half, n * 40)
            });
            r.falls[half][LAMP as usize] = x.round() as u32;
        }
        for way in 0..3 {
            r.falls[5 + way] = many(&r, 5 + way, way, LOADED, PLAYS[3].price);
        }
        println!("falls {:?}", r.falls);
    }

    /// The same once they're nearly right ([`lab::near`]), so that each gallery is worth what the others are: how much falls there as the lift's bought
    /// (`SET=only=1`), with it loaded (2), and how often the lamps fall (4), each spun a few times in a row, with the lift worth what it's sold for.
    #[test]
    #[ignore]
    fn turns() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = lab::set().iter().find(|s| s.0 == "only").map_or(7, |s| s.2[0]);
        let price = |play: usize| PLAYS[play].price as f64 * 0.0099;
        for (half, way, play) in (0..6).map(|i| (2 + i, i % 3, 2 + i / 3)).filter(|(_, _, play)| what & (play - 1) as u32 != 0) {
            let (was, had) = (r.clone(), r.falls[half]);
            // (In thousandths of what falls there now.)
            let times = move |x: f64| had.map(|f| (f as f64 * x / 1000.0).round() as u32);
            let x = lab::near(&format!("gallery {way}, {}", PLAYS[play].name), price(play), 1000.0, 30.0, n, move |x, d| {
                let mut r = was.clone();
                r.falls[half] = times(x);
                down(&r, way, BOUGHT[play - 2], 0, d, &mut Silent)
            });
            r.falls[half] = times(x);
        }
        for play in (0..2).filter(|_| what & 4 != 0) {
            let (was, x) = (r.clone(), r.falls[play][LAMP as usize] as f64);
            let x = lab::near(PLAYS[play].name, price(play), x, x * 0.06, n * 20, move |x, d| {
                let mut r = was.clone();
                r.falls[play][LAMP as usize] = x as u32;
                let (mut kept, mut all) = (pack(&fresh(&r, 0, d)), 0);
                for _ in 0..8 {
                    let a = super::play(&r, kept, play == 1, d, &mut Silent);
                    all += a.paid + if a.lamps >= 3 { (PLAYS[2].price as u64 * 99 + 50) / 100 } else { 0 };
                    kept = a.kept;
                }
                all / 8
            });
            r.falls[play][LAMP as usize] = x.round() as u32;
        }
        println!("falls {:?}", r.falls);
    }

    /// What a spin of that kind comes to, the lift and all, by the average of the three.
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

    /// The ground's kept and comes back as it was, whatever it is; and what never was any isn't taken for one.
    #[test]
    fn the_ground_is_kept() {
        let mut d = Quick(3);
        for _ in 0..2_000 {
            let g = fresh(&RULES, 0, &mut d);
            assert_eq!(unpack(pack(&g)), Some(g));
        }
        assert!(unpack(0).is_none() && unpack(5).is_none() && unpack(u64::MAX).is_none() && unpack(1 << 62 | 63 << 4).is_none());
        for (all, deep) in [(LAYERS, false), (DEEP, true)] {
            for (chest, sorts) in all.iter().enumerate() {
                for sort in 0..sorts.len() {
                    let s = Shaft { chest: chest as u8, sort: sort as u8, blows: 0, deep };
                    assert!(s.takes() < 63, "{s:?}");
                }
            }
        }
    }

    /// What's told of a round is all there was: the blows, one after another, dig the ground there was into the ground there is; what broke and what was opened is what's paid; and a chest is opened when there's
    /// nothing over it any more, and not before.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut kept, mut seen) = (0u64, [0; 5]);
        for n in 0..6_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let a = super::play(&RULES, kept, n % 3 == 1, &mut d, &mut tape);
            let mut paid = a.paid;
            let (mut ground, mut won, mut sum, mut rich) = ([Shaft::default(); COLS], 0u64, 0u64, 1);
            if n % 40 == 0 {
                paid = down(&RULES, (n / 40 % 3) as usize, [3, 4, 5, LOADED][(n / 40 % 4) as usize], a.paid, &mut d, &mut tape);
            }
            let first = tape.iter().position(|b| matches!(b, Beat::Down { .. })).unwrap_or(tape.len());
            for (at, b) in tape.iter().enumerate() {
                if let Beat::Down { way, .. } = b {
                    rich = RULES.rich[*way as usize];
                }
                let mut goes = |c: usize, steps: &[Step], ground: &mut Ground| {
                    for s in steps {
                        match *s {
                            Step::Blow { by } => {
                                assert!((by as usize) < HATCH);
                                ground[c].blows += 1;
                            }
                            Step::Breaks { block, pays } => {
                                let b = ground[c].blocks();
                                let over: u32 = b[..=block as usize].iter().map(|b| BLOCK[*b as usize].0).sum();
                                assert_eq!((ground[c].blows, BLOCK[b[block as usize] as usize].1 * rich), (over, pays));
                                won += pays as u64;
                            }
                            Step::Opens { kind, prize } => {
                                assert_eq!((ground[c].blows, ground[c].chest), (ground[c].takes(), kind));
                                won += prize as u64;
                                seen[kind as usize] += 1;
                            }
                            Step::Goes { chest, sort } => ground[c] = Shaft { chest, sort, blows: 0, deep: ground[c].deep },
                        }
                    }
                };
                match b {
                    Beat::Ground { ground: g } | Beat::Down { ground: g, .. } => ground = *g,
                    Beat::Dig { steps } | Beat::Blast { steps, .. } => steps.iter().enumerate().for_each(|(c, s)| goes(c, s, &mut ground)),
                    Beat::Drill { from, steps } => goes(*from as usize / HATCH, steps, &mut ground),
                    Beat::Over { won: w, times } => {
                        assert_eq!(*w, won * *times as u64, "{n}");
                        sum += *w;
                        won = 0;
                        if at < first {
                            assert_eq!(pack(&ground), a.kept, "{n}: what's left is what's kept");
                        }
                    }
                    Beat::Again { .. } => seen[4] += 1,
                    _ => {}
                }
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            kept = a.kept;
        }
        assert!(seen[0] > 500 && seen[1] > 200 && seen[2] > 30 && seen[3] > 5 && seen[4] > 200, "{seen:?}");
    }

    /// Down there nobody goes home with nothing: by the third spin a chest has been opened; and every one opened is three spins more, and all worth once more.
    #[test]
    fn a_chest_is_three_spins_more() {
        for n in 0..3_000u64 {
            let mut d = Quick(n * 31 + 5);
            let mut tape = Vec::new();
            down(&RULES, (n % 3) as usize, 3, 0, &mut d, &mut tape);
            let (mut left, mut times, mut opened) = (0, 1, 0);
            for b in &tape {
                match b {
                    Beat::Spin { left: l, .. } => {
                        assert!(left == 0 || *l == left - 1 || opened > 0, "{l} after {left}");
                        (left, opened) = (*l, 0);
                    }
                    Beat::Dig { steps } | Beat::Blast { steps, .. } => opened += steps.concat().iter().filter(|s| matches!(s, Step::Opens { .. })).count() as u32,
                    Beat::Drill { steps, .. } => opened += steps.iter().filter(|s| matches!(s, Step::Opens { .. })).count() as u32,
                    Beat::Over { times: t, .. } => assert_eq!(*t, times),
                    Beat::Again { times: t, left: l } => {
                        assert_eq!((*t, *l), (times + opened, RULES.lives));
                        times = *t;
                    }
                    _ => {}
                }
            }
            assert!(times > 1, "{n}: nothing was opened");
        }
    }

    /// How close it really is, played by the hundred million ([`lab::Proved`]). (Out of 320 million rounds of each way for the two that are spun, and 8 million for each of the others.)
    const PROVED: Proved = Proved("55ec13ef59147d11", &[0.99047, 0.98977, 0.98973, 0.98975]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {BLOWS:?} {BLOCK:?} {LAYERS:?} {DEEP:?} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
