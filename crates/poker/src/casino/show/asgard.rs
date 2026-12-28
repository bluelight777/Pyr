//! Fortune of Asgard (0.18; Blue, Dec 27: "a modern ways game", with "3 Jackpots the Grand, the Major, and the Mini"): three gods to call on, and a golden bridge to the jackpots.
//!
//! Six reels of four places. Three alike on the first three reels pay, or more on more, for every way there is through them; and some symbols come as a pair, so there are more ways one spin than the next.
//! Which god fights is the player's to say before any spin, and costs nothing: Thor splits reels that have won in two, and each one doubles what they've won; Loki has the first reels spin in step, copies of
//! one another; Freya turns whole reels wild, one after another. One of them does it often and it's small, another seldom and it's enormous, and what that's worth is the same.
//!
//! The stones that lie on symbols now and then are set in the gods' shields, five to each. Most are of the colour of the god who's fighting, so which god to call is something to plan; one for a shield that's
//! full pays what a stone is worth. With all fifteen set the bridge stands, in that very spin, and the Mini's theirs at the foot of it: to be taken, or to be walked on with. At every step there are three
//! shields to step on, and one of them breaks. Halfway is the Major, at the far end the Grand; whoever falls is carried home with a purse. To take it or to walk on is worth the same at every step
//! ([`WORTH`]). But the three jackpots grow with every spin that anybody makes at that bet ([`GROWS`]), and whoever takes one takes what the smaller ones have grown by as well: so there's something in
//! walking on, and the more of it the longer nobody has.
//!
//! Three horns are the feast in Valhalla: whichever god's asked to it, what they do stays done. Every one of the three is worth the same, and the last spin always wins.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::{Stand, Tape};

pub const REELS: usize = 6;
pub const ROWS: usize = 4;
pub const CELLS: usize = REELS * ROWS;

/// What lies where, or how many of it: reel by reel, each from its top.
pub type Grid = [u8; CELLS];
/// Some of the places.
pub type Places = u32;

pub const HELM: u8 = 0;
pub const RAVENS: u8 = 1;
pub const WOLF: u8 = 2;
pub const APPLE: u8 = 3;
pub const SHIP: u8 = 4;
pub const SHIELD: u8 = 5;
pub const AXE: u8 = 6;
pub const TANKARD: u8 = 7;
/// How many of them pay.
pub const KINDS: usize = 8;
/// The World Tree goes for any of those (never on the first reel).
pub const TREE: u8 = 8;
/// One to a reel at the most: three are the feast.
pub const HORN: u8 = 9;

pub const THOR: usize = 0;
pub const LOKI: usize = 1;
pub const FREYA: usize = 2;
pub const GODS: [&str; 3] = ["Thor", "Loki", "Freya"];

/// At her feast Freya's trees spread by so many places.
pub const SPREADS: usize = ROWS / 2;

/// So many stones to a shield.
pub const STONES: u8 = 5;

/// What three, four, five and six of each pay for every way through them, in hundredths of the bet.
pub const PAYS: [[u32; 4]; KINDS] = [[12, 20, 40, 90], [9, 15, 28, 60], [7, 12, 22, 45], [6, 9, 17, 35], [5, 7, 12, 24], [4, 6, 9, 18], [3, 5, 7, 14], [3, 4, 6, 12]];

/// So many steps over the bridge.
pub const STEPS: usize = 12;
/// What's in hand at its foot and after each step, in hundredths of the bet. Two of the three shields hold, and a fall pays [`FALL`]: whether to take it or to walk on is worth the same at every one.
pub const WORTH: [u64; STEPS + 1] = [1_000, 1_400, 2_000, 2_900, 4_250, 6_275, 9_313, 13_869, 20_703, 30_955, 46_332, 69_398, 103_997];
pub const FALL: u64 = 200;
/// From which step on each of the jackpots is in hand: the Mini, the Major, the Grand.
pub const GATES: [usize; 3] = [0, 6, 12];
/// Shields to step on.
pub const SHIELDS: u8 = 3;

/// What each jackpot grows by with a spin, in ten-thousandths of its bet.
pub const GROWS: [u64; 3] = [200, 50, 50];

/// What the three jackpots have grown by, in hundredths of the bet: by how many spins have been made at that bet since each was last taken. Whoever takes one has the smaller ones' with it.
pub fn grown(since: [u64; 3]) -> [u64; 3] {
    let mut all = 0;
    std::array::from_fn(|i| {
        all += since[i] * GROWS[i];
        all / 100
    })
}

/// So many spins since each was last taken that jackpot `j`'s grown by just these chips.
pub fn since_for(bet: u64, j: usize, chips: u64) -> [u64; 3] {
    // (The Mini's grow by an even number of hundredths; an odd one's the Major's or the Grand's doing.)
    let much = (chips * 100 + bet / 2) / bet.max(1);
    [much / 2, if j == 1 { much % 2 * 2 } else { 0 }, if j == 2 { much % 2 * 2 } else { 0 }]
}

/// Which jackpot's in hand after so many steps.
pub fn jackpot(step: usize) -> usize {
    GATES.iter().rposition(|g| *g <= step).unwrap_or(0)
}

/// What's in hand after so many steps, in chips: that step's prize, and on top of it what its jackpot has grown by. (Each to the nearest chip by itself, as they're paid.)
pub fn in_hand(bet: u64, step: usize, since: [u64; 3]) -> u64 {
    super::chips(bet, WORTH[step]) + super::chips(bet, grown(since)[jackpot(step)])
}

/// What each jackpot stands at, in chips: the Mini, the Major, the Grand.
pub fn prizes(bet: u64, since: [u64; 3]) -> [u64; 3] {
    GATES.map(|step| in_hand(bet, step, since))
}

/// What a round is called whose last word was said on the bridge ([`Stand::tale`]: the jackpots are 1 to 3).
pub const TALES: [&str; 4] = ["the Mini", "the Major", "the Grand", "the golden bridge"];
const FELL: u8 = 4;

/// A way to feast: whose, and how many spins.
#[derive(Clone, Copy, Debug)]
pub struct Feast {
    pub name: &'static str,
    pub spins: u32,
    /// So many more for every horn beyond the third.
    pub each: u32,
}

pub const FEASTS: [Feast; 3] = [
    Feast { name: "Thor's feast", spins: 10, each: 2 },
    Feast { name: "Loki's feast", spins: 8, each: 2 },
    Feast { name: "Freya's feast", spins: 6, each: 1 },
];

