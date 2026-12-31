//! Pyr Casino's slots made anew (0.18; Blue, Dec 26: "remake all Pyr Casino's slots so they are massively improved"). Each is a game of its own.
//!
//! They're Reel Row's machines from number [`FIRST`] on. A round is played in parts: the spin, and what comes of it once something's been said (how the goat sits, say).
//! Each part has a seed of its own, made from the round's ([`part_seed`]): the house gives it as the part's played, so the player's Pyr plays it too and shows it beat by
//! beat; the parts to come can't be told from it, and the round's own seed, which all of them follow from, is shown when it's over, as every round's is.

pub mod asgard;
pub mod bluff;
pub mod candy;
pub mod double;
pub mod ember;
pub mod feats;
pub mod fish;
pub mod frost;
pub mod garden;
pub mod grind;
pub mod high;
#[cfg(test)]
mod lab;
pub mod light;
pub mod lives;
pub mod mole;
pub mod moon;
pub mod ronin;
pub mod sticky;
pub mod zeus;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fair::Stream;
use crate::tourney::group;

/// Where what happens in a round is told, beat by beat. (What there is to tell is only put together if somebody's listening.)
pub trait Tape<B> {
    fn add(&mut self, b: impl FnOnce() -> B);
}

/// Nobody's listening.
pub struct Silent;

impl<B> Tape<B> for Silent {
    #[inline(always)]
    fn add(&mut self, _: impl FnOnce() -> B) {}
}

impl<B> Tape<B> for Vec<B> {
    fn add(&mut self, b: impl FnOnce() -> B) {
        self.push(b());
    }
}

/// The first of them: Reel Row's twelve older machines are 0 to 11.
pub const FIRST: u8 = 12;

/// What a spin may cost on these machines. (Dec 30; Blue: "make the stakes go higher in Pyr Casino slots all the way up to 10 million spins".) What a round comes to is counted in hundredths of its
/// bet, so each pays the same share of it at every one of these.
pub const BETS: [u64; 21] = [
    20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 20_000_000, 50_000_000, 100_000_000,
];
/// So many of [`BETS`] there were before 0.18.1 (the older slots' own: [`super::reels::BETS`]). A house of then takes no others.
pub const FIRST_BETS: usize = super::reels::BETS.len();
/// The most a spin counts for in what everybody shares ([`Bet::shares`]): the top bet there was at first.
pub const SHARES: u64 = BETS[FIRST_BETS - 1];
/// Anybody may spin for that much. What's above it takes a stack to go with it ([`top_bet`]).
pub const FOR_ALL: u64 = 10_000_000;
/// A bet above [`FOR_ALL`] opens to whoever has so many spins' worth of it, and stays open while they have so many. (With one number for both it'd be gone again after the first spin that's lost.)
const OPENS: u64 = 10;
const STAYS: u64 = 5;

/// The most somebody with so many chips may spin for. `held`: what it was for them after their last spin.
pub fn top_bet(chips: u64, held: u64) -> u64 {
    BETS.into_iter().filter(|b| *b > FOR_ALL && (chips >= b * OPENS || *b <= held && chips >= b * STAYS)).max().unwrap_or(FOR_ALL)
}

/// How many chips a bet above [`FOR_ALL`] opens at (0: it's anybody's).
pub fn opens_at(bet: u64) -> u64 {
    if bet > FOR_ALL { bet * OPENS } else { 0 }
}
/// The one with jackpots that grow: Fortune of Asgard.
pub const ASGARD: u8 = FIRST + 13;
/// The one the Phoenix Jackpot's won on: Pyr Sevens.
pub const BLUFF: u8 = FIRST + 16;
/// How many spins have been made since each of its three jackpots was last taken, at a bet: what they've grown by follows from that ([`asgard::grown`]).
pub type Since = [u64; 3];

pub struct Machine {
    /// Its short name (its files', the settings').
    pub id: &'static str,
    pub name: &'static str,
    /// What it's about, in a sentence.
    pub pitch: &'static str,
    /// The most a round pays, in times the bet.
    pub most: u64,
    /// How wild it is, of five.
    pub wild: u8,
    /// How it's played: a spin first, always.
    pub plays: &'static [Play],
    /// What a round with its bonus in it is called ("... on Zeus on Tilt").
    pub bonus: &'static str,
    /// What it keeps is how its reels are (dug: [`mole::unpack`]; frozen: [`frost::unpack`]; lit: [`light::unpack`]; in the jars: [`double::unpack`]; on the desk: [`grind::unpack`]), and not a number that's counted.
    pub ground: bool,
    /// And it's the same for every way to spin (Asgard's stones, whichever god is called); each way has its own otherwise ([`Bet::keeps_at`]).
    pub one: bool,
    /// What else a round is called there, by how it went ([`Stand::tale`], from 1).
    pub tales: &'static [&'static str],
    /// The older machine that was made anew as this one (by its pictures' name), if any was: where this is, that isn't listed.
    pub was: Option<&'static str>,
}

/// A way to play a round.
pub struct Play {
    pub name: &'static str,
    /// What one gets for it.
    pub says: &'static str,
    /// What's written on its picture (nothing, mostly).
    pub mark: &'static str,
    /// What it costs, in hundredths of the bet.
    pub price: u64,
    /// Whether the reels are spun (what's bought goes straight to the bonus).
    pub spins: bool,
}

