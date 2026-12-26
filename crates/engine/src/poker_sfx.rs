//! The sounds of the poker table and the casino's games. The table's own (cards, chips, the
//! check's knock, the pot, the win, and the turn, clock and time bank bells) are 0.13.6's, made
//! fresh each time in `table_sfx`; the casino's games play 0.13.28's own files (`bands`: the
//! casino's `c_*`, the slots' bands) as it does; Plinko's pegs and buckets are made below. 48 kHz
//! stereo, a little to the side they happen on.

use std::f32::consts::TAU;

const RATE: f32 = 48_000.0;

/// Roulette's timing, in seconds from the launch, shared by the wheel on screen and its
/// sounds so the clicks land with the ball. Measured against a real wheel's: the ball goes
/// round the track a good six times, slowing (fast at first, air and friction, then more
/// gently), leaves it, hits a diamond on the way down the cone, and hops a few pockets before it
/// settles; the wheel keeps turning the whole time and after. (Until 0.10.0 the whole spin took
/// 5.2 s, the ball fell in after 2.3, and the wheel braked to a dead stop with it.)
pub mod roulette {
    /// The ball leaves the track.
    pub const LEAVE_S: f32 = 5.6;
    /// It hits a diamond on the way down the cone.
    pub const DIAMOND_S: f32 = LEAVE_S + 0.42;
    /// It drops into the pockets the first time.
    pub const POCKETS_S: f32 = LEAVE_S + 0.7;
    /// Its hops from pocket to pocket: (seconds in the air, how high, of the wheel's radius).
    pub const HOPS: [(f32, f32); 4] = [(0.40, 0.10), (0.32, 0.07), (0.25, 0.045), (0.18, 0.025)];
    /// Still in its pocket (a little rattle after the last hop).
    pub const SETTLED_S: f32 = POCKETS_S + 0.40 + 0.32 + 0.25 + 0.18 + 0.12;
    /// The number's called.
    pub const RESULT_S: f32 = SETTLED_S + 0.35;

    // The ball's speed round the wheel (rad/s): A·e^(-t/τ) + B, 13.5 at the launch and 3.4 as
    // it leaves the track.
    const TAU_S: f32 = 3.2;
    const A: f32 = 12.225;
    const B: f32 = 1.275;

    /// The ball's speed (rad/s, against the table) at `t`.
    pub fn ball_speed(t: f32) -> f32 {
        A * (-t / TAU_S).exp() + B
    }

    /// How far the ball has gone round (radians) by `t`.
    pub fn ball_run(t: f32) -> f32 {
        B * t + A * TAU_S * (1.0 - (-t / TAU_S).exp())
    }