impl Feast {
    /// How many spins it is with so many horns.
    pub fn with(&self, horns: u32) -> u32 {
        self.spins + self.each * horns.saturating_sub(3)
    }
}

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 4]; KINDS],
    /// How often each kind comes.
    pub falls: [u32; KINDS],
    /// How often it's the World Tree, in every 100,000 places (but the first reel's).
    pub trees: u32,
    /// How many of 1,000 places have the same as the one above; and on the first of those reels that spin in step.
    pub stacks: [u32; 2],
    /// How many of 1,000 come as a pair; and how many reels of 1,000 have nothing but pairs.
    pub pairs: u32,
    pub full: u32,
    /// How often there's a horn on a reel, of 100,000: as it's played, and at the feast.
    pub horns: [u32; 2],
    /// How many of 100,000 spins have a stone in them.
    pub stones: u32,
    /// Of 100 stones, so many are the colour of the god who's fighting (the others share what's left).
    pub own: u32,
    /// What a stone pays for a shield that's full, in hundredths of the bet.
    pub spare: u64,
    /// Thor's first strike on a win, of 100,000; and of 1,000 how often there's another after it: the second, the third...
    pub strike: u32,
    pub strikes: [u32; REELS - 1],
    /// How many of 100,000 spins Loki has a hand in; and how often it's the first two reels, three, four, five, or all of them that spin in step.
    pub steps: u32,
    pub linked: [u32; REELS - 1],
    /// How many of 100,000 spins Freya rides in; and of 1,000 how often she goes on to the next reel: from the second to the third...
    pub rides: u32,
    pub further: [u32; REELS - 2],
    /// The feast's: how often of 10,000 Thor strikes after a win, one more reel falls into step, and the trees spread.
    pub feast: [u32; 3],
    /// And how many of 1,000 come as a pair at the golden one, by whose it is.
    pub golden: [u32; 3],
    /// The feast's no longer than this.
    pub longest: u32,
    /// The most a round pays, in hundredths of the bet (what a jackpot's grown by comes on top).
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [8, 9, 10, 12, 13, 15, 16, 17],
    trees: 2_200,
    stacks: [330, 120],
    pairs: 100,
    full: 60,
    horns: [5_600, 4_000],
    stones: 12_500,
    own: 60,
    spare: 67,
    strike: 36_288,
    strikes: [250, 250, 300, 350, 400],
    steps: 9_919,
    linked: [7_060, 2_470, 395, 62, 13],
    rides: 2_509,
    further: [250, 240, 140, 110],
    feast: [6_713, 1_675, 2_464],
    golden: [348, 383, 579],
    longest: 40,
    most: 2_500_000,
};

/// How it's played, and what each costs. (The three spins are the three gods: whoever's called, it's a spin.)
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Thor", mark: "", says: "He splits reels that have won, and doubles what they won: often, and small.", price: 100, spins: true },
    super::Play { name: "Loki", mark: "", says: "He has the first reels spin in step, two of them or all six.", price: 100, spins: true },
    super::Play { name: "Freya", mark: "", says: "She turns whole reels wild: seldom, and enormous.", price: 100, spins: true },
    super::Play { name: "The feast", mark: "", says: "The bonus, right away.", price: 7_500, spins: false },
    super::Play { name: "The golden feast", mark: "HOT", says: "The bonus, with symbols in pairs far more often.", price: 20_000, spins: false },
];
const FEAST: usize = 3;
const GOLDEN: usize = 4;

/// The stones in the three shields, as they're kept: red, green, blue.
pub fn unpack(kept: u64) -> [u8; 3] {
    [0, 1, 2].map(|i| ((kept / 6u64.pow(i)) % 6) as u8)
}

pub fn pack(held: [u8; 3]) -> u64 {
    held[0] as u64 + held[1] as u64 * 6 + held[2] as u64 * 36
}

/// One kind that pays: what, on so many reels, by so many ways, and what that comes to in hundredths of the bet.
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
    /// Loki has a hand in it: the first so many reels are going to spin in step.
    Steps { reels: u8 },
    /// The reels stop: what's there, how many of each there are in its place, and how many of the first reels are copies of one another.
    Reels { grid: Grid, of: Grid, linked: u8 },
    /// Freya rides over the reels: so many places are wild from the second reel on, each reel's from its top.
    Rides { places: u8, grid: Grid, of: Grid },
    /// What wins, and what it pays.
    Wins { wins: Vec<Win>, at: Places, paid: u64 },
    /// Thor strikes a reel that's won: all of it's double, and this is what wins now, and pays (instead of what it did).
    Strikes { reel: u8, of: Grid, wins: Vec<Win>, paid: u64 },
    /// A stone lies there, and it's set in its shield: so many are in the three of them now. (`spare`: that one was full, and it's paid for.)
    Stone { at: u8, god: u8, held: [u8; 3], spare: u64 },
    /// Horns enough.
    Horns { at: Places },
    /// The feast's about to begin: whose is to be said.
    Feast { golden: bool, horns: u32 },
    /// That god's, then.
    Sits { god: u8, golden: bool, spins: u32 },
    /// One of its spins is about to begin: how many come after it, and what's done and stays done. (Thor: which reels are split. Loki: how many are in step. Freya: how many places are wild.)
    Turn { left: u32, last: bool, split: u8, linked: u8, wild: u8 },
    /// Horns at the feast: a spin more for each.
    Toast { at: Places, left: u32 },
    /// It's over, and what it's come to.
    Over { won: u64 },
    /// All fifteen are set: the bridge stands, and the Mini's in hand.
    Bridge,
    /// The shield they've stepped on, and the one that would have broken: if it's another one, so many steps are behind them.
    Step { on: u8, broke: u8, step: u8 },
    /// It was that one. They're carried home, with that.
    Falls { from: u8, paid: u64 },
    /// It's taken, after so many steps: that jackpot (0 the Mini), for that much and what it's grown by.
    Takes { step: u8, jackpot: u8, paid: u64 },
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
    grid.iter().enumerate().fold(0, |m, (i, g)| m | u32::from(f(*g)) << i)
}

/// How many ways there are through the reels.
pub fn ways(of: &Grid) -> u32 {
    of.chunks(ROWS).map(|r| r.iter().map(|n| *n as u32).sum::<u32>()).product()
}

/// What pays, from the first reel on, and where it lies.
pub fn wins(pays: &[[u32; 4]; KINDS], grid: &Grid, of: &Grid) -> ([Win; KINDS], usize, Places) {
    // (How many of each there are on every reel, and how many are wild.)
    let mut on = [[0u32; KINDS + 1]; REELS];
    for i in 0..CELLS {
        if grid[i] <= TREE {
            on[i / ROWS][grid[i] as usize] += of[i] as u32;
        }
    }
    let (mut out, mut n, mut at) = ([Win::default(); KINDS], 0, 0);
    for k in 0..KINDS {
        let (mut reels, mut ways) = (0, 1u32);
        while reels < REELS {
            let here = on[reels][k] + on[reels][TREE as usize];
            if here == 0 {
                break;
            }
            (reels, ways) = (reels + 1, ways * here);
        }
        if reels >= 3 {
            out[n] = Win { kind: k as u8, reels: reels as u8, ways, pays: pays[k][reels - 3] as u64 * ways as u64 };
            n += 1;
            at |= grid[..reels * ROWS].iter().enumerate().fold(0, |m, (i, s)| m | u32::from(*s == k as u8 || *s == TREE) << i);
        }
    }
    (out, n, at)
}

