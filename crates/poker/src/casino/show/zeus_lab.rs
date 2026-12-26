//! What the game pays, by playing it.

use super::super::Silent;
use super::*;

/// A quick source of numbers for playing millions of rounds (wyrand).
pub struct Quick(pub u64);
impl Draw for Quick {
    #[inline(always)]
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0xa076_1d64_78bd_642f);
        let t = (self.0 as u128) * ((self.0 ^ 0xe703_7ed1_a0b4_28db) as u128);
        let v = ((t >> 64) as u64) ^ (t as u64);
        (((v >> 32) * n as u64) >> 32) as u32
    }
}

#[derive(Default, Clone, Debug)]
struct Sum {
    n: u64,
    paid: f64,
    sq: f64,
    hits: u64,
    over: [u64; 9],
    /// How many paid under a half, 1, 2, 5, 10, 20, 30, 50, 100 times the bet.
    under: [u64; 9],
}
const UNDER: [u64; 9] = [50, 100, 200, 500, 1_000, 2_000, 3_000, 5_000, 10_000];
const OVER: [u64; 9] = [100, 1_000, 1_500, 5_000, 10_000, 50_000, 100_000, 500_000, 1_000_000];
impl Sum {
    fn add(&mut self, x: u64) {
        self.n += 1;
        let v = x as f64 / 100.0;
        self.paid += v;
        self.sq += v * v;
        self.hits += u64::from(x > 0);
        for (o, m) in self.over.iter_mut().zip(OVER) {
            *o += u64::from(x >= m);
        }
        for (o, m) in self.under.iter_mut().zip(UNDER) {
            *o += u64::from(x < m);
        }
    }
    fn and(&mut self, o: &Sum) {
        self.n += o.n;
        self.paid += o.paid;
        self.sq += o.sq;
        self.hits += o.hits;
        for (a, b) in self.over.iter_mut().zip(o.over).chain(self.under.iter_mut().zip(o.under)) {
            *a += b;
        }
    }
    fn mean(&self) -> f64 {
        self.paid / self.n as f64
    }
    fn err(&self) -> f64 {
        ((self.sq / self.n as f64 - self.mean().powi(2)) / self.n as f64).sqrt()
    }
    fn says(&self, what: &str) {
        let ov: Vec<String> = OVER.iter().zip(self.over).map(|(m, n)| format!("{}×:{}", m / 100, if n == 0 { "-".into() } else { format!("{:.0}", self.n as f64 / n as f64) })).collect();
        println!("{what:<22} {:.4} ±{:.4}  hit 1 in {:.2}  one in: {}", self.mean(), self.err(), self.n as f64 / self.hits.max(1) as f64, ov.join(" "));
    }
}

fn many<T: Send + 'static + Default>(threads: u64, f: impl Fn(u64) -> T + Send + Sync + Clone + 'static, mut and: impl FnMut(T)) {
    let all: Vec<_> = (0..threads)
        .map(|t| {
            let f = f.clone();
            std::thread::spawn(move || f(t))
        })
        .collect();
    for a in all {
        and(a.join().unwrap());
    }
}

fn env(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// The rules, with what `SET` changes of them: `same=6;bolts.0.1=0,120;seats.2=6,14,5;fit=60;grudge=250;falls.0=…;worth.3=…;more=0,10,50`.
fn rules() -> Rules {
    let mut r = RULES;
    for set in std::env::var("SET").unwrap_or_default().split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, to) = set.split_once('=').expect(set);
        let v: Vec<u32> = to.split(',').map(|x| x.trim().parse().expect(set)).collect();
        let at: Vec<&str> = name.split('.').collect();
        let i = |k: usize| at[k].parse::<usize>().expect(set);
        match at[0] {
            "same" => r.same = v[0],
            "poked" => r.poked = v[0],
            "fit" => r.fit = v[0],
            "grudge" => r.grudge = v[0],
            "falls" => r.falls[i(1)] = v.try_into().expect(set),
            "steps" => r.steps[i(1)] = v.try_into().expect(set),
            "worth" => r.worth[i(1)] = v.try_into().expect(set),
            "worthseat" => r.worth_seat = v.try_into().expect(set),
            "bolts" => r.bolts[i(1)][i(2)] = (v[0], v[1]),
            "seats" => r.seats[i(1)] = (v[0], v[1], v[2], v[3]),
            "more" => r.more[i(1)] = v.try_into().expect(set),
            _ => panic!("{set}"),
        }
    }
    r
}

