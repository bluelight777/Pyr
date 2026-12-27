//! Nine Lives (0.18): the Pharaoh's cat.
//!
//! Five reels of three, and ten lines from the left. She has nine lives, and a spin that pays nothing costs her one. When the last of them goes she's had enough: she picks something out, puts her paw on three
//! reels or more, and they're full of it, on every line. Then she has all nine again. What she has left is kept from one spin to the next and from one day to the next (each bet has its own).
//!
//! The book goes for anything, and three of them open the tomb. Something's chosen in there, and wherever it is on three reels or more it fills them from top to bottom and pays on every line, side by side or
//! not. Nobody counts the spins: she has so many lives, and only a spin that pays nothing costs one. How many, and what's chosen from, is theirs to say, and every way is worth the same.
//!
//! Nothing here has randomness of its own ([`Draw`]), and what happens is told to a [`Tape`] beat by beat.

use super::super::remaster::Draw;
use super::Tape;

pub const COLS: usize = 5;
pub const ROWS: usize = 3;
pub const CELLS: usize = COLS * ROWS;

/// What lies where: column by column, each from its top.
pub type Grid = [u8; CELLS];
/// Some of its places.
pub type Places = u32;

/// The golden cat, his mask, the black cat, the winged sun, the harp, the scarab, the jar, the lotus, the ankh.
pub const CAT: u8 = 0;
pub const MASK: u8 = 1;
pub const BLACK: u8 = 2;
pub const SUN: u8 = 3;
pub const HARP: u8 = 4;
pub const SCARAB: u8 = 5;
pub const JAR: u8 = 6;
pub const LOTUS: u8 = 7;
pub const ANKH: u8 = 8;
/// How many of them pay on a line.
pub const KINDS: usize = 9;
/// It goes for any of those, and three are the tomb.
pub const BOOK: u8 = 9;
const ALL: usize = 10;

/// What three, four and five of each pay on a line, in hundredths of the bet.
pub const PAYS: [[u32; 3]; KINDS] = [[600, 5_000, 40_000], [300, 3_000, 15_000], [250, 2_000, 10_000], [200, 1_000, 6_000], [150, 700, 3_500], [40, 250, 1_200], [40, 200, 1_000], [30, 150, 800], [30, 120, 700]];

/// The lines: which row each goes through on each reel.
pub const LINES: [[u8; COLS]; 10] = [[1, 1, 1, 1, 1], [0, 0, 0, 0, 0], [2, 2, 2, 2, 2], [0, 1, 2, 1, 0], [2, 1, 0, 1, 2], [1, 0, 0, 0, 1], [1, 2, 2, 2, 1], [0, 0, 1, 2, 2], [2, 2, 1, 0, 0], [1, 0, 1, 2, 1]];

/// How many she has.
pub const LIVES: u32 = 9;

/// Everything the game's numbers hang on, in one place.
#[derive(Clone, Debug)]
pub struct Rules {
    pub pays: [[u32; 3]; KINDS],
    /// How often each falls: up here, with more books, and in the tomb each way.
    pub falls: [[u32; ALL]; 5],
    /// What she puts her paw on when the last life's gone, how often each; and on how many reels: three, four, five (by thousandths).
    pub paws: [u32; KINDS],
    pub reels: [u32; 3],
    /// How many lives there are in the tomb each way; and where it was paid for so that three things are chosen.
    pub lives: [[u32; 3]; 2],
    /// What's chosen there each way, how often each.
    pub chosen: [[u32; KINDS]; 3],
    /// Lives more, for three books in there. (And something else is chosen too.)
    pub again: u32,
    /// The most a round pays, in hundredths of the bet.
    pub most: u64,
}

