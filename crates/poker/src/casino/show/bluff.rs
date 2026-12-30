//! Pyr Sevens (0.18): he's the machine, and every seven brings a guest to his birthday.
//!
//! Three real drums of thirty-two pictures and one line. Every stop of every drum is as likely as any other ([`STRIPS`]), so what's over and under the line is what's really next to it. Three alike pay,
//! any three bars do, and so do two cherries on the first two. The phoenix goes for anything but a seven (nobody can bring a guest in its place) and doubles what it's in; three of them are the Phoenix
//! Jackpot.
//!
//! B1-UFF was built to catch people bluffing, and he's so honest that he catches himself. When what's missing is right over the line he may bang on himself till it drops. Two alike he may hold, and the
//! third goes round again. (Neither ever takes a seven off the line.) And now and then, when it's lost for good, his siren goes off: he was bluffing, and it's a win.
//!
//! Every seven on the line brings a guest to his table, and they stay there from one spin to the next and from one day to the next (each bet has its own, and each way to spin). When all seven seats are
//! taken, or with three sevens at once, it's the party. Everybody there has a stack, and folds to him with a straight face when their own is on the drums (somebody always does on the first pull); the
//! siren catches the richest of them, who pays double. Whoever folds has all the candles burning again; a pull that brings nobody blows one out. When the whole table's folded all that he's won doubles,
//! and they sit down again. How many candles there are is theirs to say, and it's worth the same. (With the high rollers the phoenix lights them all again when the last one's gone
//! out, once.)
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const REELS: usize = 3;
/// Pictures on a drum.
pub const STOPS: usize = 32;
pub const SEATS: usize = 7;

pub const SEVEN: u8 = 0;
pub const BELL: u8 = 1;
/// Three bars, two, and one.
pub const BAR3: u8 = 2;
pub const BAR2: u8 = 3;
pub const BAR1: u8 = 4;
pub const PLUM: u8 = 5;
pub const LEMON: u8 = 6;
pub const CHERRY: u8 = 7;
/// It goes for anything but a seven, and doubles what it's in.
pub const PHOENIX: u8 = 8;
/// Any three bars (no picture of its own: what a line's paid for).
pub const BARS: u8 = 9;

/// How many kinds pay by three alike (the phoenix by itself is the jackpot).
pub const KINDS: usize = 8;

/// On the drums at the party: up to here it's whoever sits in that seat, and this is his siren. (What's more than that is nobody.)
pub const SIREN: u8 = SEATS as u8;

const fn strip(s: &[u8; STOPS]) -> [u8; STOPS] {
    let (mut out, mut i) = ([0; STOPS], 0);
    while i < STOPS {
        out[i] = match s[i] {
            b'7' => SEVEN,
            b'B' => BELL,
            b'3' => BAR3,
            b'2' => BAR2,
            b'1' => BAR1,
            b'P' => PLUM,
            b'L' => LEMON,
            b'C' => CHERRY,
            _ => PHOENIX,
        };
        i += 1;
    }
    out
}

/// What's round each drum, from the top down: as it turns, what's before a picture comes down after it.
pub const STRIPS: [[u8; STOPS]; REELS] = [
    strip(b"3F1LCP2BLC37P1LCB2PLC1BP2LC71PLC"),
    strip(b"L1CP2BL1C73PL1CFPL2CB3LPC71LPC2B"),
    strip(b"2L1PC3BL2PC1L7P2CL1PBC3LPFC1L7BC"),
];

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    /// What three alike pay, by kind, in hundredths of the bet; what any three bars do, two cherries on the first two drums, and three phoenixes (and the jackpot, which is the house's to add).
    pub three: [u32; KINDS],
    pub bars: u32,
    pub cherries: u32,
    pub phoenix: u32,
    /// How often he bangs on himself when that makes it a win, in every 10,000.
    pub nudge: u32,
    /// How often he holds two that are alike, and how often the third goes round once more after that.
    pub hold: [u32; 2],
    /// How often he's caught bluffing when it's lost: as it's played, and with a guest more for every seven.
    pub bluff: [u32; 2],
    /// What it is then: how often it's three of each kind. (And when it's bought: then it's that and nothing else.)
    pub caught: [u32; KINDS],
    pub sure: [u32; KINDS],
    /// What a guest has in front of them, in hundredths of the bet, and how often each of those.
    pub stacks: [u32; 8],
    pub often: [u32; 8],
    /// How much more than that it is, in ten-thousandths, by how many candles there are (one to three): at a party, at a big one, and with the high rollers.
    pub scale: [[u32; 3]; 3],
    /// How often a drum shows somebody's face, for each of them, in every 144, at each of those; and how often his siren.
    pub face: [u32; 3],
    pub siren: u32,
    /// How many times the phoenix lights the candles again when they've all gone out.
    pub again: [u8; 3],
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    three: [5_000, 1_000, 800, 600, 400, 400, 300, 200],
    bars: 150,
    cherries: 100,
    phoenix: 50_000,
    nudge: 2_000,
    hold: [2_500, 4_000],
    bluff: [150, 745],
    caught: [1, 8, 10, 14, 18, 18, 18, 13],
    sure: [3, 31, 19, 21, 13, 13, 0, 0],
    stacks: [50, 75, 100, 150, 200, 300, 500, 1_000],
    often: [22, 22, 18, 14, 10, 7, 5, 2],
    scale: [[16_120, 7_910, 3_247], [74_780, 36_606, 15_388], [202_526, 78_238, 23_812]],
    face: [8, 8, 8],
    siren: 3,
    again: [0, 0, 1],
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 5] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Plus one", mark: "", says: "Everybody who comes brings a friend, and he's caught bluffing nearly five times as often.", price: 150, spins: true },
    super::Play { name: "Caught bluffing", mark: "", says: "His siren goes off on this spin, and that's a win for sure.", price: 1_000, spins: false },
    super::Play { name: "The party", mark: "", says: "All seven seats are taken, and it begins right away.", price: 5_000, spins: false },
    super::Play { name: "High rollers", mark: "HOT", says: "Four times as much on the table, and a phoenix that lights the candles again.", price: 20_000, spins: false },
];