pub const MACHINES: [Machine; 17] = [
    Machine {
        id: "zeus",
        name: "Zeus on Tilt",
        pitch: "Every win tilts Zeus a little more, and a tilted Zeus throws multipliers.",
        most: zeus::RULES.most / 100,
        wild: 4,
        plays: &zeus::PLAYS,
        bonus: "the goat in his seat",
        ground: false,
        one: false,
        tales: &[],
        was: None,
    },
    Machine {
        id: "candy",
        name: "Candy Quake",
        pitch: "Every burst heats the ground under it, and hot ground multiplies whatever bursts there next.",
        most: candy::RULES.most / 100,
        wild: 5,
        plays: &candy::PLAYS,
        bonus: "a trip down the mine",
        ground: false,
        one: false,
        tales: &[],
        was: Some("sugar"),
    },
    Machine {
        id: "mole",
        name: "Mole Money",
        pitch: "Dig down to chests you can see from the start. What you've dug stays dug, even till tomorrow.",
        most: mole::RULES.most / 100,
        wild: 3,
        plays: &mole::PLAYS,
        bonus: "the lift to the deep",
        ground: true,
        one: false,
        tales: &[],
        was: Some("goldrush"),
    },
    Machine {
        id: "fish",
        name: "Fish & Chips",
        pitch: "Fish carry prices and Gary the Shark eats them all. The bigger he gets the more he pays.",
        most: fish::RULES.most / 100,
        wild: 4,
        plays: &fish::PLAYS,
        bonus: "the low tide",
        ground: false,
        one: false,
        tales: &[],
        was: Some("deepsea"),
    },
    Machine {
        id: "ronin",
        name: "Neon Ronin",
        pitch: "Two blades meet on one reel. The winner's number multiplies every line that goes through it.",
        most: ronin::RULES.most / 100,
        wild: 5,
        plays: &ronin::PLAYS,
        bonus: "the dojo",
        ground: false,
        one: false,
        tales: &[],
        was: Some("neon"),
    },
    Machine {
        id: "lives",
        name: "Nine Lives",
        pitch: "Every dry spin costs the cat a life. When they're gone she takes it out on the reels.",
        most: lives::RULES.most / 100,
        wild: 4,
        plays: &lives::PLAYS,
        bonus: "the tomb",
        ground: false,
        one: false,
        tales: &[],
        was: Some("tomb"),
    },
    Machine {
        id: "frost",
        name: "Frostbeard",
        pitch: "What freezes stays. Freeze all five reels and walk over the ice into the great winter.",
        most: frost::RULES.most / 100,
        wild: 4,
        plays: &frost::PLAYS,
        bonus: "the great winter",
        ground: true,
        one: false,
        tales: &[],
        was: Some("frost"),
    },
    Machine {
        id: "light",
        name: "Last Light",
        pitch: "Every dry spin lights a candle, and every win over lit ones pays that many times more.",
        most: light::RULES.most / 100,
        wild: 5,
        plays: &light::PLAYS,
        bonus: "the long night",
        ground: true,
        one: false,
        tales: &[],
        was: None,
    },
    Machine {
        id: "double",
        name: "Double Trouble",
        pitch: "What bursts fills her jars, and a full jar is a potion that doubles everything.",
        most: double::RULES.most / 100,
        wild: 4,
        plays: &double::PLAYS,
        bonus: "midnight",
        ground: true,
        one: false,
        tales: &[],
        was: Some("cauldron"),
    },
    Machine {
        id: "moon",
        name: "To the Moon",
        pitch: "A golden rocket in a win lifts off with as much again. Land it or fly on for twice that.",
        most: moon::RULES.most / 100,
        wild: 5,
        plays: &moon::PLAYS,
        bonus: "zero gravity",
        ground: false,
        one: false,
        tales: &moon::TALES,
        was: Some("cosmic"),
    },
    Machine {
        id: "high",
        name: "High Note",
        pitch: "Every win takes her a note higher, and the note she's at multiplies the next one.",
        most: high::RULES.most / 100,
        wild: 4,
        plays: &high::PLAYS,
        bonus: "the Gala",
        ground: false,
        one: false,
        tales: &[],
        was: Some("cabaret"),
    },
    Machine {
        id: "grind",
        name: "The Daily Grind",
        pitch: "Cups of a kind that touch become a bigger one. The desk stays till it's full.",
        most: grind::RULES.most / 100,
        wild: 2,
        plays: &grind::PLAYS,
        bonus: "overtime",
        ground: true,
        one: false,
        tales: &[],
        was: Some("grind"),
    },
    Machine {
        id: "sticky",
        name: "Sticky Fingers",
        pitch: "What he grabs sticks. Every other door opens again for as long as he finds more.",
        most: sticky::RULES.most / 100,
        wild: 4,
        plays: &sticky::PLAYS,
        bonus: "the heist",
        ground: false,
        one: false,
        tales: &[],
        was: Some("hoard"),
    },
    Machine {
        id: "asgard",
        name: "Fortune of Asgard",
        pitch: "Thor strikes. Loki tricks. Freya rides. And a golden bridge leads to three growing jackpots.",
        most: asgard::RULES.most / 100,
        wild: 5,
        plays: &asgard::PLAYS,
        bonus: "the feast",
        ground: false,
        one: true,
        tales: &asgard::TALES,
        was: None,
    },
    Machine {
        id: "garden",
        name: "Rock Garden",
        pitch: "Old stones wake and walk home. Daisies stay where they've been, and twelve bring spring.",
        most: garden::RULES.most / 100,
        wild: 2,
        plays: &garden::PLAYS,
        bonus: "spring",
        ground: false,
        one: false,
        tales: &[],
        was: Some("scoville"),
    },
    Machine {
        id: "ember",
        name: "Ember Dragon",
        pitch: "He's learning to count. Find him the next number and he spits that many wild embers.",
        most: ember::RULES.most / 100,
        wild: 4,
        plays: &ember::PLAYS,
        bonus: "feeding time",
        ground: false,
        one: false,
        tales: &[],
        was: Some("dragon"),
    },
    Machine {
        id: "bluff",
        name: "Pyr Sevens",
        pitch: "Every seven brings a guest to his party. When all seven have come they fold to him one by one.",
        most: bluff::RULES.most / 100,
        wild: 4,
        plays: &bluff::PLAYS,
        bonus: "the party",
        ground: true,
        one: false,
        tales: &["the Phoenix Jackpot"],
        was: Some("sevens"),
    },
];