fn sum(all: &[Win]) -> u64 {
    all.iter().map(|w| w.pays).sum()
}

/// The reels as they are in the middle of a spin.
struct Stage<'a> {
    r: &'a Rules,
    grid: Grid,
    /// How many there are in each place.
    of: Grid,
    /// Which reels are split.
    split: u8,
    pairs: u32,
    horns: u32,
}

impl<'a> Stage<'a> {
    fn new(r: &'a Rules, pairs: u32, horns: u32) -> Stage<'a> {
        Stage { r, grid: [TANKARD; CELLS], of: [1; CELLS], split: 0, pairs, horns }
    }

    /// The reels spin and stop, the first `linked` of them as copies of one another. (No horn ever lies on those.)
    fn spins(&mut self, linked: usize, d: &mut impl Draw) {
        for reel in 0..REELS {
            let on = reel * ROWS;
            if reel > 0 && reel < linked {
                self.grid.copy_within(..ROWS, on);
                self.of.copy_within(..ROWS, on);
                continue;
            }
            let full = d.below(1_000) < self.r.full;
            for i in on..on + ROWS {
                self.grid[i] = if i > on && d.below(1_000) < self.r.stacks[usize::from(reel < linked)] {
                    self.grid[i - 1]
                } else if reel > 0 && d.below(100_000) < self.r.trees {
                    TREE
                } else {
                    pick(&self.r.falls, d) as u8
                };
                self.of[i] = if full || d.below(1_000) < self.pairs { 2 } else { 1 };
            }
            if self.horns > 0 && reel >= linked && d.below(100_000) < self.horns {
                let i = on + d.below(ROWS as u32) as usize;
                (self.grid[i], self.of[i]) = (HORN, 1);
            }
        }
        let split = self.split;
        (0..REELS).filter(|r| split & 1 << r != 0).for_each(|reel| self.doubles(reel));
    }

    fn doubles(&mut self, reel: usize) {
        for i in reel * ROWS..(reel + 1) * ROWS {
            self.of[i] *= if self.grid[i] == HORN { 1 } else { 2 };
        }
    }

    /// So many places from the second reel on are wild: one tree in each (but a horn's a horn).
    fn wild(&mut self, places: usize) {
        for i in ROWS..ROWS + places {
            if self.grid[i] != HORN {
                (self.grid[i], self.of[i]) = (TREE, 1);
            }
        }
    }

    /// A tree on the second reel and one on the third, wherever there's none: whatever's on the first wins with that.
    fn grows(&mut self, from: usize, d: &mut impl Draw) {
        for reel in from.max(1)..3 {
            let i = reel * ROWS + d.below(ROWS as u32) as usize;
            self.grid[i] = TREE;
        }
    }

    /// What wins, and what Thor makes of it, if he's here: `first` of 100,000 for his first strike. How much it pays.
    fn pays(&mut self, first: u32, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
        let (mut all, mut n, at) = wins(&self.r.pays, &self.grid, &self.of);
        if n == 0 {
            return 0;
        }
        let mut paid = sum(&all[..n]);
        tape.add(|| Beat::Wins { wins: all[..n].to_vec(), at, paid });
        let mut struck = 0;
        while struck < REELS && paid < self.r.most {
            let again = if struck == 0 { d.below(100_000) < first } else { d.below(1_000) < self.r.strikes[struck - 1] };
            // (A reel that the best of it goes through, and that isn't split yet.)
            let best = all[..n].iter().max_by_key(|w| w.pays).map_or(0, |w| w.reels as usize);
            let left = (0..best).filter(|r| self.split & 1 << r == 0).count();
            if !again || left == 0 {
                break;
            }
            let nth = d.below(left as u32) as usize;
            let reel = (0..best).filter(|r| self.split & 1 << r == 0).nth(nth).unwrap_or(0);
            self.split |= 1 << reel;
            self.doubles(reel);
            (all, n, _) = wins(&self.r.pays, &self.grid, &self.of);
            paid = sum(&all[..n]);
            tape.add(|| Beat::Strikes { reel: reel as u8, of: self.of, wins: all[..n].to_vec(), paid });
            struck += 1;
        }
        paid
    }

    fn told(&self, linked: usize, tape: &mut impl Tape<Beat>) {
        tape.add(|| Beat::Reels { grid: self.grid, of: self.of, linked: linked as u8 });
    }
}

/// The next part hangs on this ([`Stand::with`]): how many horns, whether it's the golden feast; or that it's the bridge, and how many steps are behind them.
const GOLD: u32 = 1 << 4;
const BRIDGE: u32 = 1 << 8;

/// Where a round stands with the feast still to come.
fn asks(paid: u64, golden: bool, horns: u32, kept: u64, tape: &mut impl Tape<Beat>) -> Stand {
    tape.add(|| Beat::Feast { golden, horns });
    Stand { paid, asks: FEASTS.len() as u8, with: horns | if golden { GOLD } else { 0 }, kept, ..Default::default() }
}

/// And where it stands on the bridge: what's in hand is theirs, unless they walk on. (Said: 0 to take it, 1 to 3 for the shield to step on.)
fn stands(paid: u64, step: usize, kept: u64) -> Stand {
    Stand { paid, aboard: WORTH[step], asks: 1 + SHIELDS, with: BRIDGE | step as u32, kept, ..Default::default() }
}

/// How many steps are behind them, if a round stands on the bridge.
pub fn on_the_bridge(s: &Stand) -> Option<usize> {
    (s.asks > 0 && s.with & BRIDGE != 0).then_some((s.with & 0xf) as usize)
}

fn ends(r: &Rules, paid: u64, kept: u64, tape: &mut impl Tape<Beat>) -> Stand {
    if paid >= r.most {
        tape.add(|| Beat::Most);
    }
    Stand { paid: paid.min(r.most), kept, ..Default::default() }
}

/// How a round begins: a spin, with that god; or the feast that's been bought.
pub fn starts(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    if play >= FEAST {
        return asks(0, play == GOLDEN, 3, kept, tape);
    }
    let mut s = Stage::new(r, r.pairs, r.horns[0]);
    let linked = if play == LOKI && d.below(100_000) < r.steps { 2 + pick(&r.linked, d) } else { 0 };
    if linked > 0 {
        tape.add(|| Beat::Steps { reels: linked as u8 });
    }
    s.spins(linked, d);
    s.told(linked, tape);
    if play == FREYA && d.below(100_000) < r.rides {
        let mut reels = 1;
        while reels < REELS - 1 && d.below(1_000) < r.further[reels - 1] {
            reels += 1;
        }
        s.wild(reels * ROWS);
        tape.add(|| Beat::Rides { places: (reels * ROWS) as u8, grid: s.grid, of: s.of });
    }
    let mut paid = s.pays(if play == THOR { r.strike } else { 0 }, d, tape);
    let horns = places(&s.grid, |x| x == HORN);
    if horns.count_ones() >= 3 {
        if paid >= r.most {
            return ends(r, paid, kept, tape);
        }
        tape.add(|| Beat::Horns { at: horns });
        return asks(paid, false, horns.count_ones(), kept, tape);
    }
    let mut held = unpack(kept);
    if d.below(100_000) < r.stones {
        let n = d.below(100);
        let god = if n < r.own { play } else { (play + 1 + ((n - r.own) * 2 / (100 - r.own)) as usize) % 3 };
        // (On a symbol that pays or a tree: there are always some.)
        let on = places(&s.grid, |x| x != HORN);
        let nth = d.below(on.count_ones()) as usize;
        let at = (0..CELLS).filter(|i| on & 1 << i != 0).nth(nth).unwrap_or(0) as u8;
        let spare = if held[god] < STONES {
            held[god] += 1;
            0
        } else {
            r.spare
        };
        paid += spare;
        tape.add(|| Beat::Stone { at, god: god as u8, held, spare });
        if held == [STONES; 3] && paid < r.most {
            tape.add(|| Beat::Bridge);
            return stands(paid, 0, 0);
        }
    }
    ends(r, paid, pack(held), tape)
}

/// The feast, this god's; `paid` is what the round's won before it.
pub fn feast(r: &Rules, god: usize, golden: bool, horns: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let mut left = FEASTS[god].with(horns);
    let mut s = Stage::new(r, if golden { r.golden[god] } else { r.pairs }, r.horns[1]);
    tape.add(|| Beat::Sits { god: god as u8, golden, spins: left });
    // (Loki begins with two reels in step, Freya with one that's wild; and that spreads half a reel at a time.)
    let (mut linked, mut wild) = (if god == LOKI { 2 } else { 0 }, if god == FREYA { ROWS } else { 0 });
    let (mut won, mut sat) = (0, 0);
    while left > 0 && paid + won < r.most {
        (left, sat) = (left - 1, sat + 1);
        let last = left == 0;
        if sat > 1 {
            if god == LOKI && linked < REELS && d.below(10_000) < r.feast[LOKI] {
                linked += 1;
            }
            if god == FREYA && wild < CELLS - ROWS && d.below(10_000) < r.feast[FREYA] {
                wild += SPREADS;
            }
        }
        tape.add(|| Beat::Turn { left, last, split: s.split, linked: linked as u8, wild: wild as u8 });
        if last {
            s.horns = 0;
        }
        s.spins(linked, d);
        if last {
            s.grows(linked.max(1 + wild / ROWS), d);
        }
        s.told(linked, tape);
        if wild > 0 {
            s.wild(wild);
            tape.add(|| Beat::Rides { places: wild as u8, grid: s.grid, of: s.of });
        }
        won += s.pays(if god == THOR { r.feast[THOR] * 10 } else { 0 }, d, tape);
        let toast = places(&s.grid, |x| x == HORN);
        let more = toast.count_ones().min(r.longest.saturating_sub(sat + left));
        if !last && more > 0 {
            left += more;
            tape.add(|| Beat::Toast { at: toast, left });
        }
    }
    tape.add(|| Beat::Over { won });
    if paid + won >= r.most {
        tape.add(|| Beat::Most);
    }
    (paid + won).min(r.most)
}

/// On the bridge: it's taken, or a shield's stepped on. Which one breaks has nothing to do with which is chosen.
fn walks(s: Stand, said: u8, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    let step = ((s.with & 0xf) as usize).min(STEPS);
    let taken = |step: usize, tape: &mut _| {
        let (jackpot, paid) = (jackpot(step), WORTH[step]);
        Tape::add(tape, || Beat::Takes { step: step as u8, jackpot: jackpot as u8, paid });
        Stand { paid: s.paid + paid, kept: s.kept, tale: 1 + jackpot as u8, ..Default::default() }
    };
    if said == 0 {
        return taken(step, tape);
    }
    let (on, broke) = (said - 1, d.below(SHIELDS as u32) as u8);
    if on == broke {
        tape.add(|| Beat::Step { on, broke, step: step as u8 });
        tape.add(|| Beat::Falls { from: step as u8, paid: FALL });
        return Stand { paid: s.paid + FALL, kept: s.kept, tale: FELL, ..Default::default() };
    }
    let step = (step + 1).min(STEPS);
    tape.add(|| Beat::Step { on, broke, step: step as u8 });
    if step == STEPS {
        return taken(step, tape);
    }
    stands(s.paid, step, s.kept)
}

/// And how it goes on, by what's been said.
pub fn goes_on(r: &Rules, s: Stand, said: u8, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    if s.with & BRIDGE != 0 {
        return walks(s, said, d, tape);
    }
    Stand { paid: feast(r, said as usize, s.with & GOLD != 0, s.with & 0xf, s.paid, d, tape), kept: s.kept, ..Default::default() }
}

pub(super) fn part(b: &super::Bet, next: Option<(Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> Stand {
    match next {
        None => starts(&RULES, b.play as usize, b.kept, d, tape),
        Some((s, said)) => goes_on(&RULES, s, said, d, tape),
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
                "trees" => r.trees = v[0],
                "stacks" => r.stacks = v.try_into().unwrap(),
                "pairs" => r.pairs = v[0],
                "full" => r.full = v[0],
                "horns" => r.horns = v.try_into().unwrap(),
                "stones" => r.stones = v[0],
                "strike" => r.strike = v[0],
                "strikes" => r.strikes = v.try_into().unwrap(),
                "steps" => r.steps = v[0],
                "linked" => r.linked = v.try_into().unwrap(),
                "rides" => r.rides = v[0],
                "further" => r.further = v.try_into().unwrap(),
                "feast" => r.feast = v.try_into().unwrap(),
                "golden" => r.golden = v.try_into().unwrap(),
                _ => panic!("{name}"),
            }
        }
        r
    }

    /// Six reels, each from its top: a letter for each kind (a capital for a pair), `*` for a tree and `!` for a horn.
    fn lies(reels: [&str; REELS]) -> (Grid, Grid) {
        let all: Vec<char> = reels.iter().flat_map(|r| r.chars()).collect();
        let grid = std::array::from_fn(|i| match all[i] {
            '*' => TREE,
            '!' => HORN,
            c => "hrwasdxt".find(c.to_ascii_lowercase()).unwrap() as u8,
        });
        (grid, std::array::from_fn(|i| 1 + u8::from(all[i].is_ascii_uppercase())))
    }

    /// Three alike on the first three reels or more on more, for every way through them: a pair is two, a tree goes for any of them, and a horn for none.
    #[test]
    fn what_pays() {
        let pays = |reels| {
            let (grid, of) = lies(reels);
            let (all, n, at) = wins(&PAYS, &grid, &of);
            (all[..n].to_vec(), at, ways(&of))
        };
        assert_eq!(pays(["hrwa", "hsdx", "htts", "rrra", "wwww", "hhhh"]), (vec![Win { kind: HELM, reels: 3, ways: 1, pays: 12 }], 0b1_0001_0001, 4_096));
        // Two, a pair, three and one: twelve ways over four reels. And with a pair in it there's a way or a thousand more.
        let (all, at, ways) = pays(["hhrw", "Hsdx", "hhha", "htta", "rrww", "tttt"]);
        assert_eq!((all, at, ways), (vec![Win { kind: HELM, reels: 4, ways: 12, pays: 240 }], 0b0001_0111_0001_0011, 5_120));
        let (all, ..) = pays(["aaas", "*xxd", "s*tt", "rrrr", "aaaa", "ssss"]);
        assert_eq!(all, [Win { kind: APPLE, reels: 3, ways: 3, pays: 18 }, Win { kind: SHIP, reels: 3, ways: 2, pays: 10 }]);
        assert_eq!(pays(["!tta", "!tta", "!wwh", "!tta", "!tta", "!tta"]).0, []);
        let (all, _, ways) = pays(["TTTT", "****", "TTTT", "TTTT", "TTTT", "TTTT"]);
        assert_eq!((all, ways), (vec![Win { kind: TANKARD, reels: 6, ways: 8u32.pow(5) * 4, pays: 12 * 8u64.pow(5) * 4 }], 8u32.pow(5) * 4));
    }

    /// To take what's in hand or to walk on is worth the same at every step (to a fifth of a hundredth), and whichever shield they step on, one time in three it breaks.
    #[test]
    fn every_step_is_a_fair_one() {
        for (i, w) in WORTH.windows(2).enumerate() {
            let on = (w[1] * (SHIELDS as u64 - 1) + FALL) as f64 / SHIELDS as f64;
            assert!((on / w[0] as f64 - 1.0).abs() < 0.002, "from step {i}: {} in hand, or {on:.1} on the average", w[0]);
        }
        assert_eq!([0, 5, 6, 11, 12].map(jackpot), [0, 0, 1, 1, 2]);
        for said in 1..=SHIELDS {
            let mut d = Quick(said as u64);
            let fell = (0..60_000).filter(|_| walks(stands(0, 3, 0), said, &mut d, &mut Silent).asks == 0).count() as f64 / 60_000.0;
            assert!((fell - 1.0 / 3.0).abs() < 0.008, "shield {said} breaks {fell:.3} of the time");
        }
        // What they've grown by: whoever takes one has the smaller ones' with it.
        assert_eq!(grown([100, 100, 100]), [200, 250, 300]);
        assert_eq!(grown([0, 400, 1_000]), [0, 200, 700]);
    }

    /// The stones are kept as they lie, and however they're gathered each of them is worth the same: always for the same god, or for whichever shield wants them most. (That one's bridge stands sooner, and
    /// has fewer to spare on the way.)
    #[test]
    fn a_stone_is_worth_the_same_whoever_is_called() {
        assert!((0..216).all(|k| pack(unpack(k)) == k && unpack(k).iter().all(|n| *n <= STONES)));
        let gathers = |wise: bool| {
            let (mut d, mut kept, mut got) = (Quick(11), 0, [0u64; 3]);
            for _ in 0..240_000 {
                let held = unpack(kept);
                let god = if wise { (0..3).min_by_key(|i| held[*i]).unwrap() } else { THOR };
                let mut tape = Vec::new();
                kept = starts(&RULES, god, kept, &mut d, &mut tape).kept;
                for b in &tape {
                    match b {
                        Beat::Stone { spare, .. } => (got[0], got[1]) = (got[0] + 1, got[1] + u64::from(*spare > 0)),
                        Beat::Bridge => got[2] += 1,
                        _ => {}
                    }
                }
            }
            (got[2], (got[1] * RULES.spare + got[2] * WORTH[0]) as f64 / got[0] as f64)
        };
        let ((plain, each), (wise, wisely)) = (gathers(false), gathers(true));
        assert!((each - wisely).abs() < 0.4 && (66.2..67.1).contains(&each), "{each:.2} and {wisely:.2} hundredths of the bet a stone");
        assert!(wise as f64 > plain as f64 * 1.4, "{wise} bridges, and {plain}");
    }

    /// What's there as a round's told, for the test after it.
    struct Seen {
        grid: Grid,
        of: Grid,
        split: u8,
        held: [u8; 3],
        won: u64,
        here: u64,
    }

    impl Seen {
        fn new(held: [u8; 3]) -> Seen {
            Seen { grid: [HORN; CELLS], of: [1; CELLS], split: 0, held, won: 0, here: 0 }
        }

        fn pays(&self) -> (Vec<Win>, Places, u64) {
            let (all, n, at) = wins(&PAYS, &self.grid, &self.of);
            (all[..n].to_vec(), at, sum(&all[..n]))
        }

        fn sees(&mut self, b: &Beat) {
            match b {
                Beat::Reels { grid, of, linked } => {
                    (self.won, self.here) = (self.won + self.here, 0);
                    (self.grid, self.of) = (*grid, *of);
                    let reel = |g: &Grid, r: usize| g[r * ROWS..(r + 1) * ROWS].to_vec();
                    for r in 1..*linked as usize {
                        assert!(reel(grid, r) == reel(grid, 0) || r * ROWS >= CELLS, "{b:?}");
                        // (Thor's the only one who splits them, and he's never there with Loki.)
                        assert_eq!(reel(of, r), reel(of, 0));
                    }
                    assert!((0..*linked as usize * ROWS).all(|i| grid[i] != HORN), "no horn on a reel in step");
                    assert!((0..REELS).all(|r| reel(grid, r).iter().filter(|s| **s == HORN).count() <= 1) && !reel(grid, 0).contains(&TREE));
                    let least = |i: usize| if self.split & 1 << (i / ROWS) != 0 && grid[i] != HORN { 2 } else { 1 };
                    assert!((0..CELLS).all(|i| of[i] >= least(i) && of[i] <= 2 * least(i) && (grid[i] != HORN || of[i] == 1)), "{b:?}");
                }
                Beat::Rides { places, grid, of } => {
                    for i in 0..CELLS {
                        let wild = (ROWS..ROWS + *places as usize).contains(&i) && self.grid[i] != HORN;
                        assert_eq!((grid[i], of[i]), if wild { (TREE, 1) } else { (self.grid[i], self.of[i]) });
                    }
                    (self.grid, self.of) = (*grid, *of);
                }
                Beat::Wins { wins, at, paid } => {
                    assert_eq!((wins.clone(), *at, *paid), self.pays());
                    self.here = *paid;
                }
                Beat::Strikes { reel, of, wins, paid } => {
                    assert!(self.split & 1 << reel == 0 && self.here > 0);
                    self.split |= 1 << reel;
                    for i in 0..CELLS {
                        assert_eq!(of[i], self.of[i] * if i / ROWS == *reel as usize && self.grid[i] != HORN { 2 } else { 1 });
                    }
                    self.of = *of;
                    let (all, _, sum) = self.pays();
                    assert_eq!((wins, *paid), (&all, sum));
                    assert!(*paid > self.here);
                    self.here = *paid;
                }
                Beat::Stone { at, god, held, spare } => {
                    assert!(self.grid[*at as usize] != HORN);
                    let god = *god as usize;
                    if *spare > 0 {
                        assert!(self.held[god] == STONES && *held == self.held && *spare == RULES.spare);
                    } else {
                        self.held[god] += 1;
                        assert!(*held == self.held && held[god] <= STONES);
                    }
                    self.won += spare;
                }
                Beat::Horns { at } | Beat::Toast { at, .. } => assert_eq!(*at, places(&self.grid, |s| s == HORN)),
                _ => {}
            }
        }
    }

    /// What's told of a round is all there was: what wins by what lies there and in how many ways, what each god makes of it, every stone, and what's in hand on the bridge; and what it comes to is what it
    /// paid. At the feast what they do stays done, and its last spin wins something, always.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut seen, mut kept) = ([0u32; 12], 0);
        for n in 0..60_000u64 {
            let (mut d, mut tape, play) = (Quick(n), Vec::new(), (n % 3) as usize);
            let s = starts(&RULES, play, kept, &mut d, &mut tape);
            let mut is = Seen::new(unpack(kept));
            for b in &tape {
                is.sees(b);
                match b {
                    Beat::Steps { .. } => (seen[0], _) = (seen[0] + 1, assert_eq!(play, LOKI)),
                    Beat::Strikes { .. } => (seen[1], _) = (seen[1] + 1, assert_eq!(play, THOR)),
                    Beat::Rides { places, .. } => (seen[2], _) = (seen[2] + 1, assert!(play == FREYA && *places as usize % ROWS == 0)),
                    Beat::Stone { .. } => seen[3] += 1,
                    Beat::Horns { at } => (seen[4], _) = (seen[4] + 1, assert!(at.count_ones() >= 3)),
                    Beat::Bridge => (seen[5], _) = (seen[5] + 1, assert_eq!(is.held, [STONES; 3])),
                    _ => {}
                }
            }
            assert_eq!((is.won + is.here).min(RULES.most), s.paid, "{n}: {tape:?}");
            assert_eq!((s.asks, s.aboard), match tape.last() {
                Some(Beat::Feast { .. }) => (3, 0),
                Some(Beat::Bridge) => (4, WORTH[0]),
                _ => (0, 0),
            });
            assert_eq!(s.kept, if is.held == [STONES; 3] { 0 } else { pack(is.held) });
            assert_eq!(on_the_bridge(&s), (s.asks == 4).then_some(0));
            kept = s.kept;
        }
        for n in 0..9_000u64 {
            let (mut d, mut tape, god, golden) = (Quick(n + 1_000_000), Vec::new(), (n % 3) as usize, n % 2 == 0);
            let horns = 3 + (n % 4) as u32;
            let paid = feast(&RULES, god, golden, horns, 700, &mut d, &mut tape);
            let mut is = Seen::new([0; 3]);
            let (mut left, mut sat, mut last, mut far) = (FEASTS[god].with(horns), 0, false, (0, 0, 0));
            assert_eq!(tape[0], Beat::Sits { god: god as u8, golden, spins: left });
            for b in &tape {
                is.sees(b);
                match b {
                    Beat::Turn { left: l, last: is_last, split, linked, wild } => {
                        assert!(!last && *l == left - 1 && *is_last == (*l == 0) && *split == is.split);
                        assert!((*linked, *wild) >= (far.0, far.1) && (*linked > 0) == (god == LOKI) && (*wild > 0) == (god == FREYA) && (*split == 0 || god == THOR));
                        assert!(*wild as usize % SPREADS == 0 && *wild as usize <= CELLS - ROWS && *linked as usize <= REELS);
                        (left, last, sat, far) = (*l, *is_last, sat + 1, (*linked, *wild, split.count_ones()));
                    }
                    Beat::Toast { at, left: l } => {
                        assert!(*l > left && *l - left <= at.count_ones());
                        (left, seen[6]) = (*l, seen[6] + 1);
                    }
                    Beat::Over { won } => {
                        assert_eq!(*won, is.won + is.here);
                        assert!((last && is.here > 0) || paid == RULES.most, "{tape:?}");
                    }
                    _ => {}
                }
            }
            assert_eq!((is.won + is.here + 700).min(RULES.most), paid);
            assert!(sat <= RULES.longest);
            seen[7 + god] += u32::from(far.0 >= 4 || far.1 as usize >= 2 * ROWS || far.2 >= 4);
        }
        for n in 0..20_000u64 {
            let (mut d, mut tape, mut s) = (Quick(n), Vec::new(), stands(300, 0, 0));
            while s.asks > 0 {
                let step = on_the_bridge(&s).unwrap();
                assert!(step < STEPS && s.paid == 300 && s.aboard == WORTH[step]);
                let to = if n % 5 == 0 { 0 } else { STEPS };
                s = goes_on(&RULES, s, if step >= to { 0 } else { 1 + d.below(3) as u8 }, &mut d, &mut tape);
            }
            let (tale, paid) = match tape.last() {
                Some(Beat::Takes { step, jackpot: j, paid }) => {
                    assert!(*paid == WORTH[*step as usize] && *j as usize == jackpot(*step as usize));
                    seen[10] += u32::from(*j == 2);
                    (1 + j, *paid)
                }
                Some(Beat::Falls { paid, .. }) => {
                    assert!(matches!(tape[tape.len() - 2], Beat::Step { on, broke, .. } if on == broke));
                    seen[11] += 1;
                    (FELL, *paid)
                }
                b => panic!("{b:?}"),
            };
            assert_eq!((s.tale, s.paid), (tale, 300 + paid));
            let steps = tape.iter().filter_map(|b| if let Beat::Step { on, broke, step } = b { (on != broke).then_some(*step) } else { None });
            assert!(steps.enumerate().all(|(i, s)| s as usize == i + 1));
        }
        assert!(seen[0] > 1_500 && seen[1] > 2_000 && seen[2] > 400 && seen[3] > 6_000 && seen[4] > 100 && seen[5] > 150, "{seen:?}");
        assert!(seen[6] > 1_500 && seen[7] > 500 && seen[8] > 800 && seen[9] > 800 && seen[10] > 80 && seen[11] > 10_000, "{seen:?}");
    }