const PLUS: usize = 1;
const CAUGHT: usize = 2;
const PARTY: usize = 3;
const ROLLERS: usize = 4;

/// How big a party is: when everybody's come one by one; with three sevens, or bought; and the high rollers.
pub const BIG: u8 = 1;
pub const HIGH: u8 = 2;

/// How many there are who may come to each seat.
pub const GUESTS: [u8; SEATS] = [3, 3, 3, 3, 2, 2, 2];

/// Who sits where (0: nobody yet).
pub type Table = [u8; SEATS];

/// Who's there, as the house keeps it, and out of what it's kept.
pub fn pack(t: Table) -> u64 {
    t.iter().rev().fold(0, |n, w| n << 2 | *w as u64)
}

pub fn unpack(kept: u64) -> Table {
    std::array::from_fn(|i| ((kept >> (2 * i) & 3) as u8).min(GUESTS[i]))
}

/// How much of a spin's bet goes into the Phoenix Jackpot, in chips; and how much of what's in it three phoenixes win, in hundredths of the bet they were spun with: all of it at 100,000 (the
/// top bet there was at first), in proportion below that, and as many times over above it. A spin for more than that puts in what one for 100,000 does, and the house adds the rest of what's won: so it's
/// worth the same share of the bet at every one of them. (With a hundredth of ten million going in, a day at those stakes would've filled it for everybody who spins for a hundred. The same pool as the
/// one of the Pyr Sevens there was before.)
pub fn feeds(bet: u64) -> u64 {
    bet.min(PER_HUNDREDTH * 100).div_ceil(100)
}
pub fn phoenix_wins(pool: u64) -> u64 {
    pool / PER_HUNDREDTH
}

/// A pool of which `won` chips are won at that bet (what there was, but for the odd chips that nobody wins).
pub fn pool_of(bet: u64, won: u64) -> u64 {
    (won * 100 + bet / 2) / bet.max(1) * PER_HUNDREDTH
}

/// A pool of so many chips is worth a hundredth of the bet: at the top bet that's a chip for every chip in it.
const PER_HUNDREDTH: u64 = super::super::reels::BETS[super::super::reels::BETS.len() - 1] / 100;

/// The picture `off` places under that stop of a drum (over it: less than none).
pub fn picture(reel: usize, stop: u8, off: i32) -> u8 {
    STRIPS[reel][(stop as i32 + off).rem_euclid(STOPS as i32) as usize]
}

/// What's on the line when the drums stand like that.
pub fn on_line(stops: [u8; REELS]) -> [u8; REELS] {
    std::array::from_fn(|r| picture(r, stops[r], 0))
}

/// What a line pays for: which kind ([`BARS`] for any three of them), which of the drums are in it (a bit each), how many times over (every phoenix doubles it), and what it comes to in hundredths of the
/// bet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub kind: u8,
    pub on: u8,
    pub times: u32,
    pub pays: u64,
}

pub fn line(r: &Rules, l: [u8; REELS]) -> Option<Line> {
    let wild = l.iter().filter(|k| **k == PHOENIX).count();
    let times = 1 << wild;
    let is = |kind, on, pays: u32| Some(Line { kind, on, times, pays: pays as u64 * times as u64 });
    let Some(&first) = l.iter().find(|k| **k != PHOENIX) else {
        return Some(Line { kind: PHOENIX, on: 7, times: 1, pays: r.phoenix as u64 });
    };
    if l.iter().all(|k| *k == first || *k == PHOENIX && first != SEVEN) {
        return is(first, 7, r.three[first as usize]);
    }
    if l.iter().all(|k| (BAR3..=BAR1).contains(k) || *k == PHOENIX) {
        return is(BARS, 7, r.bars);
    }
    if l[..2].contains(&CHERRY) && l[..2].iter().all(|k| *k == CHERRY || *k == PHOENIX) {
        return is(CHERRY, 3, r.cherries);
    }
    None
}

/// The drum that one more notch makes the best win of, if any does. (Never one with a seven on the line: that's a guest.)
pub fn a_notch_off(r: &Rules, stops: [u8; REELS]) -> Option<usize> {
    let after = |i: usize| line(r, on_line(notch(stops, i))).map(|l| l.pays);
    (0..REELS).filter(|i| picture(*i, stops[*i], 0) != SEVEN && after(*i).is_some()).max_by_key(|i| (after(*i), REELS - i))
}

/// Drum `i` a notch further: what was over the line is on it.
fn notch(mut stops: [u8; REELS], i: usize) -> [u8; REELS] {
    stops[i] = (stops[i] + STOPS as u8 - 1) % STOPS as u8;
    stops
}