pub fn machine(n: u8) -> Option<&'static Machine> {
    MACHINES.get(n.checked_sub(FIRST)? as usize)
}

/// Which numbers each is played by: its first are 1, and it's one more whenever anything changes about how a round comes out (`tests::changed_numbers_say_so` sees to that).
const NUMBERS: [u16; MACHINES.len()] = [1; MACHINES.len()];

/// The numbers machine `n` is played by. My Pyr plays every round again from its seeds, to show it and to check it: with others than the house's it'd show something else than what's paid. So
/// it doesn't play a machine the house has other numbers for ([`CasinoView::numbers`][crate::net::CasinoView::numbers]); and a round that waits when they change can't be gone on with: what was paid for it goes back.
pub fn numbers(n: u8) -> u16 {
    n.checked_sub(FIRST).and_then(|i| NUMBERS.get(i as usize)).copied().unwrap_or(0)
}

/// Those that aren't their first, as they're told.
pub fn changed() -> Vec<(u8, u16)> {
    (FIRST..).zip(NUMBERS).filter(|n| n.1 != 1).collect()
}

/// A round of one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bet {
    pub machine: u8,
    pub bet: u64,
    /// Which of its ways to play (0: a spin).
    #[serde(default)]
    pub play: u8,
    /// What the machine has kept for me (at [`Bet::keeps_at`]), as the house last said (Zeus: the thrones he remembers): the round begins with it.
    #[serde(default)]
    pub kept: u64,
}

impl Bet {
    pub fn check(&self) -> Result<(), String> {
        let m = machine(self.machine).ok_or("there's no such machine")?;
        if m.plays.get(self.play as usize).is_none() {
            return Err(format!("{} isn't played like that", m.name));
        }
        if !BETS.contains(&self.bet) {
            return Err(format!("a spin is {} to {} chips", group(BETS[0]), group(BETS[BETS.len() - 1])));
        }
        if self.kept > KEPT_MOST && !m.ground {
            return Err("nobody has as much as that kept".into());
        }
        Ok(())
    }

    /// Whose is what it's kept? Each bet has its own, and each way to spin. (With one for both ways, somebody who goes to and fro between them by how much there is of it takes out more
    /// than they put in: 109.7% on Last Light, measured. A machine of which that isn't so may have [one for all][`Machine::one`].) What's bought touches none of it, and goes by the plain way's.
    pub fn keeps_at(&self) -> KeptAt {
        let one = machine(self.machine).is_some_and(|m| m.one);
        (self.machine, self.bet, if self.bought() == 0 && !one { self.play } else { 0 })
    }

    /// Whether somebody with so many chips may play for that ([`top_bet`]).
    pub fn is_for(&self, chips: u64, held: u64) -> Result<(), String> {
        if self.bet > top_bet(chips, held) { Err(format!("{} a spin opens at {} chips", group(self.bet), group(opens_at(self.bet)))) } else { Ok(()) }
    }

    /// What's paid for it where nothing's spun, in hundredths of the bet (0: it's a spin).
    pub fn bought(&self) -> u64 {
        machine(self.machine).and_then(|m| m.plays.get(self.play as usize)).filter(|p| !p.spins).map_or(0, |p| p.price)
    }

    pub fn total(&self) -> u64 {
        machine(self.machine).and_then(|m| m.plays.get(self.play as usize)).map_or(u64::MAX, |p| super::feature::cost(self.bet, p.price))
    }

    /// What counts of it in what everybody shares: the Bonfire, Friday Night's pool, and what the house's people have to give away. A spin for more than [`SHARES`], or what's bought at that, puts in what
    /// one for so much does: they grow as they always have, whatever somebody plays for. (As the Phoenix Jackpot does: `bluff::feeds`.)
    pub fn shares(&self) -> u64 {
        Bet { bet: self.bet.min(SHARES), ..*self }.total()
    }
}

/// Where something's kept: the machine, the bet, and which way to spin.
pub type KeptAt = (u8, u64, u8);

/// Nothing a machine counts is more than this.
const KEPT_MOST: u64 = 100_000;