/// `N` spins on each of `T` threads.
#[test]
#[ignore]
fn how_it_pays() {
    let (n, t) = (env("N", 3_000_000), env("T", 4));
    let r = rules();
    // The ordinary game.
    #[derive(Default)]
    struct Play {
        all: Sum,
        grudge: u64,
        natural: u64,
        chain: [u64; 12],
        fits: Sum,
        mult: f64,
        plain: f64,
        thrones: f64,
        count: [u64; 7],
    }
    let mut p = Play::default();
    let start = std::time::Instant::now();
    many(
        t,
        move |k| {
            let mut d = Quick(k * 7_919 + 17);
            let mut p = Play::default();
            let mut g = 0;
            let r = rules();
            for _ in 0..n {
                let mut tape = Vec::new();
                let s = play(&r, g, false, &mut d, &mut tape);
                if s.seat {
                    if s.grudge == 0 && g > 0 && tape.iter().any(|b| matches!(b, Beat::Grudge { .. })) { p.grudge += 1 } else { p.natural += 1 }
                }
                g = s.grudge;
                p.all.add(s.paid);
                let bursts = tape.iter().filter(|b| matches!(b, Beat::Burst { .. })).count();
                p.chain[bursts.min(11)] += 1;
                if tape.iter().any(|b| matches!(b, Beat::Fit { .. })) {
                    p.fits.add(s.paid);
                }
                for b in &tape {
                    match b {
                        Beat::Over { won, mult, paid } => {
                            if *mult > 0 && *won > 0 {
                                p.mult += (*paid - *won) as f64 / 100.0;
                            }
                            p.plain += *won as f64 / 100.0;
                        }
                        Beat::Thrones { at, pays } => {
                            p.thrones += *pays as f64 / 100.0;
                            p.count[(at.count_ones() as usize).min(6)] += 1;
                        }
                        _ => {}
                    }
                }
            }
            p
        },
        |a| {
            p.all.and(&a.all);
            p.grudge += a.grudge;
            p.natural += a.natural;
            p.fits.and(&a.fits);
            p.mult += a.mult;
            p.plain += a.plain;
            p.thrones += a.thrones;
            for (x, y) in p.chain.iter_mut().zip(a.chain) {
                *x += y;
            }
            for (x, y) in p.count.iter_mut().zip(a.count) {
                *x += y;
            }
        },
    );
    let all = p.all.n as f64;
    p.all.says("the ordinary game");
    println!("  plain wins {:.4}, multipliers add {:.4}, thrones {:.4}; fits 1 in {:.0} pay {:.2} each ({:.4})", p.plain / all, p.mult / all, p.thrones / all, all / p.fits.n as f64, p.fits.mean(), p.fits.paid / all);
    println!("  bursts: {:?}", p.chain.iter().map(|c| format!("{:.3}%", *c as f64 / all * 100.0)).collect::<Vec<_>>());
    println!("  thrones: {:?}", p.count.iter().map(|c| format!("{:.3}%", *c as f64 / all * 100.0)).collect::<Vec<_>>());
    println!("  the seat: 1 in {:.1} (four thrones 1 in {:.1}, remembered 1 in {:.1})", all / (p.natural + p.grudge) as f64, all / p.natural as f64, all / p.grudge.max(1) as f64);
    let often = (p.natural + p.grudge) as f64 / all;
    let mut total = p.all.mean();
    for way in 0..3 {
        let mut s = Sum::default();
        let m = n / 60;
        many(
            t,
            move |k| {
                let mut d = Quick(k * 104_729 + 5 + way as u64);
                let mut s = Sum::default();
                let r = rules();
                for _ in 0..m {
                    s.add(sit(&r, way, 4, 0, &mut d, &mut Silent));
                }
                s
            },
            |a| s.and(&a),
        );
        s.says(&format!("way {way} {:?}", r.seats[way]));
        println!("   all of it: {:.4}; under: {}", p.all.mean() + often * s.mean(), UNDER.iter().zip(s.under).map(|(m, n)| format!("{}×:{:.1}%", *m as f64 / 100.0, n as f64 / s.n as f64 * 100.0)).collect::<Vec<_>>().join(" "));
        total += often * s.mean() / 3.0;
    }
    println!("altogether {total:.4}; {:.0} s", start.elapsed().as_secs_f64());
}