pub const RULES: Rules = Rules {
    pays: PAYS,
    falls: [
        [300, 420, 520, 640, 760, 1_500, 1_600, 1_700, 1_760, 250],
        [300, 420, 520, 640, 760, 1_500, 1_600, 1_700, 1_760, 285],
        [300, 420, 520, 640, 760, 1_500, 1_600, 1_700, 1_760, 250],
        [300, 420, 520, 640, 760, 1_500, 1_600, 1_700, 1_760, 250],
        [300, 420, 520, 640, 760, 1_500, 1_600, 1_700, 1_760, 250],
    ],
    paws: [2, 6, 10, 22, 40, 210, 230, 240, 240],
    reels: [860, 130, 10],
    lives: [[9, 7, 5], [9, 7, 5]],
    chosen: [[0, 0, 0, 0, 0, 1, 1, 1, 1], [1, 1, 1, 1, 1, 2, 2, 2, 2], [1, 2, 2, 3, 3, 0, 0, 0, 0]],
    again: 3,
    most: 1_000_000,
};

/// How it's played, and what each costs.
pub const PLAYS: [super::Play; 4] = [
    super::Play { name: "Spin", mark: "", says: "A spin.", price: 100, spins: true },
    super::Play { name: "Library card", mark: "", says: "Books come more often: the tomb opens about half as often again.", price: 125, spins: true },
    super::Play { name: "The tomb", mark: "", says: "The bonus, right away.", price: 7_000, spins: false },
    super::Play { name: "The tomb, three chosen", mark: "x3", says: "The bonus, with three things chosen instead of one.", price: 20_000, spins: false },
];

/// A line that pays: which, what of, on so many reels, and what that comes to (hundredths of the bet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub line: u8,
    pub kind: u8,
    pub reels: u32,
    pub pays: u32,
}

/// What happens, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    /// The reels stop, and that's what's there.
    Stops { grid: Grid },
    /// The lines that pay.
    Wins { wins: Vec<Win> },
    /// What's chosen fills these reels (a bit for each), and what that pays on all the lines.
    Spreads { kind: u8, reels: u8, pays: u64 },
    /// It paid nothing: she has so many lives left.
    Loses { left: u32 },
    /// That was the last. She puts her paw down: these reels are full of it.
    Wakes { kind: u8, reels: u8, pays: u64 },
    /// The spin's over, and what it's won.
    Over { won: u64 },
    /// Books enough, here.
    Books { at: Places },
    /// The tomb's open: which way is to be said. (So many things will be chosen.)
    Tomb { chosen: u32 },
    /// In they go: she has so many lives in there.
    In { way: u8, lives: u32 },
    /// That's chosen.
    Chosen { kind: u8 },
    /// One of the spins in there begins: which it is, and how many lives there are.
    Spin { n: u32, left: u32 },
    More { lives: u32 },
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

/// The lines that pay, from the left. (The book goes for anything; nothing but books is the best there is.)
pub fn wins(pays: &[[u32; 3]; KINDS], grid: &Grid) -> Vec<Win> {
    LINES
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let (mut kind, mut reels) = (None, 0);
            for c in 0..COLS {
                let s = grid[c * ROWS + l[c] as usize];
                if s != BOOK {
                    if kind.is_some_and(|k| k != s) {
                        break;
                    }
                    kind = Some(s);
                }
                reels += 1;
            }
            let kind = kind.unwrap_or(CAT);
            (reels >= 3).then(|| Win { line: i as u8, kind, reels: reels as u32, pays: pays[kind as usize][reels - 3] })
        })
        .collect()
}

/// What something pays that fills so many reels: every line, wherever they are.
fn full(pays: &[[u32; 3]; KINDS], kind: u8, reels: u8) -> u64 {
    match reels.count_ones() as usize {
        n if n >= 3 => pays[kind as usize][n - 3] as u64 * LINES.len() as u64,
        _ => 0,
    }
}