/// How a round stands between two of its parts, or at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stand {
    /// What it's paid so far, in hundredths of the bet.
    pub paid: u64,
    /// What's won besides and isn't paid yet: it's theirs if they leave it there, and may be lost if they go on with it (To the Moon's rocket has it aboard).
    pub aboard: u64,
    /// So many ways to go on, and which is to be said (0: it's over).
    pub asks: u8,
    /// What the next part hangs on, besides what's said (Zeus: the thrones that brought the seat).
    pub with: u32,
    /// What the machine keeps after it.
    pub kept: u64,
    /// What a round that's over is called, of its machine's own ([`Machine::tales`], from 1; 0: a spin, or its bonus if anything was said).
    pub tale: u8,
}

/// All that's a machine's own: its number (from [`FIRST`]), its beats, and its part of a round.
macro_rules! machines {
    ($($n:literal $kind:ident $own:ident),* $(,)?) => {
        /// What happens in a part of a round, as its machine tells it.
        #[derive(Clone, Debug, PartialEq)]
        pub enum Beats {
            $($kind(Vec<$own::Beat>),)*
            /// There's no such machine.
            Nothing,
        }

        /// A part of a round, played and not told: its first (`next`: none), or the next, from how it stood and what's been said.
        fn plays(b: &Bet, seed: &[u8; 32], next: Option<(Stand, u8)>) -> Stand {
            let mut s = Stream::new(*seed);
            match b.machine.checked_sub(FIRST) {
                $(Some($n) => $own::part(b, next, &mut s, &mut Silent),)*
                _ => Stand::default(),
            }
        }

        /// The same, and all that happens in it.
        pub fn part(b: &Bet, seed: &[u8; 32], next: Option<(Stand, u8)>) -> (Stand, Beats) {
            let mut s = Stream::new(*seed);
            match b.machine.checked_sub(FIRST) {
                $(Some($n) => {
                    let mut tape = Vec::new();
                    let stand = $own::part(b, next, &mut s, &mut tape);
                    (stand, Beats::$kind(tape))
                })*
                _ => (Stand::default(), Beats::Nothing),
            }
        }
    };
}
machines!(0 Zeus zeus, 1 Candy candy, 2 Mole mole, 3 Fish fish, 4 Ronin ronin, 5 Lives lives, 6 Frost frost, 7 Light light, 8 Double double, 9 Moon moon, 10 High high, 11 Grind grind, 12 Sticky sticky, 13 Asgard asgard, 14 Garden garden, 15 Ember ember, 16 Bluff bluff);

/// Part `n`'s own seed, from the round's.
pub fn part_seed(round: &[u8; 32], n: u32) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"pyr-casino part v1");
    h.update(round);
    h.update(n.to_le_bytes());
    h.finalize().into()
}

/// A round as far as it goes with what's been said (all that's been said has to have been asked).
pub fn round(b: &Bet, seed: &[u8; 32], said: &[u8]) -> Result<Stand, String> {
    b.check()?;
    let mut s = plays(b, &part_seed(seed, 0), None);
    for (i, w) in said.iter().enumerate() {
        if *w >= s.asks {
            return Err("that isn't one of the ways to go on".into());
        }
        s = plays(b, &part_seed(seed, i as u32 + 1), Some((s, *w)));
    }
    Ok(s)
}

/// How a round came out. (How it went is played again from its seeds.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    #[serde(flatten)]
    pub bet: Bet,
    /// What was said each time something was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<u8>,
    /// Chips.
    pub paid: u64,
    /// What the machine keeps for me after it.
    #[serde(default)]
    pub keeps: u64,
    /// What it's called ([`Stand::tale`]).
    #[serde(default, skip_serializing_if = "is_0")]
    pub tale: u8,
    /// What the jackpot it won had grown by, in chips: it's in `paid`. (That's the house's word, as it is for the Phoenix Jackpot: everybody's spins are in it, and not just mine.)
    #[serde(default, skip_serializing_if = "is_no_pot")]
    pub pot: u64,
    /// What there is to be done on that machine and on no other was done in it ([`feats`]).
    #[serde(default, skip_serializing_if = "is_no")]
    pub feat: bool,
}

fn is_no(b: &bool) -> bool {
    !b
}

fn is_0(n: &u8) -> bool {
    *n == 0
}

fn is_no_pot(n: &u64) -> bool {
    *n == 0
}

impl Outcome {
    /// The jackpot it won, if it's one of those that grow (Asgard's: 0 the Mini, 1 the Major, 2 the Grand).
    pub fn jackpot(&self) -> Option<usize> {
        (self.bet.machine == ASGARD && (1..=3).contains(&self.tale)).then(|| self.tale as usize - 1)
    }

    /// Whether the three phoenixes came: what the Phoenix Jackpot's worth at that bet ([`bluff::phoenix_wins`]) comes on top of what they pay.
    pub fn phoenix(&self) -> bool {
        self.bet.machine == BLUFF && self.tale == 1
    }

    /// The same with what the jackpot had grown by.
    pub fn with(self, pot: u64) -> Outcome {
        Outcome { paid: self.paid + pot, pot, ..self }
    }

