//! What the machines pay back, by playing them (0.18). Each is played as it's played for chips, rounds after rounds with what it keeps going from one to the next, by every way there is to
//! play it and to go on. What that comes to is written in the machine ([`Proved`]) beside a mark of the very numbers it was played with: turn one of those, and a test wants it proved anew.

use super::super::remaster::Draw;
use super::Play;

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

/// A round that's over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Over {
    /// Hundredths of the bet.
    pub paid: u64,
    /// What the machine keeps after it.
    pub kept: u64,
    /// There was the bonus in it.
    pub bonus: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Sum {
    pub n: u64,
    pub paid: f64,
    sq: f64,
    hits: u64,
    over: [u64; 9],
    /// How many paid under a half, 1, 2, 5, 10, 20, 30, 50, 100 times the bet.
    under: [u64; 9],
}
const UNDER: [u64; 9] = [50, 100, 200, 500, 1_000, 2_000, 3_000, 5_000, 10_000];
const OVER: [u64; 9] = [100, 1_000, 1_500, 5_000, 10_000, 50_000, 100_000, 500_000, 1_000_000];
impl Sum {
    #[inline]
    pub fn add(&mut self, x: u64) {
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
    pub fn and(&mut self, o: &Sum) {
        self.n += o.n;
        self.paid += o.paid;
        self.sq += o.sq;
        self.hits += o.hits;
        for (a, b) in self.over.iter_mut().zip(o.over).chain(self.under.iter_mut().zip(o.under)) {
            *a += b;
        }
    }
    pub fn mean(&self) -> f64 {
        self.paid / self.n.max(1) as f64
    }
    pub fn err(&self) -> f64 {
        // (What always pays the same has none: a hair under nothing isn't to come out of it as no number at all.)
        ((self.sq / self.n as f64 - self.mean().powi(2)).max(0.0) / self.n as f64).sqrt()
    }
    /// One in so many pays something.
    pub fn hit(&self) -> f64 {
        self.n as f64 / self.hits.max(1) as f64
    }
    pub fn says(&self, what: &str) {
        let ov: Vec<String> = OVER.iter().zip(self.over).map(|(m, n)| format!("{}×:{}", m / 100, if n == 0 { "-".into() } else { format!("{:.0}", self.n as f64 / n as f64) })).collect();
        println!("{what:<26} {:.4} ±{:.4}  hit 1 in {:.2}  one in: {}", self.mean(), self.err(), self.n as f64 / self.hits.max(1) as f64, ov.join(" "));
    }
    pub fn low(&self) -> String {
        UNDER.iter().zip(self.under).map(|(m, n)| format!("{}×:{:.1}%", *m as f64 / 100.0, n as f64 / self.n as f64 * 100.0)).collect::<Vec<_>>().join(" ")
    }
}

/// The same on so many threads, and what each came to put together.
pub fn many<T: Send + 'static>(threads: u64, f: impl Fn(u64) -> T + Send + Sync + Clone + 'static, mut and: impl FnMut(T)) {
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

pub fn env(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// What `f` pays on the average, in times the bet: `n` rounds on each of `T` threads, the same ones each time it's asked.
pub fn worth(n: u64, f: impl Fn(&mut Quick) -> u64 + Send + Sync + Clone + 'static) -> f64 {
    let mut all = Sum::default();
    many(env("T", 8), move |k| {
        let (mut d, mut s) = (Quick(k * 15_485_863 + 77), Sum::default());
        (0..n).for_each(|_| s.add(f(&mut d)));
        s
    }, |s| all.and(&s));
    all.mean()
}

/// The number between those two at which it's worth `want`: along the line between the last two on either side of it, again and again.
pub fn solve(name: &str, want: f64, lo: f64, hi: f64, worth: impl Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = ((lo, worth(lo)), (hi, worth(hi)));
    let up = b.1 > a.1;
    if (a.1 - want) * (b.1 - want) > 0.0 {
        println!("{name}: no way to {want:.3} from {lo} ({:.3}) to {hi} ({:.3})", a.1, b.1);
        return if (a.1 - want).abs() < (b.1 - want).abs() { lo } else { hi };
    }
    for _ in 0..12 {
        let x = a.0 + (b.0 - a.0) * ((want - a.1) / (b.1 - a.1)).clamp(0.08, 0.92);
        let w = worth(x);
        if (w < want) == up { a = (x, w) } else { b = (x, w) }
        if (w - want).abs() < want * 0.0008 {
            println!("{name}: {x:.2} ({w:.3})");
            return x;
        }
    }
    let x = a.0 + (b.0 - a.0) * (want - a.1) / (b.1 - a.1);
    println!("{name}: {x:.2} (from {:.3} to {:.3})", a.1, b.1);
    x
}

/// A number that's nearly right, put right: what it's worth as it is and a step further, over the same rounds, and the line through the two. (Every round has a source of its own, or one that goes differently
/// would have all that come after it go differently too, and the step would be lost in that.)
pub fn near(name: &str, want: f64, x: f64, step: f64, n: u64, round: impl Fn(f64, &mut Quick) -> u64 + Send + Sync + Clone + 'static) -> f64 {
    let at = |x: f64| {
        let (mut all, round) = (Sum::default(), round.clone());
        many(env("T", 8), move |k| {
            let (mut d, mut s) = (Quick(k * 15_485_863 + 77), Sum::default());
            for _ in 0..n {
                let own = (d.below(u32::MAX) as u64) << 32 | d.below(u32::MAX) as u64;
                s.add(round(x, &mut Quick(own)));
            }
            s
        }, |s| all.and(&s));
        all
    };
    let (a, b) = (at(x), at(x + step));
    let to = x + (want - a.mean()) * step / (b.mean() - a.mean());
    println!("{name}: {x:.0} is worth {:.4} ±{:.4}, {:.0} {:.4}; {want:.4} at {to:.2}", a.mean(), a.err(), x + step, b.mean());
    to
}

/// Numbers two by two, as a list that's kept (a value, and how often).
pub fn pairs(v: &[u32]) -> &'static [(u32, u32)] {
    Box::leak(v.chunks(2).map(|c| (c[0], c[1])).collect::<Vec<_>>().into_boxed_slice())
}

/// What `SET` changes of a machine's numbers: `name.1.2=3,4;other=5` as (name, places, numbers).
pub fn set() -> Vec<(String, Vec<usize>, Vec<u32>)> {
    let all = std::env::var("SET").unwrap_or_default();
    all.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|set| {
            let (name, to) = set.split_once('=').expect(set);
            let mut at = name.split('.');
            (at.next().unwrap().to_string(), at.map(|x| x.parse().expect(set)).collect(), to.split(',').map(|x| x.trim().parse().expect(set)).collect())
        })
        .collect()
}