/// One spin, with what's been chosen (a bit for each kind): what it's won so far, and where there are books.
fn spin(r: &Rules, half: usize, chosen: u32, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> (u64, Places) {
    let weights = &r.falls[half];
    let all: u32 = weights.iter().sum();
    let mut grid = [ANKH; CELLS];
    for c in 0..COLS {
        let mut book = false;
        for i in c * ROWS..c * ROWS + ROWS {
            let mut s = pick(weights, all, d) as u8;
            // (One book a reel.)
            while s == BOOK && book {
                s = pick(weights, all, d) as u8;
            }
            book |= s == BOOK;
            grid[i] = s;
        }
    }
    tape.add(|| Beat::Stops { grid });
    let w = wins(&r.pays, &grid);
    let mut won: u64 = w.iter().map(|w| w.pays as u64).sum();
    if !w.is_empty() {
        tape.add(|| Beat::Wins { wins: w });
    }
    // What's chosen fills its reels: the least of them first.
    for kind in (0..KINDS as u8).rev().filter(|k| chosen & 1 << k != 0) {
        let reels = (0..COLS).filter(|c| grid[c * ROWS..c * ROWS + ROWS].contains(&kind)).fold(0u8, |m, c| m | 1 << c);
        let pays = full(&r.pays, kind, reels);
        if pays > 0 {
            won += pays;
            tape.add(|| Beat::Spreads { kind, reels, pays });
        }
    }
    (won, (0..CELLS).filter(|i| grid[*i] == BOOK).fold(0u32, |m, i| m | 1 << i))
}

/// How a spin of the ordinary game has left things.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Hundredths of the bet so far.
    pub paid: u64,
    /// So many books (fewer than three: the tomb's shut).
    pub books: u32,
    /// So many of her lives are gone.
    pub gone: u32,
}