    /// The jackpot that's won is taken, out of what's there now (`since`) and with what there was to be had when they set out for it (`from`): the round with it, and what's left
    /// for the next. Nothing's taken where none was won.
    pub fn takes(self, from: Option<Since>, since: &mut Since) -> Outcome {
        let Some(j) = self.jackpot() else { return self };
        // (Somebody else may have been there first, and what's come since they set out is the next one's.)
        let mine: Since = std::array::from_fn(|i| if i <= j { from.map_or(since[i], |f| f[i].min(since[i])) } else { 0 });
        since.iter_mut().zip(mine).for_each(|(n, m)| *n -= m);
        let bet = self.bet.bet;
        self.with(chips(bet, asgard::grown(mine)[j]))
    }

    /// A round that's over, from its seed; what it asks, if it isn't.
    pub fn of(b: &Bet, seed: &[u8; 32], said: &[u8]) -> Result<Result<Outcome, Stand>, String> {
        let s = round(b, seed, said)?;
        if s.asks > 0 {
            return Ok(Err(s));
        }
        Ok(Ok(Outcome { bet: *b, said: said.to_vec(), paid: chips(b.bet, s.paid), keeps: s.kept, tale: s.tale, pot: 0, feat: feats::done(b, seed, said) }))
    }

    pub fn headline(&self) -> String {
        let (name, bonus, tales) = machine(self.bet.machine).map_or(("the slots", "the bonus", &[][..]), |m| (m.name, m.bonus, m.tales));
        let own = (self.tale as usize).checked_sub(1).and_then(|n| tales.get(n)).copied();
        format!("{} on {name}", own.unwrap_or(if self.said.is_empty() { "a spin" } else { bonus }))
    }
}

/// So many hundredths of a bet, in chips (to the nearest).
pub fn chips(bet: u64, hundredths: u64) -> u64 {
    ((bet as u128 * hundredths as u128 + 50) / 100) as u64
}

/// A round that's waiting for me to say something: enough of it for my Pyr to show it as far as it's gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Open {
    #[serde(flatten)]
    pub bet: Bet,
    pub nonce: u64,
    #[serde(with = "crate::net::hex32")]
    pub commit: [u8; 32],
    #[serde(with = "crate::net::hex32")]
    pub client_seed: [u8; 32],
    /// The parts' seeds so far, in hex.
    pub seeds: Vec<String>,
    #[serde(default)]
    pub said: Vec<u8>,
    /// On the way to a jackpot that grows (Asgard's bridge): what the jackpots there had grown by as I set out, in spins since each was last taken ([`asgard::grown`]). That's what's mine to take at
    /// the end of it, however long I think about it and whoever plays meanwhile; unless one of them's there before me, and takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Since>,
}

impl Open {
    /// The parts' seeds.
    pub fn seeds(&self) -> Option<Vec<[u8; 32]>> {
        self.seeds.iter().map(|s| from_hex(s)).collect()
    }

    /// What's happened in it so far, part by part, and how it stands.
    pub fn told(&self) -> Option<(Vec<Beats>, Stand)> {
        self.bet.check().ok()?;
        let seeds = self.seeds()?;
        if seeds.len() != self.said.len() + 1 {
            return None;
        }
        let (mut s, first) = part(&self.bet, &seeds[0], None);
        let mut all = vec![first];
        for (w, seed) in self.said.iter().zip(&seeds[1..]) {
            if *w >= s.asks {
                return None;
            }
            let (then, beats) = part(&self.bet, seed, Some((s, *w)));
            all.push(beats);
            s = then;
        }
        Some((all, s))
    }
}