    /// When each hop lands (seconds from the launch).
    pub fn landings() -> [f32; 4] {
        let mut at = POCKETS_S;
        let mut out = [0.0; 4];
        for (i, (d, _)) in HOPS.iter().enumerate() {
            at += d;
            out[i] = at;
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cue {
    /// The hand dealt (the poker table): the cards' slide, the deck's thump 42 ms in.
    Deal,
    /// A card dealt off the shoe (the casino's tables): its slide, landing as it ends.
    Card,
    /// A card turned face up.
    Flip,
    /// Chips put in (a bet, a call, a blind).
    Chips,
    /// A knock on the table.
    Check,
    /// Cards pushed away.
    Fold,
    /// Everything in.
    AllIn,
    /// The pot sliding over to whoever won it.
    Pot,
    /// It's my turn.
    Turn,
    /// I won.
    Win,
    /// My clock is running out.
    Hurry,
    /// A second going by in someone's last five.
    Tick,
    /// The tick three semitones higher (A6 to the tick's F#6): 0.13.28 ticks a turn's last seconds
    /// in one of the two, and its time bank's in the other (see the table's sounds); Ember
    /// Respins' empty respins tick this one.
    TickUp,
    /// Someone's time ran out and their time bank started.
    TimeBank,
    /// Someone's time (and bank) ran out: folded (or checked) for them.
    TimeOut,
    // Pyr Casino.
    /// Slot reels set spinning: a ratchet's whirr.
    ReelSpin,
    /// A reel coming to rest.
    ReelStop,
    /// A small win: two bright notes.
    WinSmall,
    /// A big win: a rising run and coins pouring.
    WinBig,
    /// The Phoenix Jackpot: a fanfare.
    Jackpot,
    /// A roulette ball circling the wheel.
    BallRoll,
    /// The ball rattling into a pocket.
    BallDrop,
    /// Dice shaken and thrown down the table.
    DiceRoll,
    /// A keno ball out of the machine.
    KenoBall,
    /// One coin (a win counting up).
    Coin,
    // Bomb Pots.
    /// The prize wheel: a ratchet slowing to a stop, and a ding.
    Wheel,
    /// The fuse burning down: a sizzle.
    Fuse,
    /// The bomb going off.
    Boom,
    // Plinko (0.13.5).
    /// A ball striking a gold peg on this row (from the top): a small bright ring, half a
    /// semitone higher each row down.
    Peg(u8),
    /// A ball dropping into a bucket this many from the middle: a thump and a ding, a step and a
    /// half higher (and a little louder) each bucket out.
    Bucket(u8),
    /// A level reached (0.16.29): the medal coming down, its thud, and four bells going up. (In time with `casino::rise`.)
    LevelUp,
    /// A new tier: the old medal shaking till it bursts, the new one's landing, and a fanfare of bells.
    TierUp,
    /// Something smaller earned (0.16.29): an achievement, a mission. Two bells, a fourth apart, and a little light on them.
    Earned,
    /// One of the Reel Row machines' own sounds (`bands::BANDS`, 0.13.28's files).
    Band(u16),
    /// One of those, played this many hundredths of a semitone higher (faster; lower when
    /// negative), as 0.13.28's big wins play theirs.
    BandUp(u16, i16),
    // Dominó (0.13.11).
    /// A tile laid on the line: a knock and two clicks.
    DomTile,
    /// The hand's first tile (la salida): the same, harder and lower.
    DomOpen,
    /// The hand's last tile slammed down (¡Dominó!): a harder knock and click, and the line's
    /// tiles rattling after it.
    DomSlam,
    /// The tiles shuffled face down for a hand (a second and a half).
    DomShuffle,
    // The store (0.16.31).
    /// A chest: its lock shaking, something under the lid getting louder, for two seconds; and its lid flying open, what was in it raining down. (Two of them: a
    /// click goes on to the lid at once, and the sound of that has to come with it.)
    StoreChest,
    StoreLid,
    /// A pack: its foil crackling, for 1.8 seconds; and torn open.
    StorePack,
    StoreTorn,
    /// Lux coming: glass, struck.
    StoreLux,
    /// One of what was in it turned face up, by how seldom it is (`pyr_poker::store::Rarity`, 0 to 3).
    StoreShown(u8),
}

impl Cue {
    /// Whether it says I'm wanted at the table: it's my turn, or my time at it's running out. (The one thing that's heard from a table beside the one I'm at.)
    pub fn calls_me(self) -> bool {
        matches!(self, Cue::Turn | Cue::Hurry)
    }
}

/// A small, fast noise (the same every time, so a sound is the same every time).
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn ms(n: f32) -> usize {
    (n / 1000.0 * RATE) as usize
}

/// A clay chip's click: a short burst of two inharmonic partials and a tick of noise.
fn click(out: &mut [f32], at: usize, amp: f32, pitch: f32, seed: u32) {
    let len = ms(70.0);
    let mut n = Noise(seed.max(1));
    for i in 0..len {
        let t = i as f32 / RATE;
        let env = (-t * 90.0).exp();
        let tone = (TAU * pitch * t).sin() * 0.6 + (TAU * pitch * 2.76 * t).sin() * 0.35 + (TAU * pitch * 5.4 * t).sin() * 0.15;
        let tick = if i < ms(3.0) { n.next() * (1.0 - i as f32 / ms(3.0) as f32) } else { 0.0 };
        if let Some(o) = out.get_mut(at + i) {
            *o += (tone * env * 0.7 + tick * 0.5) * amp;
        }
    }
}

/// A soft bell note.
fn bell(out: &mut [f32], at: usize, freq: f32, dur_ms: f32, amp: f32) {
    let len = ms(dur_ms);
    for i in 0..len {
        let t = i as f32 / RATE;
        let attack = (i as f32 / ms(5.0) as f32).min(1.0);
        let env = attack * (-t * 5.0 / (dur_ms / 1000.0)).exp();
        let w = (TAU * freq * t).sin() + 0.3 * (TAU * 2.0 * freq * t).sin() + 0.08 * (TAU * 3.01 * freq * t).sin();
        if let Some(o) = out.get_mut(at + i) {
            *o += w * env * amp;
        }
    }
}

/// Something heavy landing: a low thump that drops as it goes, and the dull knock of what it lands on.
fn thud(out: &mut [f32], at: usize, amp: f32) {
    let mut turn = 0.0f32;
    for i in 0..ms(420.0) {
        let t = i as f32 / RATE;
        turn += TAU * (46.0 + 62.0 * (-t * 22.0).exp()) / RATE;
        let env = (i as f32 / ms(2.0) as f32).min(1.0) * (-t * 9.5).exp();
        if let Some(o) = out.get_mut(at + i) {
            *o += (turn.sin() + 0.25 * (2.0 * turn).sin()) * env * amp * 0.62;
        }
    }
    knock(out, at, amp * 0.45);
}

/// The air of something coming, louder till it's here, and gone at once.
fn rush(out: &mut [f32], at: usize, len: usize, amp: f32) {
    let mut n = Noise(613);
    let (mut lp, mut prev) = (0.0f32, 0.0f32);
    for i in 0..len {
        let u = i as f32 / len as f32;
        lp += (n.next() - lp) * (0.04 + 0.30 * u);
        let hp = lp - prev * 0.5;
        prev = lp;
        if let Some(o) = out.get_mut(at + i) {
            *o += hp * u.powi(3) * (((len - i) as f32) / ms(8.0) as f32).min(1.0) * amp;
        }
    }
}

/// A note going up an octave and a half, trembling faster as it goes.
fn climb(out: &mut [f32], at: usize, len: usize, amp: f32) {
    let mut turn = 0.0f32;
    for i in 0..len {
        let u = i as f32 / len as f32;
        turn += TAU * 130.81 * 2f32.powf(1.5 * u * u) / RATE;
        let shake = 0.62 + 0.38 * (TAU * (9.0 + 13.0 * u) * i as f32 / RATE).sin();
        if let Some(o) = out.get_mut(at + i) {
            *o += (turn.sin() + 0.45 * (2.0 * turn).sin() + 0.2 * (3.0 * turn).sin()) * u.powf(1.5) * shake * (((len - i) as f32) / ms(12.0) as f32).min(1.0) * amp;
        }
    }
}

/// Filtered noise with an envelope: a card's swish or snap (0.13.0's).
fn swish(out: &mut [f32], at: usize, len: usize, amp: f32, bright: f32, seed: u32) {
    let mut n = Noise(seed.max(1));
    let (mut lp, mut prev) = (0.0f32, 0.0f32);
    for i in 0..len {
        let t = i as f32 / len as f32;
        let env = (t / 0.08).min(1.0) * (1.0 - t).powf(2.5);
        let x = n.next();
        lp += (x - lp) * bright;
        // A touch of high-pass so it's crisp, not a rumble.
        let hp = lp - prev * 0.6;
        prev = lp;
        if let Some(o) = out.get_mut(at + i) {
            *o += hp * env * amp;
        }
    }
}

/// Where each tile's click comes in dominó's shuffle (samples from its start; as 0.13.28 has
/// them, fitted to the sample).
const SHUFFLE_AT: [usize; 32] = [
    0, 2361, 4741, 7140, 8144, 10575, 13025, 15494, 16545, 19045, 21565, 22650, 25202, 27772, 30362, 31494, 34116, 36756, 39415, 40595, 43286, 45996, 47210, 49952, 52713, 55492, 56754, 59566,
    62396, 63692, 66554, 69436,
];

/// Dominó's tiles shuffled face down: the tiles sliding over the felt, and their clicks against
/// each other, thirty-two of them over a second and a half (0.13.28's, sample for sample).
fn shuffle(o: &mut [f32]) {
    swish(o, 0, ms(1400.0), 0.36, 0.18, 421);
    for (k, at) in SHUFFLE_AT.into_iter().enumerate() {
        click(o, at, 0.24 + 0.2 * ((4 * k) % 7) as f32 / 7.0, 1900.0 + (211.0 * k as f32) % 1300.0, 431 + k as u32);
    }
}

/// A knuckle on felt: a low, damped thump.
fn knock(out: &mut [f32], at: usize, amp: f32) {
    let len = ms(90.0);
    let mut n = Noise(99);
    let mut lp = 0.0f32;
    for i in 0..len {
        let t = i as f32 / RATE;
        let env = (-t * 55.0).exp();
        let f = 150.0 - 60.0 * (t * 20.0).min(1.0);
        lp += (n.next() - lp) * 0.08;
        if let Some(o) = out.get_mut(at + i) {
            *o += ((TAU * f * t).sin() * 0.8 + lp * 0.9) * env * amp;
        }
    }
}

/// The table's own sounds as 0.13.6 made them new (chips that ring, cards that slide and snap, the
/// felt, the rail, a better win; the turn, hurry, tick and time bank bells with them): a fresh one
/// each time, as 0.13.28 makes them (`table_sfx`). As made, before they're placed (and held under
/// full scale: `render`).
fn table_sound(c: Cue) -> Option<Vec<f32>> {
    use crate::table_sfx as t;
    let mut rng = fresh();
    let o = match c {
        Cue::Deal => t::deal(&mut rng),
        Cue::Card => t::card(&mut rng),
        Cue::Flip => t::street(&mut rng),
        Cue::Chips => t::chips(&mut rng),
        Cue::Check => t::check(&mut rng),
        Cue::Fold => t::fold(&mut rng),
        Cue::AllIn => t::all_in(&mut rng),
        Cue::Pot => t::pot(&mut rng),
        Cue::Turn => t::turn(),
        Cue::Win => t::win(&mut rng),
        Cue::Hurry => t::hurry(),
        Cue::Tick => t::tick(1.0, &mut rng),
        Cue::TickUp => t::tick(2f32.powf(3.0 / 12.0), &mut rng),
        Cue::TimeBank => t::time_bank(),
        Cue::TimeOut => t::time_out(&mut rng),
        _ => return None,
    };
    Some(o)
}

/// Randomness for a table sound, fresh each time (the clock and a count).
fn fresh() -> crate::table_sfx::Rng {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    crate::table_sfx::Rng::new(now ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// What 0.13.28 plays from its own files (the casino's `c_<cue>`, carved out of it: `bands`) for the
/// casino's cues: every game's but Plinko's pegs and buckets, made here, and the poker table's own
/// (chips, cards, the felt), made fresh each time (`table_sfx`) wherever they're heard. Heard off
/// 0.13.28 at dice, Keno, roulette and craps; the slots' own band replaces some at the slots.
pub fn casino_file(c: Cue) -> Option<&'static str> {
    Some(match c {
        Cue::ReelSpin => "c_reelspin",
        Cue::ReelStop => "c_reelstop",
        Cue::WinSmall => "c_winsmall",
        Cue::WinBig => "c_winbig",
        Cue::Jackpot => "c_jackpot",
        Cue::BallRoll => "c_ballroll",
        Cue::BallDrop => "c_balldrop",
        Cue::DiceRoll => "c_diceroll",
        Cue::KenoBall => "c_kenoball",
        Cue::Coin => "c_coin",
        Cue::Wheel => "c_wheel",
        Cue::Fuse => "c_fuse",
        Cue::Boom => "c_boom",
        _ => return None,
    })
}

/// How long 0.13.28 lets a casino file play, where it cuts it short: the fuse at 900 ms, 0.13.0's
/// own fuse's length (its file is 1.02 s; heard on 0.13.28 at All or Nothing, cut at 0.900 s to
/// the sample, twice).
fn file_cut(c: Cue) -> Option<usize> {
    match c {
        Cue::Fuse => Some(ms(900.0)),
        _ => None,
    }
}

/// The sound, mono.
pub fn render_mono(c: Cue) -> Vec<f32> {
    if let Some(mut o) = table_sound(c) {
        let peak = o.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if peak > 0.9 {
            for x in &mut o {
                *x *= 0.9 / peak;
            }
        }
        return o;
    }
    if let Some(i) = casino_file(c).and_then(crate::bands::id) {
        let mut o: Vec<f32> = crate::bands::render(i, 0.0).chunks(2).map(|x| (x[0] + x[1]) * 0.5).collect();
        if let Some(n) = file_cut(c) {
            o.truncate(n);
        }
        return o;
    }
    if let Cue::Band(i) = c {
        return crate::bands::render(i, 0.0).chunks(2).map(|x| (x[0] + x[1]) * 0.5).collect();
    }
    if let Cue::BandUp(i, up) = c {
        return crate::bands::render_up(i, up, 0.0).chunks(2).map(|x| (x[0] + x[1]) * 0.5).collect();
    }
    let len = match c {
        Cue::Peg(_) => ms(90.0),
        Cue::Bucket(_) => ms(390.0),
        Cue::DomTile | Cue::DomOpen => ms(90.0),
        Cue::DomSlam => ms(225.0),
        Cue::DomShuffle => ms(1500.0),
        Cue::LevelUp => ms(2100.0),
        Cue::TierUp => ms(4400.0),
        Cue::Earned => ms(1100.0),
        Cue::StoreChest => ms(2100.0),
        Cue::StoreLid => ms(2300.0),
        Cue::StorePack => ms(1900.0),
        Cue::StoreTorn => ms(1300.0),
        Cue::StoreLux => ms(2300.0),
        Cue::StoreShown(rare) => ms([420.0, 900.0, 1500.0, 3000.0][rare.min(3) as usize]),
        _ => 0,
    };
    let mut o = vec![0.0f32; len];
    match c {
        // As 0.13.28 makes them, sample for sample (fitted to what it played, every row and
        // bucket heard: a G6 bell with a click a fifth over it, up half a semitone a row; a knock
        // and a C5 bell, up a step and a half a bucket from the middle).
        Cue::Peg(row) => {
            let f = 1567.98 * 2f32.powf(row as f32 / 24.0);
            bell(&mut o, 0, f, 90.0, 0.05);
            click(&mut o, 0, 0.09, f * 1.5, 91 + row as u32);
        }
        Cue::Bucket(k) => {
            knock(&mut o, 0, 0.5);
            bell(&mut o, ms(10.0), 523.25 * 2f32.powf(1.5 * k as f32 / 12.0), 380.0, 0.1 + 0.02 * k as f32);
        }
        // Dominó's, as 0.13.28 makes them, sample for sample (fitted to what it played: every
        // tile laid, every hand won by a tile, every hand's shuffle the same sound).
        Cue::DomTile => {
            knock(&mut o, 0, 0.35);
            click(&mut o, 0, 0.42, 2350.0, 401);
            click(&mut o, ms(9.0), 0.30, 3100.0, 403);
        }
        Cue::DomOpen => {
            knock(&mut o, 0, 0.65);
            click(&mut o, 0, 0.54, 2100.0, 401);
            click(&mut o, ms(12.0), 0.4, 3100.0, 403);
        }
        Cue::DomSlam => {
            knock(&mut o, 0, 0.95);
            click(&mut o, 0, 0.66, 1850.0, 401);
            click(&mut o, ms(15.0), 0.5, 3100.0, 403);
            for (k, at) in [40.0, 65.0, 90.0, 110.0, 135.0, 155.0].into_iter().enumerate() {
                click(&mut o, ms(at), 0.16 - 0.02 * k as f32, 2600.0 + (173.0 * k as f32) % 600.0, 411 + k as u32);
            }
        }
        Cue::DomShuffle => shuffle(&mut o),
        Cue::LevelUp => {
            rush(&mut o, 0, ms(300.0), 0.30);
            thud(&mut o, ms(300.0), 0.68);
            // (C major, up: C5, E5, G5 and the C over it, that one let ring.)
            for (at, f, long, amp) in [(330.0, 523.25, 800.0, 0.17), (430.0, 659.26, 800.0, 0.17), (530.0, 783.99, 900.0, 0.18), (650.0, 1046.50, 1400.0, 0.22)] {
                bell(&mut o, ms(at), f, long, amp);
            }
            bell(&mut o, ms(650.0), 523.25, 1400.0, 0.10);
            for (i, f) in [2093.0, 2637.0, 3136.0].into_iter().enumerate() {
                bell(&mut o, ms(820.0 + 95.0 * i as f32), f, 520.0, 0.035);
            }
        }
        Cue::TierUp => {
            // The old one shakes: a rattle that quickens, over a note climbing under it.
            let mut at = 40.0;
            let mut k = 0;
            while at < 830.0 {
                let u = at / 850.0;
                click(&mut o, ms(at), 0.05 + 0.20 * u, 1500.0 + 1300.0 * u, 501 + k);
                at += 96.0 - 66.0 * u;
                k += 1;
            }
            climb(&mut o, 0, ms(850.0), 0.16);
            // It bursts; the new one comes down and lands.
            thud(&mut o, ms(850.0), 0.70);
            swish(&mut o, ms(850.0), ms(520.0), 0.60, 0.55, 547);
            for k in 0..9 {
                click(&mut o, ms(900.0 + 41.0 * k as f32), 0.15 - 0.013 * k as f32, 2300.0 + (389.0 * k as f32) % 1500.0, 551 + k);
            }
            thud(&mut o, ms(1200.0), 0.80);
            // A fanfare: G4, C5, E5, G5, then the whole of it an octave up.
            for (at, f, amp) in [(1230.0, 392.0, 0.13), (1340.0, 523.25, 0.14), (1450.0, 659.26, 0.15), (1560.0, 783.99, 0.16)] {
                bell(&mut o, ms(at), f, 900.0, amp);
            }
            for (f, amp) in [(261.63, 0.12), (523.25, 0.13), (659.26, 0.12), (783.99, 0.13), (1046.50, 0.19)] {
                bell(&mut o, ms(1720.0), f, 2500.0, amp);
            }
            for i in 0..12 {
                bell(&mut o, ms(1950.0 + 118.0 * i as f32), [2093.0, 2637.0, 3136.0, 4186.0][(i * 7) % 4], 480.0, 0.030 * (1.0 - i as f32 / 15.0));
            }
        }
        Cue::Earned => {
            for (at, f, long, amp) in [(0.0, 783.99, 620.0, 0.115), (105.0, 1046.50, 950.0, 0.135)] {
                bell(&mut o, ms(at), f, long, amp);
            }
            for (i, f) in [2093.0, 3136.0].into_iter().enumerate() {
                bell(&mut o, ms(250.0 + 80.0 * i as f32), f, 460.0, 0.022);
            }
        }
        Cue::StoreChest => {
            // The lock: iron, shaken harder each time.
            for (i, at) in [120.0f32, 205.0, 640.0, 715.0, 790.0, 1160.0, 1225.0, 1290.0, 1355.0, 1560.0, 1612.0, 1664.0, 1716.0, 1768.0, 1820.0].into_iter().enumerate() {
                let u = at / 1900.0;
                knock(&mut o, ms(at), 0.10 + 0.22 * u);
                click(&mut o, ms(at), 0.06 + 0.16 * u, 720.0 + (233.0 * i as f32) % 480.0, 601 + i as u32);
            }
            climb(&mut o, ms(500.0), ms(1500.0), 0.17);
            rush(&mut o, ms(1250.0), ms(750.0), 0.42);
        }
        Cue::StoreLid => {
            thud(&mut o, 0, 0.64);
            swish(&mut o, 0, ms(900.0), 0.55, 0.50, 631);
            for (f, amp) in [(261.63, 0.10), (392.0, 0.09), (523.25, 0.11), (783.99, 0.09)] {
                bell(&mut o, ms(20.0), f, 1700.0, amp);
            }
            // And the rain of it: thick at first, the last few by themselves.
            for k in 0..34u32 {
                let u = k as f32 / 34.0;
                click(&mut o, ms(160.0 + 1500.0 * u.powf(1.5)), 0.17 * (1.0 - 0.75 * u), 2000.0 + (467.0 * k as f32) % 2100.0, 641 + k);
            }
            for (i, f) in [2093.0, 2637.0, 3136.0, 4186.0, 3136.0].into_iter().enumerate() {
                bell(&mut o, ms(350.0 + 130.0 * i as f32), f, 620.0, 0.030);
            }
        }
        Cue::StorePack => {
            // Foil: crackles closer and closer together.
            let (mut at, mut k) = (260.0f32, 0u32);
            while at < 1_740.0 {
                let u = at / 1_800.0;
                swish(&mut o, ms(at), ms(26.0 + (k * 13 % 5) as f32 * 9.0), 0.13 + 0.26 * u, 0.80, 701 + k);
                at += 150.0 - 112.0 * u + (k * 29 % 7) as f32 * 6.0;
                k += 1;
            }
            rush(&mut o, ms(1_050.0), ms(750.0), 0.45);
        }
        Cue::StoreTorn => {
            // Torn across, and what's in it let out.
            swish(&mut o, 0, ms(460.0), 0.95, 0.90, 757);
            swish(&mut o, ms(40.0), ms(700.0), 0.45, 0.35, 761);
            thud(&mut o, ms(10.0), 0.50);
            for (i, f) in [1046.50f32, 1567.98, 2093.0, 2637.0, 3136.0].into_iter().enumerate() {
                bell(&mut o, ms(50.0 + 62.0 * i as f32), f, 900.0, 0.055);
            }
        }
        Cue::StoreLux => {
            rush(&mut o, 0, ms(350.0), 0.30);
            // (E, and the bright notes over it: glass has a fifth and an octave and a bit in it.)
            for (i, f) in [659.26f32, 987.77, 1318.51, 1661.22, 1975.53, 2637.02].into_iter().enumerate() {
                bell(&mut o, ms(350.0 + 70.0 * i as f32), f, 1_500.0 - 90.0 * i as f32, 0.105 - 0.008 * i as f32);
                bell(&mut o, ms(350.0 + 70.0 * i as f32), f * 2.76, 420.0, 0.028);
            }
            for i in 0..8u32 {
                bell(&mut o, ms(850.0 + 105.0 * i as f32), [3322.4f32, 3951.1, 5274.0, 3322.4][(i as usize * 3) % 4], 380.0, 0.024 * (1.0 - i as f32 / 10.0));
            }
        }
        Cue::StoreShown(rare) => {
            swish(&mut o, 0, ms(150.0), 0.34, 0.60, 801 + rare as u32);
            knock(&mut o, ms(120.0), 0.22);
            match rare {
                0 => bell(&mut o, ms(130.0), 523.25, 280.0, 0.055),
                1 => {
                    for (at, f, amp) in [(140.0, 783.99, 0.10), (225.0, 1174.66, 0.115)] {
                        bell(&mut o, ms(at), f, 640.0, amp);
                    }
                }
                2 => {
                    for (i, f) in [659.26f32, 830.61, 987.77, 1318.51].into_iter().enumerate() {
                        bell(&mut o, ms(140.0 + 72.0 * i as f32), f, 1_100.0 - 60.0 * i as f32, 0.12);
                    }
                    for (i, f) in [2637.0, 3322.4, 3951.1].into_iter().enumerate() {
                        bell(&mut o, ms(470.0 + 90.0 * i as f32), f, 480.0, 0.030);
                    }
                }
                _ => {
                    thud(&mut o, ms(120.0), 0.85);
                    for (at, f, amp) in [(140.0, 523.25, 0.14), (235.0, 659.26, 0.14), (330.0, 783.99, 0.15), (425.0, 1046.50, 0.16)] {
                        bell(&mut o, ms(at), f, 1_000.0, amp);
                    }
                    for (f, amp) in [(261.63, 0.13), (523.25, 0.13), (659.26, 0.12), (783.99, 0.13), (1318.51, 0.16)] {
                        bell(&mut o, ms(560.0), f, 2_300.0, amp);
                    }
                    for i in 0..12 {
                        bell(&mut o, ms(780.0 + 112.0 * i as f32), [2093.0, 2637.0, 3136.0, 4186.0][(i * 7) % 4], 480.0, 0.034 * (1.0 - i as f32 / 15.0));
                    }
                }
            }
        }
        _ => {}
    }
    // Never past full scale.
    let peak = o.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > 0.9 {
        for x in &mut o {
            *x *= 0.9 / peak;
        }
    }
    o
}

/// Sounds made ready to be played from the middle ([`soon`]).
static READY: std::sync::Mutex<Vec<(Cue, Vec<f32>)>> = std::sync::Mutex::new(Vec::new());
/// As many of them as are kept, the oldest gone first.
const KEPT_READY: usize = 8;

/// Has these made on a thread of their own, to be there when they're played: the long ones take a while to make (a Legendary turned over has three seconds of bells
/// in it), and that was in the very frame it was turned over in. (Only what's the same each time it's played.)
pub fn soon(cues: Vec<Cue>) {
    let _ = std::thread::Builder::new().name("pyr-cues".into()).spawn(move || {
        for c in cues {
            if READY.lock().is_ok_and(|r| r.iter().any(|(have, _)| *have == c)) {
                continue;
            }
            let made = render(c, 0.0);
            if let Ok(mut r) = READY.lock() {
                r.push((c, made));
                let more = r.len().saturating_sub(KEPT_READY);
                r.drain(..more);
            }
        }
    });
}

/// The sound, 48 kHz stereo (interleaved), placed `pan` (-1 left to 1 right).
pub fn render(c: Cue, pan: f32) -> Vec<f32> {
    // (Made already: never waited for.)
    if pan == 0.0
        && let Ok(r) = READY.try_lock()
        && let Some((_, made)) = r.iter().find(|(have, _)| *have == c)
    {
        return made.clone();
    }
    if let Some(i) = casino_file(c).and_then(crate::bands::id) {
        let mut o = crate::bands::render(i, pan);
        if let Some(n) = file_cut(c) {
            o.truncate(n * 2);
        }
        return o;
    }
    if let Cue::Band(i) = c {
        return crate::bands::render(i, pan);
    }
    if let Cue::BandUp(i, up) = c {
        return crate::bands::render_up(i, up, pan);
    }
    // The pot in its two parts, placed apart as 0.13.28 places them (`pan` is the winner's, as the
    // chips' are): the push halfway toward the winner, the stacks where the chips go (R/L 2.3 dB
    // over the push and 5.1 over the stacks, at a side seat).
    if c == Cue::Pot {
        let mut rng = fresh();
        let (push, stacks) = crate::table_sfx::pot_parts(&mut rng);
        let mut st = crate::table_sfx::place(&push, pan * 0.49, false);
        st.resize(stacks[0].len() * 2, 0.0);
        for stack in &stacks {
            for (o, x) in st.iter_mut().zip(crate::table_sfx::place(stack, (pan + rng.range(-JITTER, JITTER)).clamp(-1.0, 1.0), false)) {
                *o += x;
            }
        }
        return held(st);
    }
    // A bet's chips, each a little to one side or the other of where they're put (0.13.28's
    // spread half a dB either way from a side seat, its casino's 4%).
    if c == Cue::Chips {
        let mut rng = fresh();
        return held(crate::table_sfx::place(&crate::table_sfx::chips(&mut rng), (pan + rng.range(-JITTER, JITTER)).clamp(-1.0, 1.0), false));
    }
    // The all-in in its parts, placed as 0.13.28 places them (`table_sfx::all_in_stereo`).
    if c == Cue::AllIn {
        return held(crate::table_sfx::all_in_stereo(pan, &mut fresh()));
    }
    // The time bank's bells spread across where it's placed (`table_sfx::time_bank_stereo`).
    if c == Cue::TimeBank {
        return held(crate::table_sfx::time_bank_stereo(pan));
    }
    // My turn's bells spread the same way.
    if c == Cue::Turn {
        return held(crate::table_sfx::turn_stereo(pan));
    }
    // My win's bells spread wider, and its chips each somewhere about it (`table_sfx::win_parts`).
    if c == Cue::Win {
        return held(crate::table_sfx::win_stereo(pan, &mut fresh()));
    }
    if let Some(mono) = table_sound(c) {
        // Placed (the cards, dealt, turned and folded, in 0.13.28's room).
        return held(crate::table_sfx::place(&mono, pan, matches!(c, Cue::Deal | Cue::Card | Cue::Flip | Cue::Fold)));
    }
    crate::table_sfx::place(&render_mono(c), pan, false)
}

/// A table sound finished as 0.13.28 finishes them: turned down if either side goes over 0.85, then
/// each side softly clipped (tanh), sample by sample, before the cue's and the sounds' volume. So
/// its loudest comes to 0.691 at most (a check's knock peaks 0.387 a side in the middle and 0.387 on
/// the near side at a side seat, at 0.8 and the sounds at 70%; a turned card 0.435 at 0.9, 0.339 at
/// 0.7), and its loud moments are rounded: from a side seat 0.13.28's far side is 0.553 of the near
/// where both are quiet, 0.634 at the loudest, as tanh bends them (heard at checks, chips and folds,
/// within 0.005 from 0.3 to 0.7).
fn held(mut st: Vec<f32>) -> Vec<f32> {
    let peak = st.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let k = if peak > TABLE_HOLD { TABLE_HOLD / peak } else { 1.0 };
    for x in &mut st {
        *x = (*x * k).tanh();
    }
    st
}

/// How far either way 0.13.28 puts each bet's chips, and each of the pot's stacks, from where
/// they're placed (its bets from a side seat 4.70-5.21 dB, the middle half, where the rebuild's
/// were all 5.02; the pot's stacks 0.4 dB apart from one to the next).
const JITTER: f32 = 0.04;

/// Where 0.13.28 turns a table sound down before its soft clipping (and so how loud its louder side
/// gets at most, `TABLE_PEAK`: tanh 0.85).
const TABLE_HOLD: f32 = 0.85;
#[cfg(test)]
const TABLE_PEAK: f32 = 0.69107;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_there_and_never_clips() {
        for c in [Cue::Deal, Cue::Card, Cue::Flip, Cue::Chips, Cue::Check, Cue::Fold, Cue::AllIn, Cue::Pot, Cue::Turn, Cue::Win, Cue::Hurry, Cue::Tick, Cue::TickUp, Cue::TimeBank, Cue::TimeOut, Cue::ReelSpin, Cue::ReelStop, Cue::WinSmall, Cue::WinBig, Cue::Jackpot, Cue::BallRoll, Cue::BallDrop, Cue::DiceRoll, Cue::KenoBall, Cue::Coin, Cue::Wheel, Cue::Fuse, Cue::Boom, Cue::Peg(0), Cue::Peg(15), Cue::Bucket(0), Cue::Bucket(8), Cue::DomTile, Cue::DomOpen, Cue::DomSlam, Cue::DomShuffle, Cue::LevelUp, Cue::TierUp, Cue::Earned, Cue::StoreChest, Cue::StoreLid, Cue::StorePack, Cue::StoreTorn, Cue::StoreLux, Cue::StoreShown(0), Cue::StoreShown(1), Cue::StoreShown(2), Cue::StoreShown(3)] {
            let s = render(c, 0.3);
            assert!(s.len() > 2000, "{c:?}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.02 && peak <= 0.91, "{c:?} {peak}");
            assert!(s.iter().all(|x| x.is_finite()));
        }
    }

    /// (0.16.29) A level gained, and a tier: no louder than a big win, a thud with something under it, bells that climb to the last and longest of
    /// them, and over by the time it says, with nothing cut off. (PYR_SFX_OUT=<folder>: written there, to be listened to.)
    #[test]
    fn a_levels_moment_climbs_and_dies_away() {
        let loud = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        // (how much of a stretch is under `hz`: a low-pass of one pole, twice)
        let low = |s: &[f32], hz: f32| {
            let k = 1.0 - (-std::f32::consts::TAU * hz / 48_000.0).exp();
            let (mut a, mut b) = (0.0f32, 0.0f32);
            let v: Vec<f32> = s.iter().map(|x| { a += (x - a) * k; b += (a - b) * k; b }).collect();
            loud(&v) / loud(s).max(1e-6)
        };
        let win = render_mono(Cue::WinBig);
        let most = |s: &[f32]| s.chunks(4_800).map(loud).fold(0.0f32, f32::max);
        for (c, thud) in [(Cue::LevelUp, 300.0), (Cue::TierUp, 0.0)] {
            let s = render_mono(c);
            let at = |ms: f32| ((ms * 48.0) as usize).min(s.len());
            assert!(most(&s) < 1.6 * most(&win), "{c:?}: {} beside a big win's {}", most(&s), most(&win));
            assert!(loud(&s[s.len() - 2_400..]) < 0.02 * most(&s) + 1e-4, "{c:?}: cut off at its end");
            if thud > 0.0 {
                assert!(low(&s[at(thud)..at(thud + 90.0)], 160.0) > 0.45, "{c:?}: no weight in its thud");
                assert!(low(&s[at(1_000.0)..at(1_400.0)], 160.0) < 0.2, "{c:?}: its bells are dull");
            }
        }
        // (Something smaller earned is a good deal quieter: it may come in the middle of a hand.)
        let small = render_mono(Cue::Earned);
        assert!(most(&small) < 0.75 * most(&win) && loud(&small[small.len() - 2_400..]) < 0.02 * most(&small), "{} beside {}", most(&small), most(&win));
        if let Ok(dir) = std::env::var("PYR_SFX_OUT") {
            for (c, name) in [(Cue::Earned, "earned"), (Cue::LevelUp, "level"), (Cue::TierUp, "tier"), (Cue::WinBig, "win-big"), (Cue::Win, "win"), (Cue::Jackpot, "jackpot"), (Cue::StoreChest, "store-chest"), (Cue::StoreLid, "store-lid"), (Cue::StorePack, "store-pack"), (Cue::StoreTorn, "store-torn"), (Cue::StoreLux, "store-lux"), (Cue::StoreShown(0), "store-0"), (Cue::StoreShown(1), "store-1"), (Cue::StoreShown(2), "store-2"), (Cue::StoreShown(3), "store-3")] {
                let s = render_mono(c);
                let mut w = Vec::with_capacity(44 + s.len() * 2);
                w.extend(b"RIFF");
                w.extend((36 + s.len() as u32 * 2).to_le_bytes());
                w.extend(b"WAVEfmt ");
                w.extend(16u32.to_le_bytes());
                w.extend([1u8, 0, 1, 0]);
                w.extend(48_000u32.to_le_bytes());
                w.extend(96_000u32.to_le_bytes());
                w.extend([2u8, 0, 16, 0]);
                w.extend(b"data");
                w.extend((s.len() as u32 * 2).to_le_bytes());
                s.iter().for_each(|x| w.extend(((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()));
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.wav")), w).unwrap();
            }
        }
    }

    /// (0.16.31) What's opened in the store bursts when it should be heard to (its film's lid flies open two seconds in, a pack's torn at 1.8), nothing of it's cut
    /// off, it's no louder than a big win; and the rarer what's turned over is, the more there is of it.
    #[test]
    fn a_chest_bursts_when_its_lid_does() {
        let loud = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt();
        let most = |s: &[f32]| s.chunks(4_800).map(loud).fold(0.0f32, f32::max);
        let win = most(&render_mono(Cue::WinBig));
        for (before, c, burst) in [(Cue::StoreChest, Cue::StoreLid, 2.0f32), (Cue::StorePack, Cue::StoreTorn, 1.8)] {
            let (rising, s) = (render_mono(before), render_mono(c));
            // (The loudest tenth of a second of it, and where that begins: at once. What comes before it's over by then, the loudest as it gets there, and never as
            // loud.)
            let at = |s: &[f32]| s.chunks(2_400).map(loud).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0 as f32 * 0.05;
            assert!(at(&s) <= 0.11, "{c:?}: loudest at {}", at(&s));
            assert!(at(&rising) > burst - 0.5 && loud(&rising[(burst * 48_000.0) as usize..]) < 0.2 * most(&rising) && most(&rising) < most(&s), "{before:?}: loudest at {}", at(&rising));
            assert!(most(&s) < 1.8 * win, "{c:?}: {} beside a big win's {win}", most(&s));
        }
        for c in [Cue::StoreChest, Cue::StoreLid, Cue::StorePack, Cue::StoreTorn, Cue::StoreLux, Cue::StoreShown(0), Cue::StoreShown(1), Cue::StoreShown(2), Cue::StoreShown(3)] {
            let s = render_mono(c);
            assert!(loud(&s[s.len() - 1_200..]) < 0.05 * most(&s) + 1e-4, "{c:?}: cut off at its end");
        }
        let all: Vec<f32> = (0..4).map(|r| { let s = render_mono(Cue::StoreShown(r)); loud(&s) * (s.len() as f32).sqrt() }).collect();
        assert!(all.windows(2).all(|w| w[1] > 1.15 * w[0]), "{all:?}");
    }

    /// A sound made ready is the very one it'd be made as when it's played, and only so many are kept.
    #[test]
    fn a_sound_made_ready_is_the_same_sound() {
        let c = Cue::StoreShown(3);
        let plain = render(c, 0.0);
        soon(vec![c]);
        let t = std::time::Instant::now();
        while !READY.lock().unwrap().iter().any(|r| r.0 == c) {
            assert!(t.elapsed().as_secs() < 20, "it was never made");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(render(c, 0.0), plain);
        soon((0..=255).filter(|n| n % 8 == 0).map(Cue::Peg).collect());
        let t = std::time::Instant::now();
        while READY.lock().unwrap().iter().any(|r| r.0 == c) && t.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(READY.lock().unwrap().len() <= KEPT_READY);
    }

    #[test]
    fn the_tables_sounds_are_new_each_time_and_its_bells_the_same() {
        for c in [Cue::Chips, Cue::Check, Cue::Fold, Cue::Deal, Cue::Card, Cue::Flip, Cue::Pot, Cue::AllIn, Cue::Win, Cue::Tick, Cue::TickUp] {
            let (a, b) = (render_mono(c), render_mono(c));
            assert!(a != b, "{c:?}");
            assert!(a.iter().all(|x| x.is_finite() && x.abs() <= 0.9 + 1e-6), "{c:?}");
        }
        for c in [Cue::Turn, Cue::Hurry, Cue::TimeBank] {
            assert_eq!(render_mono(c), render_mono(c), "{c:?}");
        }
    }

    /// The time bank's bells as 0.13.28 plays them: struck 95 ms apart, spread across where they're
    /// placed (the first 0.15 to the left: R/L -1.31 dB from the middle), and as loud at their
    /// loudest wherever they're placed.
    #[test]
    fn the_time_banks_bells_are_spread_and_as_loud_from_any_seat() {
        let rl = |s: &[f32], a: f32, b: f32| {
            let (l, r) = s[ms(a) * 2..ms(b) * 2].chunks(2).fold((0.0f64, 0.0f64), |(l, r), x| (l + (x[0] as f64).powi(2), r + (x[1] as f64).powi(2)));
            10.0 * (r / l).log10()
        };
        let peak = |s: &[f32]| s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let mid = render(Cue::TimeBank, 0.0);
        assert!((rl(&mid, 5.0, 90.0) + 1.31).abs() < 0.05, "{}", rl(&mid, 5.0, 90.0));
        for pan in [-0.533, 0.533, -0.8, 1.0] {
            let s = render(Cue::TimeBank, pan);
            assert!((peak(&s) / peak(&mid) - 1.0).abs() < 0.005, "{pan}");
        }
        let m = crate::table_sfx::time_bank();
        let e = |a: f32, b: f32| m[ms(a)..ms(b)].iter().map(|x| x * x).sum::<f32>() / (ms(b) - ms(a)) as f32;
        // (The second bell's strike, over the first's ring: 95 ms on.)
        assert!(e(96.0, 100.0) > e(90.0, 94.5) * 1.5);
        assert!(e(191.0, 195.0) > e(185.0, 189.5) * 1.5);
    }

    /// My win as 0.13.28's: its bells 72 ms apart, left to right (each one's R/L as 0.13.28's over its
    /// first 10 ms, within 0.15 dB), and its chips from 380 ms.
    #[test]
    fn my_wins_bells_run_left_to_right_72_ms_apart() {
        let s = render(Cue::Win, 0.0);
        // (Each bell's note over 2-40 ms after its strike, Hann-weighted: the others' notes out.)
        let side = |k: usize, f: f64, ch: usize| {
            let (a, b) = (ms(72.0 * k as f32 + 2.0), ms(72.0 * k as f32 + 40.0));
            let (mut c, mut q) = (0.0f64, 0.0f64);
            for i in a..b {
                let h = 0.5 - 0.5 * (std::f64::consts::TAU * (i - a) as f64 / (b - a) as f64).cos();
                let w = std::f64::consts::TAU * f * i as f64 / RATE as f64;
                c += s[2 * i + ch] as f64 * h * w.cos();
                q += s[2 * i + ch] as f64 * h * w.sin();
            }
            (c * c + q * q).sqrt()
        };
        let want = [-3.14, -1.75, -0.52, 0.65, 1.87, 3.09];
        for (k, f) in [523.25, 659.25, 783.99, 987.77, 1174.66, 1567.98].into_iter().enumerate() {
            let rl = 20.0 * (side(k, f, 1) / side(k, f, 0)).log10();
            assert!((rl - want[k]).abs() < 0.15, "{f}: {rl}");
        }
        let m = crate::table_sfx::win(&mut fresh());
        let e = |a: f32, b: f32| m[ms(a)..ms(b)].iter().map(|x| x * x).sum::<f32>() / (ms(b) - ms(a)) as f32;
        // (The second bell's strike, over the first's ring; and the first chip's, by its brightness
        // over the bells': the change sample to sample.)
        assert!(e(72.5, 76.0) > e(66.0, 71.5) * 1.3);
        let d = |a: f32, b: f32| m[ms(a)..ms(b)].windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / (ms(b) - ms(a)) as f32;
        assert!(d(380.0, 382.0) > d(374.0, 379.5) * 3.0, "{} {}", d(380.0, 382.0), d(374.0, 379.5));
    }

    /// My turn's bells spread as 0.13.28's (A5 0.09 to the left: R/L -0.78 dB, E6 0.09 to the right),
    /// and my hurry two bells, 120 ms apart.
    #[test]
    fn my_turns_bells_are_spread_and_my_hurry_rings_twice() {
        let s = render(Cue::Turn, 0.0);
        let (l, r) = s[ms(5.0) * 2..ms(100.0) * 2].chunks(2).fold((0.0f64, 0.0f64), |(l, r), x| (l + (x[0] as f64).powi(2), r + (x[1] as f64).powi(2)));
        assert!((10.0 * (r / l).log10() + 0.78).abs() < 0.05);
        let h = render_mono(Cue::Hurry);
        let e = |a: f32, b: f32| h[ms(a)..ms(b)].iter().map(|x| x * x).sum::<f32>() / (ms(b) - ms(a)) as f32;
        assert!(e(122.0, 130.0) > e(105.0, 118.0) * 10.0);
    }

    /// A time-out's bells struck when 0.13.28's are, 270 and 430.5 ms after the first knock.
    #[test]
    fn a_time_outs_bells_come_when_0_13_28s_do() {
        let m = render_mono(Cue::TimeOut);
        let e = |a: f32, b: f32| m[ms(a)..ms(b)].iter().map(|x| x * x).sum::<f32>() / (ms(b) - ms(a)) as f32;
        assert!(e(255.0, 269.5) * 50.0 < e(272.0, 285.0));
        assert!(e(431.0, 440.0) > e(420.0, 430.0) * 1.3);
    }

    #[test]
    fn panned_left_is_louder_on_the_left() {
        let s = render(Cue::Chips, -0.8);
        let (l, r): (f32, f32) = s.chunks(2).fold((0.0, 0.0), |(a, b), x| (a + x[0].abs(), b + x[1].abs()));
        assert!(l > r * 2.0);
    }

    /// The casino's games play 0.13.28's files, as it plays them: turned down to 0.9 when louder,
    /// the middle full on both sides, and the other side turned down 0.7 of the pan (craps' dice
    /// from the shooter's side, 0.3: 0.79).
    #[test]
    fn the_casinos_sounds_are_0_13_28s_files() {
        for c in [Cue::ReelSpin, Cue::ReelStop, Cue::WinSmall, Cue::WinBig, Cue::Jackpot, Cue::BallRoll, Cue::BallDrop, Cue::DiceRoll, Cue::KenoBall, Cue::Coin, Cue::Wheel, Cue::Fuse, Cue::Boom] {
            let i = crate::bands::id(casino_file(c).unwrap()).unwrap_or_else(|| panic!("{c:?}"));
            let mut file = crate::bands::render(i, 0.0);
            if c == Cue::Fuse {
                // (Cut at 900 ms, as 0.13.28 cuts it: its file is longer.)
                assert!(file.len() > ms(900.0) * 2);
                file.truncate(ms(900.0) * 2);
            }
            assert_eq!(render(c, 0.0), file, "{c:?}");
        }
        assert_eq!(render_mono(Cue::Fuse).len(), ms(900.0));
        let peak = |s: &[f32]| s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!((peak(&render(Cue::DiceRoll, 0.0)) - 0.9).abs() < 1e-6);
        let side = |s: &[f32]| s.chunks(2).fold((0.0f64, 0.0f64), |(a, b), x| (a + (x[0] as f64).powi(2), b + (x[1] as f64).powi(2)));
        let (l0, r0) = side(&render(Cue::DiceRoll, 0.0));
        let (l, r) = side(&render(Cue::DiceRoll, 0.3));
        assert!(((l / l0).sqrt() - 0.79).abs() < 1e-4 && (r / r0 - 1.0).abs() < 1e-9);
        assert!(casino_file(Cue::Chips).is_none() && casino_file(Cue::Peg(0)).is_none());
    }

    /// Plinko's pegs ring half a semitone higher a row down; its buckets a step and a half higher
    /// and a little louder each bucket out from the middle.
    #[test]
    fn plinkos_pegs_climb_by_row_and_its_buckets_by_place() {
        let pitch = |s: &[f32], lo: f32, hi: f32| {
            // (The strongest frequency between lo and hi, by a plain search, 1 Hz steps.)
            let n = s.len().min(4800);
            let mut best = (0.0f32, lo);
            let mut f = lo;
            while f < hi {
                let (mut re, mut im) = (0.0f32, 0.0f32);
                for (i, x) in s[..n].iter().enumerate() {
                    let a = TAU * f * i as f32 / RATE;
                    re += x * a.cos();
                    im += x * a.sin();
                }
                if re * re + im * im > best.0 {
                    best = (re * re + im * im, f);
                }
                f += 1.0;
            }
            best.1
        };
        let p0 = pitch(&render_mono(Cue::Peg(0)), 1400.0, 1700.0);
        let p8 = pitch(&render_mono(Cue::Peg(8)), 1800.0, 2100.0);
        assert!((p0 - 1568.0).abs() < 3.0 && (p8 - 1975.5).abs() < 3.0, "{p0} {p8}");
        let b0 = pitch(&render_mono(Cue::Bucket(0))[480..], 450.0, 750.0);
        let b2 = pitch(&render_mono(Cue::Bucket(2))[480..], 450.0, 750.0);
        assert!((b0 - 523.0).abs() < 3.0 && (b2 - 622.0).abs() < 3.0, "{b0} {b2}");
        assert_eq!(render_mono(Cue::Peg(3)), render_mono(Cue::Peg(3)));
    }

    /// The cards in 0.13.28's room (a card in the middle the same on both sides for its first
    /// 16 ms, then the room's first reflections, the left's 764 samples on and the right's 16
    /// later); the chips and the rail not in it; every table sound's louder side held at 0.691.
    #[test]
    fn the_cards_are_in_the_room_and_the_table_held_as_0_13_28_holds_it() {
        let side = |s: &[f32]| s.chunks(2).map(|x| x[0] - x[1]).collect::<Vec<f32>>();
        for c in [Cue::Deal, Cue::Card, Cue::Flip, Cue::Fold] {
            let d = side(&render(c, 0.0));
            assert!(d[..764].iter().all(|x| x.abs() < 1e-6), "{c:?}: the same on both sides first");
            assert!(d[764..2000].iter().any(|x| x.abs() > 1e-5), "{c:?}: then the room");
        }
        // (The chips each a little to one side or the other, the check in the middle: neither with
        // a room's difference between the sides, 20-27 dB under the cards.)
        let wide = |s: &[f32]| {
            let (side, mid) = s.chunks(2).fold((0.0f64, 0.0f64), |(a, b), x| (a + ((x[0] - x[1]) as f64).powi(2), b + ((x[0] + x[1]) as f64).powi(2)));
            10.0 * (side / mid).log10()
        };
        for c in [Cue::Chips, Cue::Check] {
            assert!(wide(&render(c, 0.0)) < -30.0, "{c:?}: no room");
        }
        assert!(wide(&render(Cue::Fold, 0.0)) > -30.0);
        for _ in 0..20 {
            for (c, pan) in [(Cue::Check, 0.0), (Cue::Check, -0.43), (Cue::Flip, 0.0), (Cue::Chips, 0.44)] {
                let peak = render(c, pan).iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(peak <= TABLE_PEAK + 1e-6, "{c:?} {peak}");
            }
        }
        // (A turned card's click is nearly always over it: held there, as 0.13.28's are, 27 of 27
        // at baccarat, 9 of 10 on the board.)
        let held = (0..40).filter(|_| (render(Cue::Flip, 0.0).iter().fold(0.0f32, |m, x| m.max(x.abs())) - TABLE_PEAK).abs() < 1e-4).count();
        assert!(held >= 26, "{held}");
    }

    /// The all-in as 0.13.28 places it: from a side seat (0.533) the shove there (R/L 5.2 dB, give
    /// or take the room's), the swell in the middle but for its lean left (0.13.28's: 5.0-5.2 and
    /// -0.55 to -0.68 dB); in the room (the two sides differ only from 16 ms on, in the middle).
    #[test]
    fn the_all_in_is_shoved_from_the_seat_over_a_swell_in_the_middle() {
        let rl = |s: &[f32], a: f32, b: f32| {
            let (l, r) = s[ms(a) * 2..ms(b) * 2].chunks(2).fold((0.0f64, 0.0f64), |(l, r), x| (l + (x[0] as f64).powi(2), r + (x[1] as f64).powi(2)));
            10.0 * (r / l).log10()
        };
        // (The swell's A1 on each side, by projecting each on the tone.)
        let tone = |s: &[f32], ch: usize| {
            let (mut c, mut q) = (0.0f64, 0.0f64);
            for i in ms(800.0)..ms(1300.0) {
                let w = std::f64::consts::TAU * 55.0 * i as f64 / RATE as f64;
                c += s[2 * i + ch] as f64 * w.cos();
                q += s[2 * i + ch] as f64 * w.sin();
            }
            (c * c + q * q).sqrt()
        };
        for _ in 0..5 {
            let s = render(Cue::AllIn, 0.533);
            let (shove, swell) = (rl(&s, 20.0, 300.0), 20.0 * (tone(&s, 1) / tone(&s, 0)).log10());
            assert!((shove - 5.15).abs() < 0.4 && (swell + 0.6).abs() < 0.3, "{shove} {swell}");
            let side: Vec<f32> = render(Cue::AllIn, 0.0).chunks(2).map(|x| x[0] - x[1]).collect();
            assert!(side[..ms(15.0)].iter().all(|x| x.abs() < 1e-6) && side[ms(16.0)..ms(300.0)].iter().any(|x| x.abs() > 1e-4));
        }
    }

    /// The all-in's chips land when 0.13.28's do: the third at 400 ms, the fourth 6-21 ms on, the
    /// fifth at 431-446 whatever the fourth did, the next but one, or the next, at 457-470, and the
    /// last of the twenty-six about 700 ms on.
    #[test]
    fn the_all_ins_chips_land_when_0_13_28s_do() {
        let mut rng = fresh();
        let mut last = Vec::new();
        let mut doubles = 0;
        for _ in 0..400 {
            let (_, chips, _) = crate::table_sfx::all_in_parts(&mut rng);
            let at: Vec<f32> = chips.iter().map(|(i, _)| *i as f32 / RATE as f32 * 1000.0).collect();
            assert_eq!(at.len(), 26);
            assert!((399.0..=401.1).contains(&at[2]) && (at[2] + 5.9..at[2] + 21.1).contains(&at[3]) && (430.9..446.1).contains(&at[4]), "{at:?}");
            let six = if at[5] < 457.0 { doubles += 1; at[6] } else { at[5] };
            assert!((456.9..470.1).contains(&six), "{at:?}");
            last.push(at[25]);
        }
        last.sort_by(f32::total_cmp);
        assert!((680.0..710.0).contains(&last[200]) && last[40] > 660.0 && last[360] < 730.0, "{} {} {}", last[40], last[200], last[360]);
        assert!((140..220).contains(&doubles), "{doubles}");
    }

    /// The pot as 0.13.28 pushes and stacks it, the same every time: the push faded out by 493 ms
    /// over a quiet tail, the stacks 520, 660 and 790 ms on; the push halfway toward the winner
    /// (R/L 2.3 dB from a side seat's 0.533) and the stacks where the chips go (5.1 dB), none of it
    /// in the room.
    #[test]
    fn the_pot_is_pushed_halfway_and_stacked_further_out() {
        let rms = |x: &[f32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        for _ in 0..10 {
            let (push, parts) = crate::table_sfx::pot_parts(&mut fresh());
            let (body, tail) = (rms(&push[ms(100.0)..ms(400.0)]), rms(&push[ms(495.0)..ms(520.0)]));
            assert!(tail < body * 0.1 && tail > body * 0.003, "{body} {tail}");
            let stacks: Vec<f32> = (0..parts[0].len()).map(|i| parts.iter().map(|p| p[i]).sum()).collect();
            let first = stacks.iter().position(|x| x.abs() > 1e-4).unwrap();
            assert!((ms(520.0)..ms(520.0) + 4).contains(&first), "{first}");
            for at in [660.0, 790.0] {
                // (Each stack's tick: a sample far over the ring before it.)
                let before = stacks[ms(at) - 48..ms(at)].iter().fold(0.0f32, |m, x| m.max(x.abs()));
                let tick = stacks[ms(at)..ms(at) + 48].iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(tick > before * 3.0, "{at}: {before} {tick}");
            }
        }
        let rl = |s: &[f32], a: f32, b: f32| {
            let (l, r) = s[ms(a) * 2..(ms(b) * 2).min(s.len())].chunks(2).fold((0.0f64, 0.0f64), |(l, r), x| (l + (x[0] as f64).powi(2), r + (x[1] as f64).powi(2)));
            10.0 * (r / l).log10()
        };
        for _ in 0..5 {
            let s = render(Cue::Pot, 0.533);
            let (push, stacks) = (rl(&s, 100.0, 400.0), rl(&s, 610.0, 1400.0));
            assert!((push - 2.28).abs() < 0.05 && (stacks - 5.1).abs() < 0.6, "{push} {stacks}");
            // (No room: its stacks only each a little to one side or the other.)
            let (side, mid) = render(Cue::Pot, 0.0).chunks(2).fold((0.0f64, 0.0f64), |(a, b), x| (a + ((x[0] - x[1]) as f64).powi(2), b + ((x[0] + x[1]) as f64).powi(2)));
            assert!(10.0 * (side / mid).log10() < -30.0);
        }
    }
}