/// Whole rounds, as they're played: `N` on each of `T` threads, of each way to play and to go on. (`ONLY`: just the way to play of that number.) `round`: one of them, by the way it's
/// played, the way that's gone on, and what's kept.
pub fn proof(plays: &[Play], ways: usize, round: impl Fn(usize, usize, u64, &mut Quick) -> Over + Send + Sync + Clone + 'static) {
    let (n, t) = (env("N", 10_000_000), env("T", 8));
    let only = std::env::var("ONLY").ok().and_then(|v| v.parse::<usize>().ok());
    for (play, p) in plays.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)) {
        let mut whole = Sum::default();
        for way in 0..ways {
            let start = std::time::Instant::now();
            // (Spins are many and cheap; a bonus is as much work as a hundred of them.)
            let m = if p.spins { n } else { n / 40 };
            let (mut all, mut had) = (Sum::default(), 0u64);
            let r = round.clone();
            many(t, move |k| played(play, way, m, k * 15_485_863 + 7 + way as u64 * 32_452_843 + play as u64 * 49_979_687, &r), |(s, k)| {
                all.and(&s);
                had += k;
            });
            let price = p.price as f64 / 100.0;
            println!("{:<22} way {way}: pays back {:.5} ±{:.5} of its {price}×; the bonus 1 in {:.2}; {} rounds, {:.0} s", p.name, all.mean() / price, all.err() / price, all.n as f64 / had.max(1) as f64, all.n, start.elapsed().as_secs_f64());
            all.says("");
            println!("    under {}", all.low());
            whole.and(&all);
        }
        println!("{:<22} altogether {:.5}", p.name, whole.mean() / (p.price as f64 / 100.0));
    }
}

fn played(play: usize, way: usize, n: u64, seed: u64, round: &impl Fn(usize, usize, u64, &mut Quick) -> Over) -> (Sum, u64) {
    let (mut d, mut s, mut kept, mut had) = (Quick(seed), Sum::default(), 0, 0u64);
    for _ in 0..n {
        let o = round(play, way, kept, &mut d);
        kept = o.kept;
        had += u64::from(o.bonus);
        s.add(o.paid);
    }
    (s, had)
}

/// A machine's numbers as [`proof`] last played them (their [`mark`]), and what that came to for each way to play.
pub struct Proved(pub &'static str, pub &'static [f64]);

/// Its numbers, in a word.
pub fn mark(numbers: String) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(numbers).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// It pays back what it says it does, 99 of every 100 however it's played: a short look at every way to play it and to go on, which finds whatever's far off. How close it really is takes
/// [`proof`] (hundreds of millions of rounds), to be played again when a number changes, and what it came to written in its [`Proved`]. (Poking Zeus paid back 106 of every 100 for an
/// afternoon: a number that made one thing right had been turned, and nothing looked at the other.)
pub fn pays_back(plays: &[Play], ways: usize, now: String, proved: &Proved, round: impl Fn(usize, usize, u64, &mut Quick) -> Over + Send + Sync + Clone + 'static) {
    for (play, p) in plays.iter().enumerate() {
        for way in 0..ways {
            let mut all = Sum::default();
            let n = if p.spins { 1_500_000 } else { 40_000 };
            let r = round.clone();
            many(4, move |k| played(play, way, n, k * 86_028_121 + 11 + way as u64 * 32_452_843 + play as u64 * 49_979_687, &r), |(s, _)| all.and(&s));
            let (back, off) = (all.mean() / (p.price as f64 / 100.0), 4.5 * all.err() / (p.price as f64 / 100.0));
            assert!((back - 0.99).abs() < off + 0.006, "{}, way {way}: {back:.4} (±{off:.4})", p.name);
        }
    }
    assert_eq!(mark(now), proved.0, "a number of it isn't what it was: play them all again (`proof`), and write here what that came to");
    assert!(proved.1.len() == plays.len() && proved.1.iter().all(|b| (b - 0.99).abs() < 0.0035), "{:?}", proved.1);
}