pub fn to_hex(b: &[u8; 32]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn from_hex(s: &str) -> Option<[u8; 32]> {
    let mut o = [0u8; 32];
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    for (i, b) in o.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(n: u64) -> [u8; 32] {
        crate::fair::seed_from(n)
    }

    /// Every number that's written down in a machine's rules: its constants as they stand in its file, without what's only said about them (remarks, names, and what's told on its page).
    fn written(code: &str) -> String {
        let code = &code[..code.find("\nmod tests {").unwrap_or(code.len())];
        let (mut bare, mut rest) = (String::new(), code);
        while let Some(at) = rest.find(['/', '"']) {
            bare.push_str(&rest[..at]);
            rest = &rest[at..];
            if rest.starts_with("//") {
                rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            } else if rest.starts_with('"') {
                bare.push_str("\"\"");
                let mut told = false;
                let end = rest[1..].find(|c| {
                    let over = c == '"' && !told;
                    told = c == '\\' && !told;
                    over
                });
                rest = &rest[end.expect("the words end") + 2..];
            } else {
                bare.push('/');
                rest = &rest[1..];
            }
        }
        bare.push_str(rest);
        let (mut all, mut rest) = (String::new(), bare.as_str());
        while let Some(at) = rest.find("const ") {
            rest = &rest[at + 6..];
            let name = rest.find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')).unwrap_or(0);
            if name == 0 || !rest[name..].starts_with(':') {
                continue;
            }
            let mut deep = 0;
            let end = rest.find(|c| {
                deep += match c {
                    '(' | '[' | '{' => 1,
                    ')' | ']' | '}' => -1,
                    _ => 0,
                };
                c == ';' && deep == 0
            });
            let end = end.expect("it ends") + 1;
            all.extend(rest[..end].chars().filter(|c| !c.is_whitespace()));
            rest = &rest[end..];
        }
        all
    }

    #[test]
    fn a_number_thats_written_is_seen() {
        let is = |code: &str| written(&format!("{code}\nmod tests {{ const B: u8 = 9; }}"));
        assert_eq!(is("/// A: 7\npub const A: [[u32; 2]; 2] = [\n    [1, 2], // one\n    [3, 4 / 2],\n];\nconst fn a(b: u8) {}\n"), "A:[[u32;2];2]=[[1,2],[3,4/2],];");
        assert_eq!(is("const SAYS: Play = Play { says: \"a \\\"b\\\"; // c\", price: 100 };"), "SAYS:Play=Play{says:\"\",price:100};");
    }

    /// (Dec 29) What a machine's rounds came out as when it got the numbers it has, and all that's written down in its rules. If this one fails, something's changed about how they come out: one more in
    /// [`NUMBERS`] for that machine, and what it says here. (A Pyr with the old numbers would show, and check, something else than what the house pays. Most of what's rare never comes up in so few rounds:
    /// that's why what's written counts as well.)
    #[test]
    fn changed_numbers_say_so() {
        let rules = [
            include_str!("zeus.rs"),
            include_str!("candy.rs"),
            include_str!("mole.rs"),
            include_str!("fish.rs"),
            include_str!("ronin.rs"),
            include_str!("lives.rs"),
            include_str!("frost.rs"),
            include_str!("light.rs"),
            include_str!("double.rs"),
            include_str!("moon.rs"),
            include_str!("high.rs"),
            include_str!("grind.rs"),
            include_str!("sticky.rs"),
            include_str!("asgard.rs"),
            include_str!("garden.rs"),
            include_str!("ember.rs"),
            include_str!("bluff.rs"),
        ];
        const CAME_OUT: [(u16, &str); MACHINES.len()] = [
            (1, "7d7d6e95ae70"),
            (1, "81318b799452"),
            (1, "d9cd5cfd3816"),
            (1, "c5d8942498ca"),
            (1, "e3557c9c357f"),
            (1, "aa8c0a49ffbd"),
            (1, "47dbce0a0bea"),
            (1, "ad29a525510f"),
            (1, "e80dedf701b7"),
            (1, "b4f370c81d2c"),
            (1, "409348d97383"),
            (1, "84e7291082ee"),
            (1, "6595abc04a9d"),
            (1, "08648d851e70"),
            (1, "2fb5ef2caa97"),
            (1, "a2de57b5e962"),
            (1, "d205b5849b9b"),
        ];
        let mut found = Vec::new();
        for (i, m) in MACHINES.iter().enumerate() {
            let mut all = Sha256::new();
            let is = written(rules[i]);
            assert!(is.contains("RULES:") && is.contains("PLAYS:"), "{}: {is}", m.name);
            all.update(is);
            // (And what makes chips of it, with the two pots: at the bets there were when they were written down.)
            for bet in super::super::reels::BETS {
                all.update(format!("{:?}", [1, 37, 250, 99_999, m.most * 100].map(|x| chips(bet, x))));
                if FIRST + i as u8 == ASGARD {
                    all.update(format!("{:?}", asgard::grown([bet, bet * 3, bet * 7])));
                }
                if FIRST + i as u8 == BLUFF {
                    all.update(format!("{} {}", bluff::feeds(bet), bluff::phoenix_wins(bet * 12_345)));
                }
            }
            for (play, n) in (0..m.plays.len()).flat_map(|p| (0..400u64).map(move |n| (p, n))) {
                let mut kept = if m.ground { 0 } else { n % 290 };
                // (Three rounds in a row, each with what the one before it left.)
                for turn in 0..3u64 {
                    let b = Bet { machine: FIRST + i as u8, bet: 100, play: play as u8, kept };
                    let (all_of_it, mut said) = (seed(n * 3 + turn + 77_000_000), Vec::new());
                    let s = loop {
                        let s = round(&b, &all_of_it, &said).unwrap();
                        all.update(format!("{s:?}"));
                        if s.asks == 0 {
                            break s;
                        }
                        said.push(((n + said.len() as u64) % s.asks as u64) as u8);
                    };
                    all.update(format!("{:?} {}", Outcome::of(&b, &all_of_it, &said), b.total()));
                    kept = s.kept;
                }
            }
            found.push((numbers(FIRST + i as u8), to_hex(&all.finalize().into())[..12].to_string()));
        }
        let now: Vec<(u16, &str)> = found.iter().map(|f| (f.0, f.1.as_str())).collect();
        assert_eq!(now, CAME_OUT);
        assert_eq!((numbers(FIRST - 1), numbers(200), changed()), (0, 0, Vec::new()));
    }

    /// The server plays a round without telling it, and the player's Pyr part by part with every beat: both come out the same, whatever's said; and what's told so far says
    /// nothing of what isn't.
    #[test]
    fn a_round_is_the_same_told_or_not() {
        let mut asked = 0;
        for n in 0..3_000 * MACHINES.len() as u64 {
            let (which, n) = ((n % MACHINES.len() as u64) as u8, n / MACHINES.len() as u64);
            let play = (n % MACHINES[which as usize].plays.len() as u64) as u8;
            let b = Bet { machine: FIRST + which, bet: 100, play, kept: n % 290 };
            let (house, me) = (seed(n), seed(n + 1_000_000));
            let all = super::super::round_seed(&house, &me, super::super::Game::Reels, n);
            let mut said = Vec::new();
            loop {
                let s = round(&b, &all, &said).unwrap();
                let open = Open { bet: b, nonce: n, commit: super::super::commit(&house), client_seed: me, seeds: (0..=said.len() as u32).map(|i| to_hex(&part_seed(&all, i))).collect(), said: said.clone(), since: None };
                let (beats, told) = open.told().unwrap();
                assert_eq!((beats.len(), told), (said.len() + 1, s), "{n}");
                if s.asks == 0 {
                    let o = Outcome::of(&b, &all, &said).unwrap().unwrap();
                    assert_eq!((o.paid, o.keeps), (chips(100, s.paid), s.kept));
                    let whole = super::super::Outcome::Show(o.clone());
                    super::super::verify(&super::super::commit(&house), &house, &me, n, &whole).unwrap();
                    let wrong = super::super::Outcome::Show(Outcome { paid: o.paid + 1, ..o });
                    assert!(super::super::verify(&super::super::commit(&house), &house, &me, n, &wrong).is_err());
                    break;
                }
                asked += 1;
                assert!(Outcome::of(&b, &all, &said).unwrap().is_err(), "it isn't over");
                assert!(round(&b, &all, &[said.clone(), vec![s.asks]].concat()).is_err(), "there's no such way");
                said.push((n % s.asks as u64) as u8);
            }
        }
        assert!(asked > 1_000 * MACHINES.len(), "{asked}");
    }

    /// Every machine there is has beats of its own, and what's said of it fits where it's said.
    #[test]
    fn every_machine_plays_by_itself() {
        for (i, m) in MACHINES.iter().enumerate() {
            let b = Bet { machine: FIRST + i as u8, bet: 100, play: 0, kept: 0 };
            let (_, beats) = part(&b, &seed(i as u64), None);
            let kind = format!("{beats:?}");
            assert!(kind.to_lowercase().starts_with(m.id), "{}: {}", m.id, &kind[..20]);
            assert!(m.plays[0].spins && m.plays[0].price == 100, "{}", m.name);
            assert!(m.pitch.len() <= 100 && m.pitch.ends_with('.') && (1..=5).contains(&m.wild) && m.most >= 1_000, "{}", m.name);
            assert!(MACHINES.iter().filter(|x| x.id == m.id || x.name == m.name).count() == 1);
            let won = |said: Vec<u8>, tale| Outcome { bet: b, said, paid: 5, keeps: 0, tale, pot: 0, feat: false }.headline();
            assert_eq!(won(vec![0], 0), format!("{} on {}", m.bonus, m.name));
            assert_eq!(won(vec![], 0), format!("a spin on {}", m.name));
            assert!(m.tales.iter().enumerate().all(|(i, t)| won(vec![0], i as u8 + 1) == format!("{t} on {}", m.name)));
            assert_eq!(won(vec![0], 200), format!("{} on {}", m.bonus, m.name), "(from a newer house)");
        }
        assert_eq!(part(&Bet { machine: 200, bet: 100, play: 0, kept: 0 }, &seed(1), None), (Stand::default(), Beats::Nothing));
    }

    /// A jackpot that's won is taken out of what there is, as much of it as there was when they set out; the smaller ones go with it, the bigger ones stay, and nobody's paid twice.
    #[test]
    fn a_jackpot_is_taken_once() {
        let o = |tale| Outcome { bet: Bet { machine: ASGARD, bet: 1_000, play: 0, kept: 0 }, said: vec![0], paid: 10_000, keeps: 0, tale, pot: 0, feat: false };
        let mut since = [250, 1_000, 7_000];
        assert_eq!((o(0).takes(None, &mut since), o(4).takes(None, &mut since)), (o(0), o(4)), "a feast, a fall: nothing's taken");
        assert_eq!(since, [250, 1_000, 7_000]);
        // The Major, by somebody who set out ten spins ago: 240 spins of 2% and 990 of half a percent of a thousand.
        let won = o(2).takes(Some([240, 990, 6_990]), &mut since);
        assert_eq!((won.jackpot(), won.pot, won.paid, since), (Some(1), 4_800 + 4_950, 10_000 + 9_750, [10, 10, 7_000]));
        // Somebody who'd set out before that finds what's left of it at the Grand.
        let won = o(3).takes(Some([240, 990, 6_990]), &mut since);
        assert_eq!((won.pot, since), (200 + 50 + 34_950, [0, 0, 10]));
        assert_eq!(o(1).takes(None, &mut since).pot, 0);
        // (Only Asgard has them.)
        let other = Outcome { bet: Bet { machine: FIRST, ..o(1).bet }, ..o(1) };
        assert_eq!(other.clone().takes(None, &mut [5; 3]), other);
    }

    #[test]
    fn what_a_bet_has_to_be() {
        let b = Bet { machine: FIRST, bet: 100, play: 0, kept: 0 };
        assert!(b.check().is_ok() && b.total() == 100);
        for bad in [Bet { machine: 200, ..b }, Bet { machine: 3, ..b }, Bet { bet: 101, ..b }, Bet { bet: 0, ..b }, Bet { play: 99, ..b }, Bet { kept: 1_000_000, ..b }] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        assert_eq!(chips(20, 105), 21);
        assert_eq!(from_hex(&to_hex(&seed(5))), Some(seed(5)));
        assert!(from_hex("zz").is_none() && from_hex(&"é".repeat(32)).is_none());
    }

    /// (Dec 30: "make the stakes go higher in Pyr Casino slots all the way up to 10 million spins".) Every machine takes them, bought ones too, and the same round comes to as many times its bet at each.
    #[test]
    fn it_pays_the_same_at_every_bet() {
        assert_eq!(BETS[..FIRST_BETS], super::super::reels::BETS);
        assert!(BETS.is_sorted() && BETS.contains(&FOR_ALL));
        for (i, m) in MACHINES.iter().enumerate() {
            for (play, n) in (0..m.plays.len() as u8).flat_map(|p| (0..40u64).map(move |n| (p, n))) {
                let at = |bet| Bet { machine: FIRST + i as u8, bet, play, kept: 0 };
                let (seed, mut said) = (seed(n * 7 + 5_000_000), Vec::new());
                let over = loop {
                    let s = round(&at(100), &seed, &said).unwrap();
                    for bet in BETS {
                        assert_eq!(round(&at(bet), &seed, &said).unwrap(), s, "{} at {bet}", m.name);
                    }
                    if s.asks == 0 {
                        break s;
                    }
                    said.push(((n + said.len() as u64) % s.asks as u64) as u8);
                };
                for bet in BETS {
                    let (b, o) = (at(bet), Outcome::of(&at(bet), &seed, &said).unwrap().unwrap());
                    assert!(b.check().is_ok());
                    assert_eq!((o.paid as u128, b.total() as u128), ((bet as u128 * over.paid as u128 + 50) / 100, (bet as u128 * at(100).total() as u128 + 50) / 100), "{} at {bet}", m.name);
                }
            }
            // (The dearest round there is, and the most it can pay, are numbers a chip count holds, and one a slot's page can count up in, to the chip.)
            let top = BETS[BETS.len() - 1];
            assert!(chips(top, m.most * 100) as u128 == top as u128 * m.most as u128 && top * m.most < 1 << 53, "{}", m.name);
        }
    }

    /// (Dec 30, his "A": 10 million for everybody; 20, 50 and 100 million "show up by themselves for whoever has ten spins' worth, and step back down if the stack gets too small".)
    #[test]
    fn a_bigger_bet_takes_a_stack() {
        const M: u64 = 1_000_000;
        for (chips, held, top) in [
            (0, 0, 10 * M),
            (49 * M, 0, 10 * M),
            (200 * M - 1, 0, 10 * M),
            (200 * M, 0, 20 * M),
            (499 * M, 0, 20 * M),
            (500 * M, 0, 50 * M),
            (1_000 * M, 0, 100 * M),
            (2_140 * M, 0, 100 * M),
            // One spin lost, and it's still there; it goes when there are fewer than five of them left.
            (180 * M, 20 * M, 20 * M),
            (100 * M, 20 * M, 20 * M),
            (100 * M - 1, 20 * M, 10 * M),
            (500 * M, 100 * M, 100 * M),
            (499 * M, 100 * M, 50 * M),
            (250 * M, 100 * M, 50 * M),
            (249 * M, 100 * M, 20 * M),
            (90 * M, 100 * M, 10 * M),
            (0, 100 * M, 10 * M),
        ] {
            assert_eq!(top_bet(chips, held), top, "{chips} chips, {held} before");
        }
        assert_eq!([100, 10 * M, 20 * M, 50 * M, 100 * M].map(opens_at), [0, 0, 200 * M, 500 * M, 1_000 * M]);
        let b = |bet| Bet { machine: FIRST, bet, play: 0, kept: 0 };
        assert!(b(10 * M).is_for(0, 0).is_ok() && b(20 * M).is_for(200 * M, 0).is_ok() && b(20 * M).is_for(180 * M, 20 * M).is_ok());
        assert_eq!(b(20 * M).is_for(180 * M, 0), Err("20,000,000 a spin opens at 200,000,000 chips".into()));
        assert_eq!(b(150_000).check(), Err("a spin is 20 to 100,000,000 chips".into()));
    }

    /// On the wire: a bet, a round that's over, one that's waiting.
    #[test]
    fn as_its_sent() {
        let b = super::super::Bet::Show(Bet { machine: 12, bet: 100, play: 1, kept: 7 });
        let j = serde_json::to_string(&b).unwrap();
        assert_eq!(j, r#"{"game":"show","machine":12,"bet":100,"play":1,"kept":7}"#);
        assert_eq!(serde_json::from_str::<super::super::Bet>(&j).unwrap(), b);
        let o = super::super::Outcome::Show(Outcome { bet: Bet { machine: 12, bet: 100, play: 0, kept: 3 }, said: vec![2], paid: 1_250, keeps: 5, tale: 0, pot: 0, feat: false });
        let back: super::super::Outcome = serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
        assert_eq!(back, o);
        assert_eq!((o.stats_key().as_str(), o.wagered(), o.paid()), ("reel_row:12", 100, 1_250));
        let j = serde_json::to_string(&o).unwrap();
        assert!(!j.contains("tale") && !j.contains("pot"), "said only where there is one");
    }
}
