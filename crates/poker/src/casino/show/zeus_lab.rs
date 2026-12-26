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
}
const OVER: [u64; 9] = [100, 500, 1_000, 2_000, 5_000, 10_000, 50_000, 100_000, 1_000_000];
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
    }
    fn and(&mut self, o: &Sum) {
        self.n += o.n;
        self.paid += o.paid;
        self.sq += o.sq;
        self.hits += o.hits;
        for (a, b) in self.over.iter_mut().zip(o.over) {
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

/// `N` spins on each of `T` threads.
#[test]
#[ignore]
fn how_it_pays() {
    let (n, t) = (env("N", 3_000_000), env("T", 4));
    let r = RULES;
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
            let r = RULES;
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
                let r = RULES;
                for _ in 0..m {
                    s.add(sit(&r, way, 4, 0, &mut d, &mut Silent));
                }
                s
            },
            |a| s.and(&a),
        );
        s.says(&format!("way {way} {:?}", r.seats[way]));
        println!("   all of it: {:.4}", p.all.mean() + often * s.mean());
        total += often * s.mean() / 3.0;
    }
    println!("altogether {total:.4}; {:.0} s", start.elapsed().as_secs_f64());
}