pub fn play(r: &Rules, gone: u32, card: bool, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> After {
    let mut gone = gone.min(LIVES - 1);
    let (mut won, at) = spin(r, usize::from(card), 0, d, tape);
    let mut books = at.count_ones();
    if won == 0 {
        gone += 1;
        let left = LIVES - gone;
        tape.add(|| Beat::Loses { left });
        if left == 0 {
            let kind = pick(&r.paws, r.paws.iter().sum(), d) as u8;
            let many = 3 + pick(&r.reels, r.reels.iter().sum(), d);
            let mut free: Vec<u8> = (0..COLS as u8).collect();
            let reels = (0..many).fold(0u8, |m, _| m | 1 << free.swap_remove(d.below(free.len() as u32) as usize));
            let pays = full(&r.pays, kind, reels);
            won += pays;
            gone = 0;
            tape.add(|| Beat::Wakes { kind, reels, pays });
        }
    }
    tape.add(|| Beat::Over { won });
    if won >= r.most {
        (won, books) = (r.most, 0);
        tape.add(|| Beat::Most);
    }
    if books >= 3 {
        tape.add(|| Beat::Books { at });
        tape.add(|| Beat::Tomb { chosen: begins(books) });
    }
    After { paid: won, books, gone }
}

/// How many things are chosen as it begins, for so many books.
pub fn begins(books: u32) -> u32 {
    if books == THREE { 3 } else { books.saturating_sub(2).clamp(1, 3) }
}

/// One more's chosen (if there's one to choose).
fn choose(r: &Rules, way: usize, chosen: &mut u32, d: &mut impl Draw, tape: &mut impl Tape<Beat>) {
    let mut w = r.chosen[way];
    w.iter_mut().enumerate().for_each(|(i, w)| *w *= u32::from(*chosen & 1 << i == 0));
    let all = w.iter().sum();
    if all > 0 {
        let kind = pick(&w, all, d) as u8;
        *chosen |= 1 << kind;
        tape.add(|| Beat::Chosen { kind });
    }
}

/// In the tomb, this way (`way`) of the three; `paid` is what the round's won before it.
pub fn inside(r: &Rules, way: usize, books: u32, paid: u64, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> u64 {
    let (mut left, mut paid, mut n, mut chosen) = (r.lives[usize::from(books == THREE)][way], paid, 0, 0u32);
    tape.add(|| Beat::In { way: way as u8, lives: left });
    for _ in 0..begins(books) {
        choose(r, way, &mut chosen, d, tape);
    }
    while left > 0 {
        n += 1;
        tape.add(|| Beat::Spin { n, left });
        let (won, at) = spin(r, 2 + way, chosen, d, tape);
        paid += won;
        if won == 0 {
            left -= 1;
            tape.add(|| Beat::Loses { left });
        }
        tape.add(|| Beat::Over { won });
        if paid >= r.most {
            paid = r.most;
            tape.add(|| Beat::Most);
            break;
        }
        if at.count_ones() >= 3 {
            left += r.again;
            tape.add(|| Beat::Books { at });
            tape.add(|| Beat::More { lives: r.again });
            choose(r, way, &mut chosen, d, tape);
        }
    }
    paid
}

/// Books as the tomb's been paid for, by how it was.
const BOUGHT: [u32; 2] = [3, THREE];
/// As many as there never are.
const THREE: u32 = 99;

/// A part of a round: the spin (or none, where the tomb's been paid for); then the tomb, by the way that was said.
pub(super) fn part(b: &super::Bet, next: Option<(super::Stand, u8)>, d: &mut impl Draw, tape: &mut impl Tape<Beat>) -> super::Stand {
    let r = &RULES;
    match next {
        None if b.play >= 2 => {
            let with = BOUGHT[(b.play as usize - 2).min(1)];
            tape.add(|| Beat::Tomb { chosen: begins(with) });
            super::Stand { paid: 0, asks: 3, with, kept: b.kept }
        }
        None => {
            let a = play(r, b.kept as u32, b.play == 1, d, tape);
            super::Stand { paid: a.paid, asks: if a.books >= 3 { 3 } else { 0 }, with: a.books, kept: a.gone as u64 }
        }
        Some((s, way)) => super::Stand { paid: inside(r, way as usize, s.with, s.paid, d, tape), asks: 0, with: 0, kept: s.kept },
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
                "pays" => r.pays[at[0]] = v.try_into().unwrap(),
                "paws" => r.paws = v.try_into().unwrap(),
                "reels" => r.reels = v.try_into().unwrap(),
                "lives" => r.lives[at[0]] = v.try_into().unwrap(),
                "chosen" => r.chosen[at[0]] = v.try_into().unwrap(),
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
        let bonus = a.books >= 3;
        Over { paid: if bonus { inside(r, way, a.books, a.paid, d, &mut Silent) } else { a.paid }, kept: a.gone as u64, bonus }
    }

    /// What each part of it is worth (`N` spins on each of `T` threads).
    #[test]
    #[ignore]
    fn how_it_pays() {
        let (n, t) = (lab::env("N", 2_000_000), lab::env("T", 8));
        for card in [false, true] {
            #[derive(Default)]
            struct Got {
                all: Sum,
                lines: Sum,
                paws: Sum,
                books: [u64; 6],
            }
            let mut g = Got::default();
            lab::many(
                t,
                move |k| {
                    let (r, mut d, mut g, mut gone) = (rules(), Quick(k * 7_919 + 17), Got::default(), 0);
                    for _ in 0..n {
                        let mut tape = Vec::new();
                        let a = super::play(&r, gone, card, &mut d, &mut tape);
                        gone = a.gone;
                        g.all.add(a.paid);
                        g.books[a.books.min(5) as usize] += 1;
                        for b in &tape {
                            match b {
                                Beat::Wins { wins } => g.lines.add(wins.iter().map(|w| w.pays as u64).sum()),
                                Beat::Wakes { pays, .. } => g.paws.add(*pays),
                                _ => {}
                            }
                        }
                    }
                    g
                },
                |a| {
                    g.all.and(&a.all);
                    g.lines.and(&a.lines);
                    g.paws.and(&a.paws);
                    for (x, y) in g.books.iter_mut().zip(a.books) {
                        *x += y;
                    }
                },
            );
            let all = g.all.n as f64;
            g.all.says(if card { "library card" } else { "the ordinary game" });
            println!("  lines {:.4} (1 in {:.2}); her paw {:.4} (1 in {:.1}, {:.2} each)", g.lines.paid / all, all / g.lines.n.max(1) as f64, g.paws.paid / all, all / g.paws.n.max(1) as f64, g.paws.mean());
            let often: Vec<f64> = (3..6).map(|m| g.books[m] as f64 / all).collect();
            println!("  the tomb 1 in {:.1}", 1.0 / often.iter().sum::<f64>());
            for way in 0..3 {
                let mut worth = g.all.mean();
                for (i, books) in [3u32, 4, 5, THREE].into_iter().enumerate() {
                    if card && books == THREE {
                        continue;
                    }
                    let (mut s, mut long) = (Sum::default(), 0u64);
                    let m = n / if i == 0 { 20 } else { 100 };
                    lab::many(t, move |k| {
                        let (r, mut d, mut s, mut long) = (rules(), Quick(k * 104_729 + 5 + way as u64 + i as u64 * 77), Sum::default(), 0u64);
                        for j in 0..m {
                            if j % 50 == 0 {
                                let mut tape = Vec::new();
                                s.add(inside(&r, way, books, 0, &mut d, &mut tape));
                                long += tape.iter().filter(|b| matches!(b, Beat::Spin { .. })).count() as u64 * 50;
                            } else {
                                s.add(inside(&r, way, books, 0, &mut d, &mut Silent));
                            }
                        }
                        (s, long)
                    }, |(a, l)| {
                        s.and(&a);
                        long += l;
                    });
                    worth += often.get(i).filter(|_| books != THREE).copied().unwrap_or(0.0) * s.mean();
                    if i == 0 {
                        s.says(&format!("way {way}"));
                        println!("    {:.1} spins long; under {}", long as f64 / s.n as f64, s.low());
                    } else {
                        println!("    {books} books: {:.2} ±{:.2}", s.mean(), s.err());
                    }
                }
                println!("    all of it: {worth:.4}{}", if card { format!(" for 1.25: {:.4}", worth / 1.25) } else { String::new() });
            }
        }
    }

    #[test]
    #[ignore]
    fn proof() {
        let r = rules();
        lab::proof(&PLAYS, 3, move |play, way, kept, d| round(&r, play, way, kept, d));
    }

    /// A line pays from the left, as far as it's the same; the book goes for anything. What fills three reels or more pays on every line, wherever they are.
    #[test]
    fn a_line_from_the_left() {
        let bare: Grid = std::array::from_fn(|i| if i / ROWS % 2 == 0 { [JAR, LOTUS, JAR][i % ROWS] } else { [ANKH, SCARAB, ANKH][i % ROWS] });
        assert!(wins(&PAYS, &bare).is_empty());
        let mut g = bare;
        for c in 0..3 {
            g[c * ROWS + 1] = MASK;
        }
        assert_eq!(wins(&PAYS, &g), [Win { line: 0, kind: MASK, reels: 3, pays: PAYS[MASK as usize][0] }]);
        g[3 * ROWS + 1] = BOOK;
        assert_eq!(wins(&PAYS, &g)[0].pays, PAYS[MASK as usize][1]);
        assert!(wins(&PAYS, &[BOOK; CELLS]).iter().all(|w| w.kind == CAT && w.reels == 5));
        assert_eq!(full(&PAYS, SUN, 0b10101), PAYS[SUN as usize][0] as u64 * 10);
        assert_eq!(full(&PAYS, SUN, 0b10001), 0);
        assert!(LINES.iter().all(|l| l.iter().all(|r| (*r as usize) < ROWS)));
        assert_eq!([3, 4, 5, THREE].map(begins), [1, 2, 3, 3]);
    }

    /// What's told of a round is all there was: a spin that pays nothing costs a life and none that pays does, at the last one there's always something, and it all comes to what was paid.
    #[test]
    fn whats_told_is_what_was_paid() {
        let (mut gone, mut seen) = (0u32, [0; 5]);
        for n in 0..6_000u64 {
            let mut d = Quick(n);
            let mut tape = Vec::new();
            let a = super::play(&RULES, gone, n % 2 == 1, &mut d, &mut tape);
            let mut paid = a.paid;
            let first = tape.len();
            if n % 20 == 0 {
                paid = inside(&RULES, (n / 20 % 3) as usize, [3, 4, 5, THREE][(n / 20 % 4) as usize], a.paid, &mut d, &mut tape);
            }
            let (mut won, mut sum, mut grid, mut left, mut chosen, mut lost) = (0u64, 0u64, Grid::default(), LIVES - gone, 0u32, false);
            for (i, b) in tape.iter().enumerate() {
                let inside = i >= first;
                match b {
                    Beat::Stops { grid: g } => {
                        assert!((0..COLS).all(|c| g[c * ROWS..c * ROWS + ROWS].iter().filter(|s| **s == BOOK).count() < 2));
                        (grid, lost) = (*g, false);
                    }
                    Beat::Wins { wins: w } => {
                        assert_eq!(*w, wins(&PAYS, &grid));
                        won += w.iter().map(|w| w.pays as u64).sum::<u64>();
                    }
                    Beat::Spreads { kind, reels, pays } => {
                        assert!(inside && chosen & 1 << kind != 0 && reels.count_ones() >= 3);
                        assert!((0..COLS).all(|c| (reels & 1 << c != 0) == grid[c * ROWS..c * ROWS + ROWS].contains(kind)));
                        assert_eq!(*pays, full(&PAYS, *kind, *reels));
                        won += pays;
                        seen[0] += 1;
                    }
                    Beat::Loses { left: l } => {
                        assert_eq!((won, *l), (0, left - 1), "{n}");
                        (left, lost) = (*l, true);
                    }
                    Beat::Wakes { kind, reels, pays } => {
                        assert!(!inside && left == 0 && reels.count_ones() >= 3 && *pays == full(&PAYS, *kind, *reels) && *pays > 0);
                        won += pays;
                        left = LIVES;
                        seen[1] += 1;
                    }
                    Beat::Over { won: w } => {
                        assert_eq!(*w, won, "{n}");
                        assert!(won > 0 || lost, "{n}");
                        sum += won;
                        won = 0;
                    }
                    Beat::In { lives, .. } => {
                        left = *lives;
                        seen[2] += 1;
                    }
                    Beat::Spin { left: l, .. } => assert_eq!(*l, left),
                    Beat::Chosen { kind } => {
                        assert!(chosen & 1 << kind == 0);
                        chosen |= 1 << kind;
                    }
                    Beat::More { lives } => {
                        left += lives;
                        seen[3] += 1;
                    }
                    Beat::Most => seen[4] += 1,
                    _ => {}
                }
                if i + 1 == first {
                    assert_eq!(LIVES - left, a.gone, "{n}");
                }
            }
            assert_eq!(sum.min(RULES.most), paid, "{n}");
            assert!(tape.len() == first || left == 0 || paid == RULES.most, "{n}: it goes on for as long as she has one");
            gone = a.gone;
        }
        assert!(seen[0] > 100 && seen[1] > 200 && seen[2] == 300 && seen[3] > 10, "{seen:?}");
    }

    const PROVED: Proved = Proved("", &[0.99, 0.99, 0.99, 0.99]);

    #[test]
    #[ignore = "its numbers are still being turned"]
    fn it_pays_back_what_it_says() {
        let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
        lab::pays_back(&PLAYS, 3, format!("{RULES:?} {LINES:?} {LIVES:?} {BOUGHT:?} {prices:?}"), &PROVED, |play, way, kept, d| round(&RULES, play, way, kept, d));
    }
}