    /// How far somebody walks: they take the Mini, or whatever's in hand at the Major's gate, or they never do.
    const TO: [usize; 3] = [0, 6, STEPS];

    /// A round to its end, with what the jackpots have grown by since they were last taken (`since`: spins, as they're kept by the house).
    fn whole(r: &Rules, play: usize, way: usize, kept: u64, since: &mut [u64; 3], d: &mut impl Draw, tape: &mut Vec<Beat>) -> (Stand, bool) {
        if play < FEAST {
            since.iter_mut().for_each(|n| *n += 1);
        }
        let (mut s, mut feast) = (starts(r, play, kept, d, tape), false);
        while s.asks > 0 {
            let said = if s.with & BRIDGE == 0 {
                feast = true;
                way as u8
            } else if (s.with & 0xf) as usize >= TO[way] {
                0
            } else {
                1 + (s.with & 0xf) as u8 % SHIELDS
            };
            s = goes_on(r, s, said, d, tape);
        }
        if (1..=3).contains(&s.tale) {
            let j = s.tale as usize - 1;
            s.paid += grown(*since)[j];
            since[..=j].fill(0);
        }
        (s, feast)
    }

    /// The same for the lab, which has only the one number to keep from one round to the next: the stones, and how long it's been since each jackpot was taken.
    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        const EACH: [u32; 3] = [8, 24, 44];
        let mut since = EACH.map(|b| kept >> b & 0xf_ffff);
        since[0] &= 0xffff;
        let (s, bonus) = whole(r, play, way, kept & 0xff, &mut since, d, &mut Vec::new());
        let most = [0xffff, 0xf_ffff, 0xf_ffff];
        Over { paid: s.paid, kept: s.kept | (0..3).map(|i| since[i].min(most[i]) << EACH[i]).sum::<u64>(), bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        #[derive(Default, Clone)]
        struct Got {
            spin: Sum,
            /// What it would have paid without that god, and how often he or she did something.
            plain: Sum,
            acts: u64,
            /// How often so many strikes, reels in step, reels wild.
            much: [u64; 7],
            /// And what a spin paid with so many.
            worth: [f64; 7],
            horns: [u64; 7],
            stones: u64,
            spares: u64,
            bridges: u64,
            ways: f64,
            many: [u64; 4],
        }
        let r = rules();
        for (play, name) in GODS.iter().enumerate() {
            let (mut g, rr) = (Got::default(), r.clone());
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut kept) = (rr.clone(), Quick(k * 7_919 + 17), Got::default(), 0);
                    let mut tape = Vec::new();
                    for _ in 0..n {
                        tape.clear();
                        let s = starts(&r, play, kept, &mut d, &mut tape);
                        kept = s.kept;
                        let (mut paid, mut plain, mut much) = (0, 0, 0);
                        for b in &tape {
                            match b {
                                Beat::Reels { of, .. } => {
                                    let w = ways(of);
                                    g.ways += w as f64;
                                    [10_000, 50_000, 200_000, 1_000_000].iter().zip(&mut g.many).for_each(|(m, n)| *n += u64::from(w >= *m));
                                }
                                Beat::Wins { paid: p, .. } => (paid, plain) = (*p, *p),
                                Beat::Strikes { paid: p, .. } => (paid, much) = (*p, much + 1),
                                Beat::Steps { reels } => much = *reels as usize,
                                Beat::Rides { places, .. } => much = *places as usize / ROWS,
                                Beat::Stone { spare, .. } => {
                                    g.stones += 1;
                                    g.spares += u64::from(*spare > 0);
                                }
                                Beat::Bridge => g.bridges += 1,
                                Beat::Horns { at } => g.horns[at.count_ones() as usize] += 1,
                                _ => {}
                            }
                        }
                        g.much[much] += 1;
                        g.worth[much] += paid as f64 / 100.0;
                        g.acts += u64::from(much > 0);
                        g.spin.add(paid);
                        g.plain.add(if play == THOR || much == 0 { plain } else { 0 });
                    }
                    g
                },
                |a| {
                    g.spin.and(&a.spin);
                    g.plain.and(&a.plain);
                    g.much.iter_mut().zip(a.much).for_each(|(x, y)| *x += y);
                    g.worth.iter_mut().zip(a.worth).for_each(|(x, y)| *x += y);
                    g.horns.iter_mut().zip(a.horns).for_each(|(x, y)| *x += y);
                    g.many.iter_mut().zip(a.many).for_each(|(x, y)| *x += y);
                    (g.acts, g.stones, g.spares, g.bridges, g.ways) = (g.acts + a.acts, g.stones + a.stones, g.spares + a.spares, g.bridges + a.bridges, g.ways + a.ways);
                },
            );
            let all = g.spin.n as f64;
            println!("{name}:");
            g.spin.says("the reels");
            println!("    under {}", g.spin.low());
            g.plain.says("without what's theirs");
            println!("  something of theirs 1 in {:.1}: {}", all / g.acts.max(1) as f64, g.much.iter().enumerate().skip(1).filter(|x| *x.1 > 0).map(|(i, n)| format!("{i}: 1 in {:.0} for {:.1}×", all / *n as f64, g.worth[i] / *n as f64)).collect::<Vec<_>>().join(", "));
            println!("  ways {:.0} on the average; over 10,000 1 in {:.1}, 50,000 1 in {:.0}, 200,000 1 in {:.0}, a million 1 in {:.0}", g.ways / all, all / g.many[0] as f64, all / g.many[1].max(1) as f64, all / g.many[2].max(1) as f64, all / g.many[3].max(1) as f64);
            println!("  a stone 1 in {:.1}, {:.0}% of them to spare; a bridge 1 in {:.0}", all / g.stones as f64, g.spares as f64 / g.stones as f64 * 100.0, all / g.bridges.max(1) as f64);
            let feast = g.horns[3..].iter().sum::<u64>() as f64 / all;
            println!("  horns 3: 1 in {:.0}, 4: 1 in {:.0}, 5: 1 in {:.0}", all / g.horns[3].max(1) as f64, all / g.horns[4].max(1) as f64, all / g.horns[5].max(1) as f64);
            let (at, stones) = (feast * PLAYS[FEAST].price as f64 * 0.0099, g.stones as f64 / all * r.spare as f64 / 100.0);
            println!("  the feast 1 in {:.1}: at its price that's {at:.4}; the stones {stones:.4}; the jackpots {:.4}; all of it {:.4}", 1.0 / feast, GROWS.iter().sum::<u64>() as f64 / 10_000.0, g.spin.mean() + at + stones + GROWS.iter().sum::<u64>() as f64 / 10_000.0);
        }
        for golden in [false, true] {
            for god in 0..3 {
                #[derive(Default)]
                struct Ga {
                    s: Sum,
                    spins: u64,
                    far: [u64; 11],
                    last: f64,
                }
                let (mut g, rr, m) = (Ga::default(), r.clone(), n / 40);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + god as u64), Ga::default());
                        let mut tape = Vec::new();
                        for _ in 0..m {
                            tape.clear();
                            g.s.add(feast(&rr, god, golden, 3, 0, &mut d, &mut tape));
                            let (mut far, mut last, mut paid) = (0, false, 0);
                            for b in &tape {
                                match b {
                                    Beat::Turn { last: l, linked, wild, .. } => {
                                        (g.spins, last, paid) = (g.spins + 1, *l, 0);
                                        far = far.max((*linked).max(*wild / SPREADS as u8) as usize);
                                    }
                                    Beat::Strikes { paid: p, .. } => (far, paid) = (far + 1, *p),
                                    Beat::Wins { paid: p, .. } => paid = *p,
                                    _ => {}
                                }
                            }
                            g.last += if last { paid as f64 / 100.0 } else { 0.0 };
                            g.far[far] += 1;
                        }
                        g
                    },
                    |a| {
                        g.s.and(&a.s);
                        (g.spins, g.last) = (g.spins + a.spins, g.last + a.last);
                        g.far.iter_mut().zip(a.far).for_each(|(x, y)| *x += y);
                    },
                );
                let all = g.s.n as f64;
                g.s.says(&format!("{}{} {} {}", FEASTS[god].name, if golden { " golden" } else { "" }, r.feast[god], if golden { r.golden[god] } else { r.pairs }));
                println!("    under {}", g.s.low());
                println!("    {:.1} spins, the last one's {:.0}% of it; as far as {}", g.spins as f64 / all, g.last / g.s.paid * 100.0, g.far.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, n)| format!("{i} {:.1}%", *n as f64 / all * 100.0)).collect::<Vec<_>>().join(" "));
            }
        }
    }

    /// What the stones come to in a spin, in times the bet, as it goes on for ever: those there's no room for, and the bridge (that's worth its first gate, however far somebody walks).
    fn stones(r: &Rules) -> f64 {
        let own = r.own as f64 / 100.0;
        let (mut at, mut worth) = ([0.0; 216], 0.0);
        at[0] = 1.0;
        for i in 0..6_000 {
            let mut then = [0.0; 216];
            for (kept, p) in at.iter().enumerate().filter(|x| *x.1 > 0.0) {
                for (god, share) in [(0, own), (1, (1.0 - own) / 2.0), (2, (1.0 - own) / 2.0)] {
                    let (mut held, p) = (unpack(kept as u64), p * share);
                    let mut pays = 0;
                    if held[god] < STONES {
                        held[god] += 1;
                    } else {
                        pays = r.spare as u64;
                    }
                    if held == [STONES; 3] {
                        (held, pays) = ([0; 3], pays + WORTH[0]);
                    }
                    then[pack(held) as usize] += p;
                    if i >= 2_000 {
                        worth += p * pays as f64 / 100.0 / 4_000.0;
                    }
                }
            }
            at = then;
        }
        worth * r.stones as f64 / 100_000.0 * (1.0 - 1.0 / 325.0)
    }

    /// The numbers it's to have (`N` rounds of each on each of `T` threads), one after another: how the feasts grow, how often it's a pair at the golden ones, and how often each god does what they do.
    #[test]
    #[ignore]
    fn tunes() {
        let (n, mut r) = (lab::env("N", 100_000), rules());
        let what = std::env::var("SOLVE").unwrap_or_else(|_| "feast golden gods".into());
        let whose = std::env::var("WHOSE").unwrap_or_else(|_| "012".into());
        for (word, golden) in [("feast", false), ("golden", true)] {
            for god in (0..3).filter(|_| what.contains(word)).filter(|g| whose.contains(&g.to_string())) {
                let (was, price) = (r.clone(), PLAYS[if golden { GOLDEN } else { FEAST }].price as f64 * 0.0099);
                let now = if golden { r.golden[god] } else { r.feast[god] } as f64;
                let x = lab::near(&format!("{} {word}", FEASTS[god].name), price, now, (now * 0.06).ceil(), n, move |x, d| {
                    let mut r = was.clone();
                    if golden { r.golden[god] = x as u32 } else { r.feast[god] = x as u32 }
                    feast(&r, god, golden, 3, 0, d, &mut Silent)
                });
                if golden { r.golden[god] = x.round() as u32 } else { r.feast[god] = x.round() as u32 }
            }
        }
        if what.contains("gods") {
            // (A spin's three parts by themselves: the reels, whose worth is looked for; a feast, as good as its price, and better for every horn more; and what the stones come to, which is worked
            // out. So three that walk over the bridge as far as they like are worth .985, .990 and .995 with what the jackpots grow by.)
            let price = PLAYS[FEAST].price as f64 * 0.99;
            let stones = stones(&r);
            for god in (0..3).filter(|g| whose.contains(&g.to_string())) {
                let feasts = [3, 4, 5, 6].map(|horns| {
                    let r = r.clone();
                    lab::worth(n / 4, move |d| feast(&r, god, false, horns, 0, d, &mut Silent))
                });
                let feasts = feasts.map(|w| (w / feasts[0] * price).round() as u64);
                println!("{} with three horns, four, five, six: {feasts:?}; the stones {stones:.5}", FEASTS[god].name);
                let (was, now) = (r.clone(), [r.strike, r.steps, r.rides][god] as f64);
                let x = lab::near(GODS[god], 0.99 - 0.025 - stones, now, (now * 0.06).ceil(), n * 30, move |x, d| {
                    let mut r = was.clone();
                    *[&mut r.strike, &mut r.steps, &mut r.rides][god] = x as u32;
                    let s = starts(&r, god, 0, d, &mut Silent);
                    s.paid + if s.asks > 0 { feasts[(s.with & 0xf) as usize - 3] } else { 0 }
                });
                *[&mut r.strike, &mut r.steps, &mut r.rides][god] = x.round() as u32;
            }
        }
        println!("feast {:?}\ngolden {:?}\nstrike {} steps {} rides {}", r.feast, r.golden, r.strike, r.steps, r.rides);
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    const PROVED: Proved = Proved("46d203895f89ccf7", &[0.99217, 0.98670, 0.99168, 0.99023, 0.99123]);

    #[test]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {FEASTS:?} {WORTH:?} {GROWS:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