/// Whole rounds, as they're played: `N` on each of `T` threads, of each way to play and to sit. (`ONLY`: just the way to play of that number.)
#[test]
#[ignore]
fn proof() {
    let (n, t) = (env("N", 10_000_000), env("T", 8));
    let only = std::env::var("ONLY").ok().and_then(|v| v.parse::<usize>().ok());
    for (play, p) in PLAYS.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
        for way in 0..3 {
            let start = std::time::Instant::now();
            // (Spins are many and cheap; a seat's as much work as a hundred of them.)
            let m = if p.spins { n } else { n / 40 };
            let mut all = Sum::default();
            let mut seats = 0u64;
            many(
                t,
                move |k| {
                    let mut d = Quick(k * 15_485_863 + 7 + way as u64 * 32_452_843 + play as u64 * 49_979_687);
                    let r = rules();
                    let (mut s, mut g, mut seats) = (Sum::default(), 0, 0u64);
                    for _ in 0..m {
                        s.add(if p.spins {
                            let a = super::play(&r, g, play == 1, &mut d, &mut Silent);
                            g = a.grudge;
                            if a.seat {
                                seats += 1;
                                sit(&r, way, a.thrones, a.paid, &mut d, &mut Silent)
                            } else {
                                a.paid
                            }
                        } else {
                            sit(&r, way, if play == 2 { 4 } else { 6 }, 0, &mut d, &mut Silent)
                        });
                    }
                    (s, seats)
                },
                |(s, k)| {
                    all.and(&s);
                    seats += k;
                },
            );
            let price = p.price as f64 / 100.0;
            println!("{:<22} way {way}: pays back {:.5} ±{:.5} of its {price}×; the seat 1 in {:.2}; {} rounds, {:.0} s", p.name, all.mean() / price, all.err() / price, all.n as f64 / seats.max(1) as f64, all.n, start.elapsed().as_secs_f64());
            all.says("");
        }
    }
}

/// What its numbers were as [`proof`] last played them all, and what that came to for each way to play (the three ways to sit are within three thousandths of each other).
const PROVED: (&str, [f64; 4]) = ("d5d822e62984db27", [0.9893, 0.9898, 0.9903, 0.9912]);

/// It pays back what it says it does, 99 of every 100 however it's played: a short look at every way to play and to sit, which finds whatever's far off. How close it really is takes `proof`
/// (420 million spins of each, ten million seats), to be played again when a number changes, and what it came to written in [`PROVED`]. (Poking him paid back 106 of every 100 for an
/// afternoon: a number that made one thing right had been turned, and nothing looked at the other.)
#[test]
fn it_pays_back_what_it_says() {
    use sha2::{Digest, Sha256};
    let prices: Vec<u64> = PLAYS.iter().map(|p| p.price).collect();
    let now: String = Sha256::digest(format!("{RULES:?} {PAYS:?} {THRONES_PAY:?} {prices:?}")).iter().take(8).map(|b| format!("{b:02x}")).collect();
    for (play, p) in PLAYS.iter().enumerate() {
        for way in 0..3 {
            let mut all = Sum::default();
            let n = if p.spins { 1_500_000 } else { 40_000 };
            many(
                4,
                move |k| {
                    let mut d = Quick(k * 86_028_121 + 11 + way as u64 * 32_452_843 + play as u64 * 49_979_687);
                    let (mut s, mut g) = (Sum::default(), 0);
                    for _ in 0..n {
                        s.add(if p.spins {
                            let a = super::play(&RULES, g, play == 1, &mut d, &mut Silent);
                            g = a.grudge;
                            if a.seat { sit(&RULES, way, a.thrones, a.paid, &mut d, &mut Silent) } else { a.paid }
                        } else {
                            sit(&RULES, way, if play == 2 { 4 } else { 6 }, 0, &mut d, &mut Silent)
                        });
                    }
                    s
                },
                |s| all.and(&s),
            );
            let (back, off) = (all.mean() / (p.price as f64 / 100.0), 4.5 * all.err() / (p.price as f64 / 100.0));
            assert!((back - 0.99).abs() < off + 0.006, "{}, way {way}: {back:.4} (±{off:.4})", p.name);
        }
    }
    assert_eq!(now, PROVED.0, "a number of it isn't what it was: play them all again (`proof`), and write here what that came to");
    assert!(PROVED.1.iter().all(|b| (b - 0.99).abs() < 0.0035), "{:?}", PROVED.1);
}