/// Two that are alike (a phoenix is like anything but a seven: then it's the dearer one that stays with it): the drum that isn't. (A seven never goes.)
pub fn the_odd_one(l: [u8; REELS]) -> Option<usize> {
    let odd = (0..REELS).find(|i| l[(i + 1) % REELS] == l[(i + 2) % REELS]);
    let odd = odd.or_else(|| (l.contains(&PHOENIX) && !l.contains(&SEVEN)).then(|| (0..REELS).filter(|i| l[*i] != PHOENIX).max_by_key(|i| l[*i]).unwrap()));
    odd.filter(|i| l[*i] != SEVEN)
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The drums stop like that.
    Reels { stops: [u8; REELS] },
    /// He bangs on himself, and that drum drops a notch.
    Nudge { reel: u8, stops: [u8; REELS] },
    /// He holds the other two, and that drum goes round again.
    Hold { reel: u8, stops: [u8; REELS] },
    /// His siren goes off: he was bluffing. That's what it really is.
    Bluff { stops: [u8; REELS] },
    /// It pays, and that's what it's come to.
    Pays { line: Line, paid: u64 },
    /// A seven has brought somebody: who, and to which seat.
    Comes { seat: u8, who: u8 },
    /// The spin's over, and what it's won.
    Over { paid: u64 },
    /// It's the party (how big: 0, [`BIG`], [`HIGH`]). How many candles there are is to be said.
    Party { big: u8 },
    /// It begins: how many candles there are, who's there, and what they have in front of them, in hundredths of the bet.
    Begins { candles: u8, big: u8, table: Table, stacks: [u32; SEATS] },
    /// He's pulled: what the drums show (somebody's face by their seat, [`SIREN`], or more than that: nobody), and how many candles burn after it.
    Pull { drums: [u8; REELS], candles: u8 },
    /// Whoever sits there folds, and pays that much: their stack so many times over. (`caught`: the siren got them.)
    Folds { seat: u8, times: u32, caught: bool, pays: u64 },
    /// The whole table has folded: all that he's won here once more. They sit down again, with that in front of them.
    Whole { pays: u64, stacks: [u32; SEATS] },
    /// They've all gone out, and the phoenix lights them again.
    Again { candles: u8 },
    /// The last candle's out.
    Out,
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

fn now_and_then(of_10_000: u32, d: &mut impl Draw) -> bool {
    d.below(10_000) < of_10_000
}

/// Somebody comes to one of the seats that are free, any of them as likely (nobody, if there's none).
fn comes<B: Tape<Beat>>(table: &mut Table, d: &mut impl Draw, tape: &mut B) {
    let free = table.iter().filter(|w| **w == 0).count();
    if free > 0 {
        let k = d.below(free as u32) as usize;
        let seat = (0..SEATS).filter(|i| table[*i] == 0).nth(k).unwrap();
        let who = 1 + d.below(GUESTS[seat] as u32) as u8;
        table[seat] = who;
        tape.add(|| Beat::Comes { seat: seat as u8, who });
    }
}

/// Three of a kind, as his siren has it: any of the places where it is on each drum.
fn three_of(weights: &[u32; KINDS], d: &mut impl Draw) -> [u8; REELS] {
    let kind = pick(weights, d) as u8;
    std::array::from_fn(|i| {
        let k = d.below(STRIPS[i].iter().filter(|p| **p == kind).count() as u32) as usize;
        (0..STOPS).filter(|s| STRIPS[i][*s] == kind).nth(k).unwrap() as u8
    })
}

/// A spin: what it's paid, who's at the table after it, whether the phoenixes came, and whether it's the party (and how big).
fn spin<D: Draw, B: Tape<Beat>>(r: &Rules, play: usize, table: Table, d: &mut D, tape: &mut B) -> (u64, Table, bool, Option<u8>) {
    let (mut table, mut paid, mut jackpot, mut party) = (table, 0, false, None);
    let any = |d: &mut D| -> [u8; REELS] { std::array::from_fn(|_| d.below(STOPS as u32) as u8) };
    let mut stops = any(d);
    // (His bluff's been bought: then it looks lost, whatever else, and that's all there is to see before it.)
    while play == CAUGHT && (line(r, on_line(stops)).is_some() || on_line(stops).contains(&SEVEN)) {
        stops = any(d);
    }
    tape.add(|| Beat::Reels { stops });
    let mut won = line(r, on_line(stops));
    if won.is_none() && play != CAUGHT {
        if let Some(i) = a_notch_off(r, stops).filter(|_| now_and_then(r.nudge, d)) {
            stops = notch(stops, i);
            tape.add(|| Beat::Nudge { reel: i as u8, stops });
            won = line(r, on_line(stops));
        } else if let Some(i) = the_odd_one(on_line(stops)).filter(|_| now_and_then(r.hold[0], d)) {
            loop {
                stops[i] = d.below(STOPS as u32) as u8;
                tape.add(|| Beat::Hold { reel: i as u8, stops });
                won = line(r, on_line(stops));
                if won.is_some() || !now_and_then(r.hold[1], d) {
                    break;
                }
            }
        }
    }
    // What's on the line pays, and every seven brings somebody: three of them, and everybody comes.
    let mut stands = |won: Option<Line>, stops: [u8; REELS], d: &mut D, tape: &mut B| {
        if let Some(line) = won {
            paid += line.pays;
            jackpot |= line.kind == PHOENIX;
            tape.add(|| Beat::Pays { line, paid });
        }
        let sevens = on_line(stops).iter().filter(|k| **k == SEVEN).count();
        if play == CAUGHT {
            party = party.or((sevens == REELS).then_some(BIG));
            return;
        }
        (0..if sevens == REELS { SEATS } else { sevens * (1 + usize::from(play == PLUS)) }).for_each(|_| comes(&mut table, d, tape));
        if sevens == REELS {
            party = Some(BIG);
        } else if table.iter().all(|w| *w > 0) {
            party = party.or(Some(0));
        }
    };
    stands(won, stops, d, tape);
    if play == CAUGHT || won.is_none() && now_and_then(r.bluff[usize::from(play == PLUS)], d) {
        let stops = three_of(if play == CAUGHT { &r.sure } else { &r.caught }, d);
        tape.add(|| Beat::Bluff { stops });
        stands(line(r, on_line(stops)), stops, d, tape);
    }
    tape.add(|| Beat::Over { paid });
    (paid, table, jackpot, party)
}

/// The party, till the last candle's out: what it's all come to.
fn party<D: Draw, B: Tape<Beat>>(r: &Rules, way: usize, big: u8, table: Table, paid: u64, d: &mut D, tape: &mut B) -> u64 {
    let (all, scale, face) = (1 + way.min(2) as u8, r.scale[big as usize][way.min(2)] as u64, r.face[big as usize]);
    let sits = |d: &mut D| -> [u32; SEATS] { std::array::from_fn(|_| ((r.stacks[pick(&r.often, d)] as u64 * scale + 5_000) / 10_000) as u32) };
    let (mut stacks, mut there, mut won, mut candles, mut again) = (sits(d), (1u8 << SEATS) - 1, 0, all, r.again[big as usize]);
    tape.add(|| Beat::Begins { candles, big, table, stacks });
    let room = r.most.saturating_sub(paid);
    while candles > 0 && won < room {
        let times = |drums: &[u8; REELS], i: usize| drums.iter().filter(|k| **k == i as u8).count() as u32;
        let drums = loop {
            let drums: [u8; REELS] = std::array::from_fn(|_| {
                let n = d.below(144);
                match n / face {
                    i if i < SEATS as u32 => i as u8,
                    _ if n < face * SEATS as u32 + r.siren => SIREN,
                    _ => SIREN + 1 + (n % 3) as u8,
                }
            });
            // (Somebody always folds on the first pull.)
            if won > 0 || drums.iter().any(|k| *k <= SIREN) {
                break drums;
            }
        };
        let folds = (0..SEATS).any(|i| there >> i & 1 != 0 && times(&drums, i) > 0) || drums.contains(&SIREN);
        candles = if folds { all } else { candles - 1 };
        tape.add(|| Beat::Pull { drums, candles });
        for i in 0..SEATS {
            let times = times(&drums, i);
            if times > 0 && there >> i & 1 != 0 {
                let pays = stacks[i] as u64 * times as u64;
                (there, won) = (there & !(1 << i), won + pays);
                tape.add(|| Beat::Folds { seat: i as u8, times, caught: false, pays });
            }
        }
        // (The siren gets the richest of those who are still there.)
        for _ in drums.iter().filter(|k| **k == SIREN) {
            if let Some(i) = (0..SEATS).filter(|i| there >> i & 1 != 0).max_by_key(|i| (stacks[*i], SEATS - i)) {
                let pays = stacks[i] as u64 * 2;
                (there, won) = (there & !(1 << i), won + pays);
                tape.add(|| Beat::Folds { seat: i as u8, times: 2, caught: true, pays });
            }
        }
        if there == 0 && won < room {
            let pays = won;
            won += pays;
            (stacks, there) = (sits(d), (1 << SEATS) - 1);
            tape.add(|| Beat::Whole { pays, stacks });
        }
        if candles == 0 && again > 0 {
            (candles, again) = (all, again - 1);
            tape.add(|| Beat::Again { candles });
        }
    }
    if won >= room {
        tape.add(|| Beat::Most);
    } else {
        tape.add(|| Beat::Out);
    }
    (paid + won).min(r.most)
}

/// A round as it begins: a spin, or a party that's bought.
pub fn starts<B: Tape<Beat>>(r: &Rules, play: usize, kept: u64, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    if play >= PARTY {
        let big = if play == ROLLERS { HIGH } else { BIG };
        tape.add(|| Beat::Party { big });
        return super::Stand { asks: 3, with: big as u32 | BOUGHT, kept, ..Default::default() };
    }
    let (paid, table, jackpot, party) = spin(r, play, unpack(kept), d, tape);
    if let Some(big) = party {
        tape.add(|| Beat::Party { big });
    }
    let bought = if play == CAUGHT { BOUGHT } else { 0 };
    super::Stand { paid, asks: if party.is_some() { 3 } else { 0 }, with: party.unwrap_or(0) as u32 | bought, kept: pack(table), tale: u8::from(jackpot), ..Default::default() }
}

const BOUGHT: u32 = 4;

/// And how it goes on: so many candles.
pub fn goes_on<B: Tape<Beat>>(r: &Rules, was: super::Stand, way: u8, d: &mut impl Draw, tape: &mut B) -> super::Stand {
    let bought = was.with & BOUGHT != 0;
    // (Who comes to a party that's bought is anybody, and those who wait at the table have nothing to do with it.)
    let table = if bought { std::array::from_fn(|i| 1 + d.below(GUESTS[i] as u32) as u8) } else { unpack(was.kept) };
    let paid = party(r, way as usize, (was.with & 3) as u8, table, was.paid, d, tape);
    super::Stand { paid, asks: 0, with: 0, kept: if bought { was.kept } else { 0 }, ..was }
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
                "three" => r.three = v.try_into().unwrap(),
                "bars" => r.bars = v[0],
                "cherries" => r.cherries = v[0],
                "phoenix" => r.phoenix = v[0],
                "nudge" => r.nudge = v[0],
                "hold" => r.hold = v.try_into().unwrap(),
                "bluff" => r.bluff = v.try_into().unwrap(),
                "caught" => r.caught = v.try_into().unwrap(),
                "sure" => r.sure = v.try_into().unwrap(),
                "stacks" => r.stacks = v.try_into().unwrap(),
                "often" => r.often = v.try_into().unwrap(),
                "scale" => r.scale[at[0]] = v.try_into().unwrap(),
                "face" => r.face = v.try_into().unwrap(),
                "again" => r.again = std::array::from_fn(|i| v[i] as u8),
                "siren" => r.siren = v[0],
                "only" => {}
                _ => panic!("{name}"),
            }
        }
        r
    }

    /// What the Phoenix Jackpot pays in the long run, in hundredths of the bet: a hundredth of the bet goes into it with every spin (however it's played: what comes out of it goes by the bet, too), and
    /// three phoenixes stop once in every 32,768 of them.
    const POOL: u64 = (STOPS * STOPS * STOPS) as u64;

    /// What the jackpot was can be told from what was won of it, so the machine shows that till it's been seen; and up to the bet that wins all of it, nobody wins more than there is. Above that it's as
    /// many times over, and a spin puts in no more: at every bet it's worth the same share of what's spun.
    #[test]
    fn the_pool_can_be_told_from_what_was_won() {
        for bet in super::super::BETS {
            for pool in [10_000_000, 10_009_000, 10_234_567, 34_567_891, 412_999_999] {
                let won = super::super::chips(bet, phoenix_wins(pool));
                assert_eq!(super::super::chips(bet, phoenix_wins(pool_of(bet, won))), won, "{bet} {pool}");
                assert!(pool_of(bet, won).abs_diff(pool) <= PER_HUNDREDTH * 5, "{bet} {pool} {}", pool_of(bet, won));
                if bet <= 100_000 {
                    assert!(won <= pool, "{bet} {pool} {won}");
                } else {
                    assert_eq!(won, super::super::chips(100_000, phoenix_wins(pool)) * (bet / 100_000), "{bet} {pool}");
                }
            }
        }
        assert_eq!((feeds(20), feeds(100), feeds(101), feeds(100_000), feeds(200_000), feeds(100_000_000)), (1, 1, 2, 1_000, 1_000, 1_000));
    }

    /// A round, with that in it when the phoenixes come.
    fn round(r: &Rules, play: usize, way: usize, kept: u64, d: &mut Quick) -> Over {
        let mut s = starts(r, play, kept, d, &mut Silent);
        let bonus = s.asks > 0;
        if bonus {
            s = goes_on(r, s, way as u8, d, &mut Silent);
        }
        Over { paid: s.paid + if s.tale == 1 { POOL } else { 0 }, kept: s.kept, bonus }
    }

    /// Every way the three drums can stop, and all that can come of each: what it's all worth, exactly.
    #[derive(Default, Debug, Clone)]
    struct Exact {
        /// What the line pays as they stop; after a notch; after going round again; and with the siren. In hundredths of the bet, a spin.
        pays: [f64; 4],
        /// How often each of them does.
        often: [f64; 4],
        /// How often he holds two, whether anything comes of it or not.
        holds: f64,
        jackpot: f64,
        /// How often so many sevens bring somebody (three of them everybody).
        sevens: [f64; 4],
        /// What each kind's line is worth ([`BARS`] the last), and how often it's that.
        kinds: [[f64; 2]; 10],
    }

    fn exactly(r: &Rules, play: usize) -> Exact {
        let mut e = Exact::default();
        let one = 1.0 / (STOPS * STOPS * STOPS) as f64;
        let sevens = |l: &[u8; REELS]| l.iter().filter(|k| **k == SEVEN).count();
        let weights = if play == CAUGHT { r.sure } else { r.caught };
        let of = |k: usize| weights[k] as f64 / weights.iter().sum::<u32>() as f64;
        let siren = |e: &mut Exact, p: f64| {
            for k in 0..KINDS {
                let (p, pays) = (p * of(k), r.three[k] as f64);
                (e.pays[3], e.often[3]) = (e.pays[3] + p * pays, e.often[3] + p);
                (e.kinds[k][0], e.kinds[k][1]) = (e.kinds[k][0] + p * pays, e.kinds[k][1] + p);
            }
        };
        if play == CAUGHT {
            siren(&mut e, 1.0);
            (e.sevens[0], e.sevens[REELS]) = (1.0 - of(0), of(0));
            return e;
        }
        for n in 0..STOPS * STOPS * STOPS {
            let stops = [(n / STOPS / STOPS) as u8, (n / STOPS % STOPS) as u8, (n % STOPS) as u8];
            // (What's lost, and how likely that line is.)
            let mut lost: Vec<(f64, [u8; REELS])> = vec![];
            let mut comes = |e: &mut Exact, part: usize, p: f64, l: [u8; REELS]| match line(r, l) {
                Some(w) => {
                    e.pays[part] += p * w.pays as f64;
                    e.often[part] += p;
                    e.kinds[w.kind as usize][0] += p * w.pays as f64;
                    e.kinds[w.kind as usize][1] += p;
                    e.jackpot += if w.kind == PHOENIX { p } else { 0.0 };
                    e.sevens[sevens(&l)] += p;
                }
                None => lost.push((p, l)),
            };
            let l = on_line(stops);
            if line(r, l).is_some() {
                comes(&mut e, 0, one, l);
                continue;
            }
            let mut left = one;
            if let Some(i) = a_notch_off(r, stops) {
                let p = left * r.nudge as f64 / 10_000.0;
                comes(&mut e, 1, p, on_line(notch(stops, i)));
                left -= p;
            }
            if let Some(i) = the_odd_one(l) {
                let p = left * r.hold[0] as f64 / 10_000.0;
                e.holds += p;
                left -= p;
                let on = |s: usize| {
                    let mut l = l;
                    l[i] = STRIPS[i][s];
                    l
                };
                let miss = (0..STOPS).filter(|s| line(r, on(*s)).is_none()).count() as f64 / STOPS as f64;
                let more = r.hold[1] as f64 / 10_000.0;
                // (How often it goes round, all told; it's lost at the end of it with what's there after a miss that has no more after it.)
                let goes = p / (1.0 - miss * more) / STOPS as f64;
                for s in 0..STOPS {
                    let l = on(s);
                    comes(&mut e, 2, if line(r, l).is_some() { goes } else { goes * (1.0 - more) }, l);
                }
            }
            comes(&mut e, 0, left, l);
            let bluff = r.bluff[usize::from(play == PLUS)] as f64 / 10_000.0;
            for (p, l) in lost {
                siren(&mut e, p * bluff);
                e.sevens[REELS] += p * bluff * of(0);
                e.sevens[sevens(&l)] += p * (1.0 - bluff * of(0));
            }
        }
        e
    }

    /// How often it's a party after a spin: when everybody's come one by one, and with three sevens. (Who's there goes from spin to spin.)
    fn parties(e: &Exact, play: usize) -> [f64; 2] {
        let mut at = [1.0 / SEATS as f64; SEATS];
        let mut small = 0.0;
        for _ in 0..20_000 {
            let mut then = [0.0; SEATS];
            small = 0.0;
            for (k, p) in at.iter().enumerate() {
                for (s, q) in e.sevens.iter().enumerate() {
                    let n = k + if s == REELS { SEATS } else { s * (1 + usize::from(play == PLUS)) };
                    then[if n >= SEATS { 0 } else { n }] += p * q;
                    small += if n >= SEATS && s < REELS { p * q } else { 0.0 };
                }
            }
            at = then;
        }
        [small, e.sevens[REELS]]
    }

    /// What each part of it is worth, exactly, and how a party goes (`N` of them on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 1_000_000), lab::env("T", 8));
        let r = rules();
        let mut mean = [[0.0; 3]; 3];
        for big in 0..3u8 {
            for way in 0..3 {
                #[derive(Default, Clone)]
                struct Got {
                    whole: Sum,
                    pulls: f64,
                    tables: [f64; 6],
                    caught: f64,
                    left: [f64; SEATS + 1],
                }
                let (mut g, rr, m) = (Got::default(), r.clone(), n / 10);
                lab::many(
                    t,
                    move |k| {
                        let (mut d, mut g) = (Quick(k * 104_729 + 5 + way as u64), Got::default());
                        for _ in 0..m {
                            let mut tape = Vec::new();
                            g.whole.add(party(&rr, way, big, [1; SEATS], 0, &mut d, &mut tape));
                            let (mut tables, mut left) = (0, SEATS);
                            for b in &tape {
                                match b {
                                    Beat::Pull { .. } => g.pulls += 1.0,
                                    Beat::Folds { caught, .. } => (left, g.caught) = (left - 1, g.caught + f64::from(u8::from(*caught))),
                                    Beat::Whole { .. } => (left, tables) = (SEATS, tables + 1),
                                    _ => {}
                                }
                            }
                            g.tables[tables.min(5)] += 1.0;
                            g.left[left] += 1.0;
                        }
                        g
                    },
                    |a| {
                        g.whole.and(&a.whole);
                        g.pulls += a.pulls;
                        g.caught += a.caught;
                        g.tables.iter_mut().zip(a.tables).for_each(|(x, y)| *x += y);
                        g.left.iter_mut().zip(a.left).for_each(|(x, y)| *x += y);
                    },
                );
                let all = g.whole.n as f64;
                mean[big as usize][way] = g.whole.mean();
                g.whole.says(&format!("party {big}, {} candles", way + 1));
                println!("    under {}", g.whole.low());
                println!("    {:.1} pulls, {:.2} caught; tables {}; left at the end {}", g.pulls / all, g.caught / all, g.tables.map(|n| format!("{:.4}", n / all)).join(" "), g.left.map(|n| format!("{:.0}%", n / all * 100.0)).join(" "));
            }
        }
        for play in 0..PARTY {
            let (e, price) = (exactly(&r, play), PLAYS[play].price as f64);
            let [small, sevens] = parties(&e, play);
            let base: f64 = e.pays.iter().sum();
            let at = |b: usize| mean[b].iter().sum::<f64>() / 3.0;
            println!("{}: the line {:.4} (1 in {:.2}), a notch {:.4} (1 in {:.1}), held {:.4} (1 in {:.1} of 1 in {:.1}), the siren {:.4} (1 in {:.1}); any win 1 in {:.2}", PLAYS[play].name, e.pays[0] / 100.0, 1.0 / e.often[0], e.pays[1] / 100.0, 1.0 / e.often[1], e.pays[2] / 100.0, 1.0 / e.often[2], 1.0 / e.holds, e.pays[3] / 100.0, 1.0 / e.often[3], 1.0 / e.often.iter().sum::<f64>());
            println!("    by kind {}", e.kinds.map(|k| format!("{:.3} (1 in {:.0})", k[0] / 100.0, 1.0 / k[1])).join("  "));
            println!("    somebody comes 1 in {:.2}; a party 1 in {:.1}, worth {:.4}; with three sevens 1 in {:.0}, worth {:.4}", 1.0 / e.sevens[1..].iter().sum::<f64>(), 1.0 / small, small * at(0), 1.0 / sevens, sevens * at(1));
            println!("    ALTOGETHER {:.5}, with what goes into the pool", (base + e.jackpot * POOL as f64 + (small * at(0) + sevens * at(1)) * 100.0) / price);
        }
    }

    /// The numbers that make it right, one after the other: the parties that are bought, by how many candles; what the usual one has to be for a spin to be worth 99 of 100, exactly summed but for that; and
    /// how often he's caught with a friend for everybody.
    #[test]
    #[ignore]
    fn tunes() {
        let n = lab::env("N", 1_000_000);
        let mut r = rules();
        let mut near = |r: &mut Rules, big: usize, want: f64| {
            for way in 0..3 {
                let (x, rr) = (r.scale[big][way] as f64, r.clone());
                let to = lab::near(&format!("scale.{big} {} candles", way + 1), want, x, x * 0.04, n, move |x, d| {
                    // (Finer than its ten-thousandths: the nearest of the two, by the round.)
                    let mut r = rr.clone();
                    r.scale[big][way] = x as u32 + u32::from(d.below(1_000) < (x.fract() * 1_000.0) as u32);
                    party(&r, way, big as u8, [1; SEATS], 0, d, &mut Silent)
                });
                r.scale[big][way] = to.round() as u32;
            }
        };
        (near(&mut r, 1, 49.5), near(&mut r, 2, 198.0));
        // (A spin that's played as it is: what it's worth without the party that comes one by one, and that party has to be the rest.)
        let without = |r: &Rules, play: usize| {
            let e = exactly(r, play);
            let [small, sevens] = parties(&e, play);
            ((e.pays.iter().sum::<f64>() + e.jackpot * POOL as f64) / 100.0 + sevens * 49.5, small)
        };
        let (rest, small) = without(&r, 0);
        let want = (0.99 - rest) / small;
        println!("a spin without the usual party {rest:.5}; that's 1 in {:.2}, and has to be {want:.3}", 1.0 / small);
        near(&mut r, 0, want);
        let of = |r: &Rules, b: u32| {
            let mut r = r.clone();
            r.bluff[1] = b;
            let (rest, small) = without(&r, PLUS);
            (rest + small * want) / 1.5
        };
        let (a, b) = (of(&r, 500), of(&r, 900));
        r.bluff[1] = (500.0 + (0.99 - a) * 400.0 / (b - a)).round() as u32;
        println!("caught {} of 10,000 with a friend for everybody: {:.5}", r.bluff[1], of(&r, r.bluff[1]));
        println!("scale: {:?}, bluff: {:?}", r.scale, r.bluff);
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// Thirty-two pictures on each drum, all of the kinds on every one, no two alike beside each other (all the way round), and a phoenix on each.
    #[test]
    fn the_drums_are_whole() {
        for (i, s) in STRIPS.iter().enumerate() {
            assert!((0..STOPS).all(|k| s[k] != s[(k + 1) % STOPS]), "drum {i}: two alike beside each other");
            assert!((SEVEN..=PHOENIX).all(|k| s.contains(&k)), "drum {i}");
            let n = |k: u8| s.iter().filter(|p| **p == k).count();
            assert_eq!((n(PHOENIX), n(SEVEN)), (1, 2), "drum {i}");
        }
        assert_eq!((picture(0, 0, -1), picture(0, 31, 1)), (STRIPS[0][31], STRIPS[0][0]));
    }

    /// What a line pays for: the phoenix goes for anything and doubles it, any three bars do, two cherries on the first two drums; and what's one notch off is right over the line.
    #[test]
    fn what_a_line_pays_for() {
        let r = &RULES;
        let is = |l| line(r, l).map(|l| (l.kind, l.on, l.times, l.pays));
        assert_eq!(is([SEVEN; 3]), Some((SEVEN, 7, 1, r.three[0] as u64)));
        assert_eq!((is([PHOENIX, SEVEN, SEVEN]), is([PHOENIX, SEVEN, PHOENIX])), (None, None), "nothing's as good as a seven");
        assert_eq!(is([PHOENIX, BELL, BELL]), Some((BELL, 7, 2, 2 * r.three[BELL as usize] as u64)));
        assert_eq!(is([PHOENIX, LEMON, PHOENIX]), Some((LEMON, 7, 4, 4 * r.three[LEMON as usize] as u64)));
        assert_eq!(is([PHOENIX; 3]), Some((PHOENIX, 7, 1, r.phoenix as u64)));
        assert_eq!(is([BAR1, BAR3, BAR2]), Some((BARS, 7, 1, r.bars as u64)));
        assert_eq!(is([BAR1, PHOENIX, BAR2]), Some((BARS, 7, 2, 2 * r.bars as u64)));
        assert_eq!(is([CHERRY, CHERRY, BELL]), Some((CHERRY, 3, 1, r.cherries as u64)));
        assert_eq!(is([PHOENIX, CHERRY, PLUM]), Some((CHERRY, 3, 2, 2 * r.cherries as u64)));
        assert_eq!((is([CHERRY, BELL, CHERRY]), is([PLUM, PHOENIX, CHERRY]), is([PHOENIX, BELL, CHERRY])), (None, None, None));
        assert_eq!((is([PLUM, PHOENIX, BELL]), is([SEVEN, SEVEN, BELL]), is([CHERRY, BELL, PLUM])), (None, None, None));
        // The dearer a kind, the more it pays.
        assert!(r.three.windows(2).all(|p| p[0] >= p[1]) && r.three[CHERRY as usize] > r.bars && r.bars > r.cherries);
        assert_eq!((the_odd_one([SEVEN, BELL, SEVEN]), the_odd_one([PLUM, PLUM, BELL]), the_odd_one([PHOENIX, BELL, PLUM]), the_odd_one([BELL, PLUM, LEMON])), (Some(1), Some(2), Some(2), None));
        assert_eq!((the_odd_one([BELL, SEVEN, BELL]), the_odd_one([PHOENIX, SEVEN, BELL]), the_odd_one([PHOENIX, SEVEN, PHOENIX])), (None, None, None), "a guest isn't sent away");
        let mut n = 0;
        for k in 0..STOPS * STOPS * STOPS {
            let stops = [(k / STOPS / STOPS) as u8, (k / STOPS % STOPS) as u8, (k % STOPS) as u8];
            if line(r, on_line(stops)).is_some() {
                continue;
            }
            if let Some(i) = a_notch_off(r, stops) {
                let mut l = on_line(stops);
                l[i] = picture(i, stops[i], -1);
                assert!(line(r, l).is_some());
                n += 1;
            }
        }
        assert!(n > 5_000, "{n}");
    }

    /// How close it really is, played by the hundred million ([`lab::Proved`]). (Out of 640 million rounds of each way for the two that are spun, and 80 million for each of the others.)
    const PROVED: Proved = Proved("ec47c7f8c3937692", &[0.98982, 0.98967, 0.99062, 0.99038, 0.99005]);

    #[test]
    fn it_pays_back_what_it_says() {
        lab::pays_back(&PLAYS, 3, format!("{RULES:?}{STRIPS:?}{:?}", PLAYS.map(|p| p.price)), &PROVED, move |play, way, kept, d| round(&RULES, play, way, kept, d));
    }

    /// What's told is what's paid: every line, everybody who comes, and every stack at the party, followed by hand; and what each of them promises.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut n, mut kept) = ([0u32; 14], [0u64; 2]);
        for i in 0..400_000u64 {
            let (mut d, mut tape) = (Quick(i), Vec::new());
            let play = if i % 9 == 8 { CAUGHT } else { (i % 2) as usize };
            let before = kept[play % 2];
            let s = starts(&RULES, play, before, &mut d, &mut tape);
            let (mut stops, mut paid, mut table, mut big, mut guests, mut phoenixes) = ([0; REELS], 0, unpack(before), None, 0, false);
            for (k, b) in tape.iter().enumerate() {
                match b {
                    Beat::Reels { stops: s } => stops = *s,
                    Beat::Nudge { reel, stops: s } => {
                        let i = *reel as usize;
                        assert_eq!((picture(i, stops[i], -1), picture(i, stops[i], 0) != SEVEN), (picture(i, s[i], 0), true), "what was over the line is on it, and no guest is sent away");
                        assert!((0..REELS).all(|k| k == i || s[k] == stops[k]) && line(&RULES, on_line(stops)).is_none() && line(&RULES, on_line(*s)).is_some());
                        (stops, n[0]) = (*s, n[0] + 1);
                    }
                    Beat::Hold { reel, stops: s } => {
                        assert!((0..REELS).all(|k| k == *reel as usize || s[k] == stops[k]) && line(&RULES, on_line(stops)).is_none());
                        // (Only what's come round by itself may be a seven that goes again.)
                        assert!(matches!(tape[k - 1], Beat::Hold { .. }) || picture(*reel as usize, stops[*reel as usize], 0) != SEVEN);
                        (stops, n[1]) = (*s, n[1] + 1);
                    }
                    Beat::Bluff { stops: s } => {
                        assert!(line(&RULES, on_line(stops)).is_none(), "he's only caught when it's lost");
                        let l = on_line(*s);
                        assert!(l[0] == l[1] && l[1] == l[2] && l[0] != PHOENIX);
                        (stops, n[2], guests) = (*s, n[2] + 1, 0);
                    }
                    Beat::Pays { line: l, paid: p } => {
                        assert_eq!(line(&RULES, on_line(stops)), Some(*l));
                        paid += l.pays;
                        (phoenixes, n[3]) = (phoenixes || l.kind == PHOENIX, n[3] + 1);
                        assert_eq!(*p, paid);
                    }
                    Beat::Comes { seat, who } => {
                        assert!(table[*seat as usize] == 0 && (1..=GUESTS[*seat as usize]).contains(who));
                        table[*seat as usize] = *who;
                        (guests, n[4]) = (guests + 1, n[4] + 1);
                        let sevens = on_line(stops).iter().filter(|k| **k == SEVEN).count();
                        assert!(play != CAUGHT && guests <= if sevens == REELS { SEATS } else { sevens * (1 + play) }, "{sevens} sevens and {guests} guests");
                    }
                    Beat::Over { paid: p } => assert_eq!(*p, paid),
                    Beat::Party { big: b } => big = Some(*b),
                    _ => panic!("{b:?}"),
                }
            }
            assert_eq!((s.paid, s.tale == 1), (paid, phoenixes), "{i}");
            let sevens = on_line(stops) == [SEVEN; REELS];
            assert_eq!(big, if sevens { Some(BIG) } else if play != CAUGHT && table.iter().all(|w| *w > 0) { Some(0) } else { None }, "{i}");
            assert_eq!((s.asks > 0, matches!(tape.last(), Some(Beat::Party { .. }))), (big.is_some(), big.is_some()));
            // (Nobody comes with three of them, and he never bluffs with them: a round with the jackpot in it is over at once, and the house takes it out of the pool as it's won.)
            assert!(!phoenixes || big.is_none());
            assert_eq!(s.kept, if play == CAUGHT { before } else { pack(table) });
            assert!(play != CAUGHT || paid > 0, "it's a win for sure");
            (n[5], n[6]) = (n[5] + u32::from(big == Some(0)), n[6] + u32::from(big == Some(BIG)));
            let after = if big.is_some() { goes_on(&RULES, s, (i % 3) as u8, &mut d, &mut Silent) } else { s };
            // (Who was there when a bluff was bought still is, and after a party of their own everybody's gone home.)
            assert_eq!(after.kept, if play == CAUGHT { before } else if big.is_some() { 0 } else { s.kept });
            kept[play % 2] = after.kept;
        }
        for i in 0..30_000u64 {
            let (mut d, mut tape, way, big) = (Quick(i + 1_000_000), Vec::new(), (i % 3) as usize, (i / 3 % 3) as u8);
            let table: Table = GUESTS;
            let got = party(&RULES, way, big, table, 700, &mut d, &mut tape);
            let (mut stacks, mut there, mut won, mut drums, mut burn, mut again, mut folded) = ([0; SEATS], [true; SEATS], 0, [SIREN + 1; REELS], 0, 0, 0);
            for (k, b) in tape.iter().enumerate() {
                match b {
                    Beat::Begins { candles, stacks: s, table: t, .. } => {
                        assert!(k == 0 && *candles as usize == way + 1 && *t == table && s.iter().all(|x| *x > 0));
                        (burn, stacks) = (*candles, *s);
                    }
                    Beat::Pull { drums: d, candles } => {
                        assert!(folded == 0 && burn > 0, "{i}: everybody who'd fold has");
                        folded = (0..SEATS).filter(|s| there[*s] && d.contains(&(*s as u8))).count();
                        let left = there.iter().filter(|t| **t).count() - folded;
                        folded += left.min(d.iter().filter(|k| **k == SIREN).count());
                        assert_eq!(*candles, if folded > 0 { way as u8 + 1 } else { burn - 1 }, "{i}");
                        assert!(folded > 0 || won > 0, "{i}: somebody folds on the first pull");
                        (burn, drums) = (*candles, *d);
                    }
                    Beat::Folds { seat, times, caught, pays } => {
                        let s = *seat as usize;
                        assert!(there[s] && *pays == stacks[s] as u64 * *times as u64);
                        if *caught {
                            assert!(*times == 2 && drums.contains(&SIREN) && (0..SEATS).all(|k| !there[k] || stacks[k] <= stacks[s]), "the richest of them");
                        } else {
                            assert_eq!(drums.iter().filter(|k| **k == *seat).count() as u32, *times);
                        }
                        (there[s], won, folded) = (false, won + pays, folded - 1);
                        n[7] += u32::from(*caught);
                    }
                    Beat::Whole { pays, stacks: s } => {
                        assert!(*pays == won && there == [false; SEATS]);
                        (won, there, stacks) = (2 * won, [true; SEATS], *s);
                        n[8] += 1;
                    }
                    Beat::Again { candles } => {
                        assert!(big == HIGH && burn == 0 && again == 0 && *candles as usize == way + 1);
                        (burn, again) = (*candles, 1);
                        n[9] += 1;
                    }
                    Beat::Out => assert!(burn == 0 && k + 1 == tape.len()),
                    Beat::Most => n[10] += 1,
                    _ => panic!("{b:?}"),
                }
            }
            assert!(won > 0 && got == (700 + won).min(RULES.most), "{i}");
            assert_eq!(matches!(tape.last(), Some(Beat::Most)), 700 + won >= RULES.most);
            (n[11], n[12], n[13]) = (n[11] + u32::from(won >= 50_00), n[12] + u32::from(won >= 200_00), n[13] + u32::from(won >= 1_000_00));
        }
        println!("{n:?}");
        assert!(n.iter().zip([10_000, 20_000, 30_000, 60_000, 60_000, 5_000, 1_000, 10_000, 5_000, 5_000, 0, 5_000, 2_000, 100]).all(|(n, least)| *n >= least), "{n:?}");
    }

    /// Who's at the table is kept in one number, and nobody comes to a seat who isn't one of its own.
    #[test]
    fn whos_there_is_kept() {
        let all = |n: u32| -> Table { std::array::from_fn(|i| (n >> (2 * i) & 3).min(GUESTS[i] as u32) as u8) };
        for n in 0..1u32 << (2 * SEATS) {
            let t = all(n);
            assert_eq!(unpack(pack(t)), t);
        }
        assert!(pack(GUESTS) < 100_000, "as much as the house keeps");
        assert_eq!(unpack(u64::MAX), GUESTS);
    }
}
