//! The casino's store: chests, packs of cards, looks by themselves and chips, for Lux. (Blue, Dec 24, 2026: "Pyr Casino needs a store to sell chips, cards
//! packs, and whatever we can reasonably monetize on within the casino", with "a new currency", its payment "later, we won't worry about that right now,
//! this is just to test it".) So it's a test: Lux is given for nothing, no money's taken anywhere, and the page is there for the server's owner alone.
//!
//! No look and no card in here helps anybody win. What may be in a chest or a pack, and how often, is said on it before it's bought, worked out ([`odds`]) from the
//! very numbers it's opened with ([`open`]); what I'd have twice is said beforehand too ([`Rarity::back`]). And what was in it comes of two seeds, as a round
//! of the casino's does: the house's, whose fingerprint my Pyr had before I bought it, and one of my Pyr's own. It opens it again itself, and sees that it's
//! what I was given.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::avatars;
use crate::fair::Stream;
use crate::roster::Roster;

/// Which edition of all this it is: what there is, what it costs, what may be in it and how often, and who there is to be on a card. My Pyr writes on a chest
/// what it knows itself, and opens it again itself, so whoever sells it to me has to know the same: another edition's nothing sold, and one of the two to be
/// updated. **A number changed in here, or somebody new in `avatars::ALL` or gone from it, is another edition** (`its_the_edition_it_says` says so): two more each time, for the one
/// between is this one with somebody taken out ([`edition`]). (2: up to 0.18.0; 6: 0.18.1, the cast's 63.)
pub const EDITION: u32 = 6;

/// The edition as it's asked for: one more where somebody's been taken out of the casino's cast (0.18.1; `people`: who's still in, [`StoreView::people`]). A Pyr from before
/// that knows everybody's card, and would find such a house crooked: it's told to be updated instead.
pub fn edition(people: &[String]) -> u32 {
    EDITION + u32::from(!people.is_empty())
}

/// How seldom something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub const ALL: [Rarity; 4] = [Rarity::Common, Rarity::Rare, Rarity::Epic, Rarity::Legendary];

    pub fn name(self) -> &'static str {
        match self {
            Rarity::Common => "Common",
            Rarity::Rare => "Rare",
            Rarity::Epic => "Epic",
            Rarity::Legendary => "Legendary",
        }
    }

    /// What a look of it costs by itself.
    pub fn price(self) -> u64 {
        match self {
            Rarity::Common => 100,
            Rarity::Rare => 250,
            Rarity::Epic => 700,
            Rarity::Legendary => 1_800,
        }
    }

    /// The Lux that comes back for one I have already, out of a chest: two fifths of what it costs.
    pub fn back(self) -> u64 {
        self.price() * 2 / 5
    }
}

/// A look the store has (what it looks like is the app's; what it's called and its kind are with the rest: `progress::COSMETICS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ware {
    pub id: &'static str,
    pub rarity: Rarity,
}

const fn ware(id: &'static str, rarity: Rarity) -> Ware {
    Ware { id, rarity }
}

/// All of them. (What's unlocked by playing isn't among them: that's never bought. All but the Four Houses, which can be had both ways, won with a flush in
/// every suit or bought. Blue, of that deck: "I want them as a deck I can earn/buy".)
pub const WARES: [Ware; 21] = [
    ware("deck_houses", Rarity::Legendary),
    ware("fire_azure", Rarity::Rare),
    ware("fire_witch", Rarity::Rare),
    ware("fire_violet", Rarity::Epic),
    ware("fire_whitegold", Rarity::Legendary),
    ware("light_ruby", Rarity::Rare),
    ware("light_ice", Rarity::Rare),
    ware("light_aurora", Rarity::Epic),
    ware("light_phoenix", Rarity::Legendary),
    ware("frame_comet", Rarity::Rare),
    ware("frame_prism", Rarity::Epic),
    ware("frame_phoenix", Rarity::Legendary),
    ware("back_crown", Rarity::Rare),
    ware("back_prism", Rarity::Epic),
    ware("back_phoenix", Rarity::Legendary),
    ware("chips_onyx", Rarity::Rare),
    ware("chips_glass", Rarity::Epic),
    ware("felt_lagoon", Rarity::Rare),
    ware("felt_wine", Rarity::Rare),
    ware("felt_velvet", Rarity::Epic),
    ware("felt_galaxy", Rarity::Legendary),
];

/// One of them by its id.
pub fn a_ware(id: &str) -> Option<&'static Ware> {
    WARES.iter().find(|w| w.id == id)
}

/// How a card of one of the people is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Plain,
    Foil,
    Gold,
}

impl Finish {
    pub const ALL: [Finish; 3] = [Finish::Plain, Finish::Foil, Finish::Gold];

    pub fn name(self) -> &'static str {
        match self {
            Finish::Plain => "Plain",
            Finish::Foil => "Foil",
            Finish::Gold => "Gold",
        }
    }

    /// What four of a kind of it make.
    pub fn next(self) -> Option<Finish> {
        match self {
            Finish::Plain => Some(Finish::Foil),
            Finish::Foil => Some(Finish::Gold),
            Finish::Gold => None,
        }
    }
}

/// So many of a kind make one of the next finish. (It's a poker room.)
pub const OF_A_KIND: u32 = 4;

/// Something there's to be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Good {
    /// Lux itself, for money: which of [`LUX`].
    Lux(usize),
    Chips(usize),
    Chest(usize),
    Pack(usize),
    Look(&'static Ware),
}

/// What something costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Price {
    /// In cents of a dollar. (Nothing's charged: see the top.)
    Cents(u64),
    Lux(u64),
}

/// The bundles of Lux: what it's called, how much, for how many cents.
/// (In even dollars, each a little more for them than the one before. The Strongbox is there so that whoever wants one Legendary look needn't buy the Vault.)
pub const LUX: [(&str, u64, u64); 4] = [("Pouch", 500, 500), ("Casket", 1_100, 1_000), ("Strongbox", 2_300, 2_000), ("Vault", 6_000, 5_000)];
/// The heaps of chips: how many, for how much Lux.
pub const CHIPS: [(&str, u64, u64); 3] = [("Stack", 50_000, 100), ("Towers", 300_000, 500), ("Mountain", 2_000_000, 2_500)];

/// What one thing out of a chest or a pack may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    Chips(u64),
    /// Anybody's card, so finished.
    Card(Finish),
    /// Any look so rare.
    Look(Rarity),
}

/// So many things each out of these, so many times in ten thousand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub times: usize,
    pub of: &'static [(May, u32)],
}

/// A chest, or a pack of cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Case {
    pub name: &'static str,
    pub lux: u64,
    /// What's sure to be in it, in words.
    pub sure: &'static str,
    pub draws: &'static [Draw],
}

impl Case {
    /// How many things are in it.
    pub fn things(&self) -> usize {
        self.draws.iter().map(|d| d.times).sum()
    }
}

use Finish::{Foil, Gold, Plain};
use May::{Card, Chips, Look};

pub const CHESTS: [Case; 3] = [
    Case {
        name: "Ember Chest",
        lux: 100,
        sure: "Three things",
        draws: &[Draw { times: 3, of: &[(Chips(10_000), 3_600), (Chips(25_000), 1_700), (Card(Plain), 2_700), (Card(Foil), 1_300), (Look(Rarity::Rare), 600), (Look(Rarity::Epic), 90), (Look(Rarity::Legendary), 10)] }],
    },
    Case {
        name: "Royal Chest",
        lux: 300,
        sure: "Four things, one of them a Rare look or better",
        draws: &[
            Draw { times: 3, of: &[(Chips(40_000), 3_300), (Chips(100_000), 1_700), (Card(Foil), 3_600), (Card(Gold), 400), (Look(Rarity::Rare), 800), (Look(Rarity::Epic), 180), (Look(Rarity::Legendary), 20)] },
            Draw { times: 1, of: &[(Look(Rarity::Rare), 8_700), (Look(Rarity::Epic), 1_150), (Look(Rarity::Legendary), 150)] },
        ],
    },
    Case {
        name: "Phoenix Chest",
        lux: 900,
        sure: "Five things, one of them an Epic look or better",
        draws: &[
            Draw { times: 4, of: &[(Chips(150_000), 2_900), (Chips(500_000), 1_300), (Card(Foil), 2_900), (Card(Gold), 1_200), (Look(Rarity::Rare), 1_200), (Look(Rarity::Epic), 440), (Look(Rarity::Legendary), 60)] },
            Draw { times: 1, of: &[(Look(Rarity::Epic), 8_800), (Look(Rarity::Legendary), 1_200)] },
        ],
    },
];

/// The first Ember Chest anybody opens: on the house, and there's a look in it for sure, so that whoever's never been in here has something to wear from it.
/// (It's another chest, with chances of its own, and those are what's written on it as long as it's there: nothing about the others is any different for it.)
pub const FIRST: Case = Case {
    name: "Ember Chest",
    lux: 0,
    sure: "Three things, one of them a Rare look or better",
    draws: &[
        Draw { times: 2, of: &[(Chips(10_000), 3_600), (Chips(25_000), 1_700), (Card(Plain), 2_700), (Card(Foil), 1_300), (Look(Rarity::Rare), 600), (Look(Rarity::Epic), 90), (Look(Rarity::Legendary), 10)] },
        Draw { times: 1, of: &[(Look(Rarity::Rare), 9_000), (Look(Rarity::Epic), 900), (Look(Rarity::Legendary), 100)] },
    ],
};

pub const PACKS: [Case; 3] = [
    Case {
        name: "Campfire Pack",
        lux: 80,
        sure: "Five people, one of them Foil or better",
        draws: &[Draw { times: 4, of: &[(Card(Plain), 8_600), (Card(Foil), 1_250), (Card(Gold), 150)] }, Draw { times: 1, of: &[(Card(Foil), 9_500), (Card(Gold), 500)] }],
    },
    Case {
        name: "Royal Pack",
        lux: 200,
        sure: "Five people, two of them Foil or better",
        draws: &[Draw { times: 3, of: &[(Card(Plain), 6_400), (Card(Foil), 3_150), (Card(Gold), 450)] }, Draw { times: 2, of: &[(Card(Foil), 8_800), (Card(Gold), 1_200)] }],
    },
    Case {
        name: "Phoenix Pack",
        lux: 550,
        sure: "Five people, all Foil or better, one Gold",
        draws: &[Draw { times: 4, of: &[(Card(Foil), 8_600), (Card(Gold), 1_400)] }, Draw { times: 1, of: &[(Card(Gold), 10_000)] }],
    },
];

impl Good {
    /// Everything there is, in the order it's shown.
    pub fn all() -> impl Iterator<Item = Good> {
        (0..CHESTS.len()).map(Good::Chest).chain((0..PACKS.len()).map(Good::Pack)).chain(WARES.iter().map(Good::Look)).chain((0..CHIPS.len()).map(Good::Chips)).chain((0..LUX.len()).map(Good::Lux))
    }

    /// What it's asked for by: "chest1", "pack0", "chips2", "lux0", or the look's own id.
    pub fn id(self) -> String {
        match self {
            Good::Lux(i) => format!("lux{i}"),
            Good::Chips(i) => format!("chips{i}"),
            Good::Chest(i) => format!("chest{i}"),
            Good::Pack(i) => format!("pack{i}"),
            Good::Look(w) => w.id.to_string(),
        }
    }

    pub fn from_id(id: &str) -> Option<Good> {
        Good::all().find(|g| g.id() == id)
    }

    pub fn price(self) -> Price {
        match self {
            Good::Lux(i) => Price::Cents(LUX[i].2),
            Good::Chips(i) => Price::Lux(CHIPS[i].2),
            Good::Chest(i) => Price::Lux(CHESTS[i].lux),
            Good::Pack(i) => Price::Lux(PACKS[i].lux),
            Good::Look(w) => Price::Lux(w.rarity.price()),
        }
    }

    /// Whether it'd be the one that's on the house for whoever has this: their first Ember Chest. (Nobody has to pay to see what this is.)
    pub fn is_first(self, purse: &Purse) -> bool {
        !purse.first && self == Good::Chest(0)
    }

    /// What it costs whoever has this.
    pub fn price_for(self, purse: &Purse) -> Price {
        if self.is_first(purse) { Price::Lux(0) } else { self.price() }
    }

    /// What's opened with it, the `first` time ([`FIRST`]) or any other.
    pub fn opened_as(self, first: bool) -> Option<&'static Case> {
        if first && self == Good::Chest(0) { Some(&FIRST) } else { self.opened() }
    }

    /// The chest or the pack it is, if it's one: something that's opened.
    pub fn opened(self) -> Option<&'static Case> {
        match self {
            Good::Chest(i) => CHESTS.get(i),
            Good::Pack(i) => PACKS.get(i),
            _ => None,
        }
    }
}

/// What came out of one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Thing {
    Chips(u64),
    /// Somebody's card: who (`avatars`), and how it's finished.
    Card { who: String, finish: Finish },
    /// A look, and how much Lux came back for it if I had it already (0: it's new to me).
    Look { id: String, back: u64 },
}

impl Thing {
    /// How seldom it is, for the light it's shown in.
    pub fn rarity(&self) -> Rarity {
        match self {
            Thing::Chips(_) | Thing::Card { finish: Finish::Plain, .. } => Rarity::Common,
            Thing::Card { finish: Finish::Foil, .. } => Rarity::Rare,
            Thing::Card { finish: Finish::Gold, .. } => Rarity::Epic,
            Thing::Look { id, .. } => a_ware(id).map_or(Rarity::Rare, |w| w.rarity),
        }
    }
}

/// The seed one's opened with: the house's (whose fingerprint was shown before), the buyer's own, and how many they'd opened.
pub fn seed(house: &[u8; 32], mine: &[u8; 32], nth: u64) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"pyr store v1");
    h.update(house);
    h.update(mine);
    h.update(nth.to_le_bytes());
    h.finalize().into()
}

/// What's in one, by its seed. (Looks as if I had none of them: what comes back for one I have is worked out as it's given, [`give`]. `people`: whose cards there are, by
/// their keys, as the store says it; empty, everybody's.)
pub fn open(of: &Case, seed: [u8; 32], people: &[String]) -> Vec<Thing> {
    let everybody: Vec<&str> = if people.is_empty() { avatars::all().iter().map(|a| a.key).collect() } else { people.iter().map(|k| k.as_str()).collect() };
    let mut s = Stream::new(seed);
    let mut out: Vec<Thing> = Vec::with_capacity(of.things());
    for d in of.draws {
        for _ in 0..d.times {
            let all: u32 = d.of.iter().map(|x| x.1).sum();
            let mut at = s.below(all);
            let may = d
                .of
                .iter()
                .find(|x| {
                    let here = at < x.1;
                    at = at.wrapping_sub(if here { 0 } else { x.1 });
                    here
                })
                .map_or(d.of[0].0, |x| x.0);
            out.push(match may {
                May::Chips(n) => Thing::Chips(n),
                May::Card(finish) => {
                    // (Nobody's in one twice, but where there are fewer of them than cards.)
                    let there = |a: &str, out: &[Thing]| out.iter().any(|t| matches!(t, Thing::Card { who, .. } if who == a));
                    let free: Vec<&str> = everybody.iter().copied().filter(|a| !there(a, &out)).collect();
                    let free = if free.is_empty() { &everybody } else { &free };
                    Thing::Card { who: free[s.below(free.len() as u32) as usize].to_string(), finish }
                }
                May::Look(rarity) => {
                    let there = |w: &Ware, out: &[Thing]| out.iter().any(|t| matches!(t, Thing::Look { id, .. } if id == w.id));
                    let free: Vec<&Ware> = WARES.iter().filter(|w| w.rarity == rarity && !there(w, &out)).collect();
                    Thing::Look { id: free[s.below(free.len() as u32) as usize].id.to_string(), back: 0 }
                }
            });
        }
    }
    out
}

/// How likely it is that there's at least one of these in it, in ten thousandths: what's written on it, in the order it's written.
pub fn odds(of: &Case) -> Vec<(May, f64)> {
    let mut all: Vec<May> = Vec::new();
    for (may, _) in of.draws.iter().flat_map(|d| d.of) {
        if !all.contains(may) {
            all.push(*may);
        }
    }
    let chance = |may: May| {
        let none: f64 = of
            .draws
            .iter()
            .map(|d| {
                let total: u32 = d.of.iter().map(|x| x.1).sum();
                let this: u32 = d.of.iter().filter(|x| x.0 == may).map(|x| x.1).sum();
                (1.0 - this as f64 / total as f64).powi(d.times as i32)
            })
            .product();
        1.0 - none
    };
    all.into_iter().map(|m| (m, chance(m))).collect()
}

/// How likely it is that there's somebody new in a pack, for whoever has a card of so many (`have`) of them already, out of so many (`all`).
pub fn somebody_new(of: &Case, have: usize, all: usize) -> f64 {
    // (Everybody in one's somebody else, and anybody's as likely as anybody. Once there's nobody left, it's anybody again: that one's nobody new.)
    let cards = of.things().min(all);
    1.0 - (0..cards).map(|i| have.saturating_sub(i) as f64 / (all - i) as f64).product::<f64>()
}

/// What somebody has of the store's, in their record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Purse {
    /// (All of it given for nothing, while there's no way to pay: it's to be wiped, with what it bought, before there is.)
    pub lux: u64,
    /// The cards: whose, and how many of each finish ([`Finish::ALL`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cards: BTreeMap<String, [u32; 3]>,
    /// The people whose cards they've not looked at yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fresh: Vec<String>,
    /// How many chests and packs they've opened; and whether they've had the chest that's on the house.
    pub opened: u64,
    pub first: bool,
    /// The last one, as it was opened: it's told again to whoever asks with the same click (the answer went with their connection, say).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<Opened>,
    /// The chips they've had from here, bought and out of chests: what's to be taken back when it's wiped. (Their looks and their cards can be told by what they are.)
    pub chips: u64,
    /// What they've bought last, the newest last: what, for how much Lux, when (ms since 1970), and the number it was asked for with, so that a click
    /// that was sent twice buys once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Bought>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bought {
    pub what: String,
    pub lux: u64,
    pub at: i64,
    pub once: u64,
}

/// As many as are kept.
const KEPT: usize = 40;

/// The store as it's sent: what I have there, what everything costs, the fingerprint of the house's seed for the next thing I open, and what I've just opened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreView {
    pub purse: Purse,
    /// By each thing's id. (What's asked is what the server says, whatever this Pyr was made with.)
    pub prices: Vec<(String, Price)>,
    #[serde(with = "crate::net::hex32")]
    pub commit: [u8; 32],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened: Option<Opened>,
    /// The click that nothing was sold for, as things weren't as they'd been shown: the seed's another (the server was started again, say, or something was opened
    /// on another PC), or the price. Here they are as they are now; it can be asked for again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale: Option<u64>,
    /// Whose cards there are here, by their keys, once somebody's been taken out of the casino's cast (0.18.1); empty, everybody's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<String>,
}

/// What I was shown as I asked for something, and agreed to: it's sold like that or not at all. My own Pyr keeps it, to look over what comes by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub what: String,
    pub once: u64,
    /// My own seed.
    pub mine: [u8; 32],
    /// The fingerprint of the house's; how many I'd opened, and whether this would be the one that's on the house.
    pub commit: [u8; 32],
    pub nth: u64,
    pub first: bool,
    pub price: Price,
    /// Whose cards there were.
    pub people: Vec<String>,
}

impl Asked {
    /// One of the store's goods asked for, as `v` shows it. (Nothing, if it isn't shown any price.)
    pub fn of(good: Good, v: &StoreView, once: u64, mine: [u8; 32]) -> Option<Asked> {
        let what = good.id();
        let price = v.prices.iter().find(|p| p.0 == what)?.1;
        Some(Asked { what, once, mine, commit: v.commit, nth: v.purse.opened, first: good.is_first(&v.purse), price, people: v.people.clone() })
    }

    /// The same, of what's shown now: the price has to be the one that was agreed to. (Whether it's on the house goes with that.)
    pub fn again(&self, v: &StoreView) -> Option<Asked> {
        let now = Asked::of(Good::from_id(&self.what)?, v, self.once, self.mine)?;
        (now.price == self.price && now.first == self.first).then_some(now)
    }
}

/// Something I've opened: what it was, the click it was opened by, how many I'd opened before it, what was in it, and the two seeds it came of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opened {
    pub what: String,
    pub once: u64,
    pub nth: u64,
    /// Whether it was the one that's on the house.
    pub first: bool,
    pub things: Vec<Thing>,
    #[serde(with = "crate::net::hex32")]
    pub house: [u8; 32],
    #[serde(with = "crate::net::hex32")]
    pub mine: [u8; 32],
}

impl Opened {
    /// Opened again, by what I asked for: whether it's that, the house's seed is the one whose fingerprint I had before I bought it, and this is what comes of it
    /// and mine. (All of what goes into it was settled before the house had my seed, or it could try till it liked what came out.)
    pub fn check(&self, asked: &Asked) -> Result<(), String> {
        if self.mine != asked.mine || self.once != asked.once {
            return Err("it wasn't opened with this Pyr's own seed".into());
        }
        if self.what != asked.what || self.first != asked.first || self.nth != asked.nth {
            return Err("it isn't the one that was asked for".into());
        }
        if crate::fair::commit(&self.house) != asked.commit {
            return Err("the house's seed isn't the one it showed the fingerprint of".into());
        }
        let of = Good::from_id(&self.what).and_then(|g| g.opened_as(self.first)).ok_or("this Pyr doesn't know what was opened")?;
        let plain = |t: &Thing| if let Thing::Look { id, .. } = t { Thing::Look { id: id.clone(), back: 0 } } else { t.clone() };
        if open(of, seed(&self.house, &self.mine, self.nth), &asked.people) != self.things.iter().map(plain).collect::<Vec<_>>() {
            return Err("what was in it isn't what its seeds say".into());
        }
        Ok(())
    }
}

impl Purse {
    /// Nothing in it, and there never was (a record's as it was before there was a store).
    pub fn is_empty(&self) -> bool {
        *self == Purse::default()
    }

    /// Whether this very click's been seen to.
    pub fn has_had(&self, once: u64) -> bool {
        self.log.iter().any(|b| b.once == once)
    }

    pub fn note(&mut self, what: String, lux: u64, at: i64, once: u64) {
        self.log.push(Bought { what, lux, at, once });
        let more = self.log.len().saturating_sub(KEPT);
        self.log.drain(..more);
    }

    pub fn cards_of(&self, who: &str) -> [u32; 3] {
        self.cards.get(who).copied().unwrap_or_default()
    }

    /// A card more. Whether it's the first of them so finished.
    fn add(&mut self, who: &str, finish: Finish) -> bool {
        let n = self.cards.entry(who.to_string()).or_default();
        let first = n[finish as usize] == 0;
        n[finish as usize] = n[finish as usize].saturating_add(1);
        if first && !self.fresh.iter().any(|w| w == who) {
            self.fresh.push(who.to_string());
        }
        first
    }

    /// Four of a kind into one of the next finish.
    pub fn four_of_a_kind(&mut self, who: &str, finish: Finish) -> Result<Finish, String> {
        let next = finish.next().ok_or("there's nothing finer than Gold")?;
        let n = self.cards.get_mut(who).filter(|n| n[finish as usize] >= OF_A_KIND).ok_or("it takes four of a kind")?;
        n[finish as usize] -= OF_A_KIND;
        self.add(who, next);
        Ok(next)
    }

    /// Whether I've a card of everybody who's here in a company, however it's finished.
    pub fn has_company(&self, here: &Roster, set: u8) -> bool {
        let them = here.of_company(set);
        !them.is_empty() && them.iter().all(|a| self.cards_of(a.key).iter().any(|n| *n > 0))
    }

    /// How many of the people who are here I've a card of, of how many; and how many of those are gold.
    pub fn album(&self, here: &Roster) -> (usize, usize, usize) {
        let have = |i: usize| here.everybody().iter().filter(|a| self.cards_of(a.key)[i..].iter().any(|n| *n > 0)).count();
        (have(0), here.everybody().len(), have(2))
    }

    /// The people whose cards I've not looked at yet, of those who are here.
    pub fn fresh_here(&self, here: &Roster) -> Vec<String> {
        self.fresh.iter().filter(|k| here.playable(k).is_some()).cloned().collect()
    }
}

/// What's come out of one, given: cards into the album, looks to `have` (what I've been given), Lux for those I had. The chips there were in it; and everything as it's
/// shown, each look saying what came back for it.
pub fn give(purse: &mut Purse, have: &mut dyn FnMut(&str) -> bool, things: Vec<Thing>) -> (u64, Vec<Thing>) {
    let mut chips = 0u64;
    let shown = things
        .into_iter()
        .map(|t| match t {
            Thing::Chips(n) => {
                chips += n;
                Thing::Chips(n)
            }
            Thing::Card { who, finish } => {
                purse.add(&who, finish);
                Thing::Card { who, finish }
            }
            Thing::Look { id, .. } => {
                // (`have`: whether I had it; it's mine from here on.)
                let back = if have(&id) { a_ware(&id).map_or(0, |w| w.rarity.back()) } else { 0 };
                purse.lux = purse.lux.saturating_add(back);
                Thing::Look { id, back }
            }
        })
        .collect();
    (chips, shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fair::seed_from;
    use std::collections::{BTreeSet, HashMap};

    /// What's written on a chest is what's in it: opened a hundred thousand times, each thing comes as often as it says.
    #[test]
    fn whats_said_on_it_is_whats_in_it() {
        for of in CHESTS.iter().chain(&PACKS).chain([&FIRST]) {
            const N: u64 = 100_000;
            let mut seen: HashMap<String, u64> = HashMap::new();
            let key = |m: &May| format!("{m:?}");
            for n in 0..N {
                let out = open(of, seed(&seed_from(n), &seed_from(n + 7), n), &[]);
                assert_eq!(out.len(), of.things());
                let kinds: BTreeSet<String> = out
                    .iter()
                    .map(|t| {
                        key(&match t {
                            Thing::Chips(c) => May::Chips(*c),
                            Thing::Card { finish, .. } => May::Card(*finish),
                            Thing::Look { id, .. } => May::Look(a_ware(id).unwrap().rarity),
                        })
                    })
                    .collect();
                for k in kinds {
                    *seen.entry(k).or_default() += 1;
                }
                // Nobody twice, and no look twice.
                let who: Vec<String> = out.iter().filter_map(|t| match t { Thing::Card { who, .. } => Some(who.clone()), Thing::Look { id, .. } => Some(id.clone()), _ => None }).collect();
                assert_eq!(who.iter().collect::<BTreeSet<_>>().len(), who.len(), "{}: {who:?}", of.name);
            }
            for (may, chance) in odds(of) {
                let was = seen.get(&key(&may)).copied().unwrap_or(0) as f64 / N as f64;
                let off = (chance * (1.0 - chance) / N as f64).sqrt() * 4.5 + 1e-9;
                assert!((was - chance).abs() <= off, "{}: {may:?} {was} of the time, and it says {chance}", of.name);
            }
        }
    }

    /// Every number adds up: each draw's to ten thousand, dearer is better in every way that's sold, and more at once is never worse.
    #[test]
    fn its_numbers_add_up() {
        for of in CHESTS.iter().chain(&PACKS).chain([&FIRST]) {
            for d in of.draws {
                assert_eq!(d.of.iter().map(|x| x.1).sum::<u32>(), 10_000, "{}", of.name);
            }
        }
        let sure = |b: &Case, m: May| odds(b).into_iter().find(|o| o.0 == m).map_or(0.0, |o| o.1);
        for all in [&CHESTS, &PACKS] {
            for w in all.windows(2) {
                assert!(w[0].lux < w[1].lux);
                for m in [May::Look(Rarity::Epic), May::Look(Rarity::Legendary), May::Card(Finish::Gold)] {
                    assert!(sure(&w[0], m) <= sure(&w[1], m), "{m:?} is likelier in the {} than in the {}", w[0].name, w[1].name);
                }
            }
        }
        // (What's sure to be in one, in words, is sure to be.)
        assert!(sure(&PACKS[2], May::Card(Finish::Gold)) > 0.999_999);
        let each = |t: &[(&str, u64, u64)]| t.iter().map(|x| x.1 as f64 / x.2 as f64).collect::<Vec<_>>();
        for by in [each(&LUX), each(&CHIPS)] {
            assert!(by.windows(2).all(|w| w[0] < w[1]), "{by:?}");
        }
    }

    /// What it says is sure to be in one always is.
    #[test]
    fn whats_sure_is_sure() {
        for n in 0..3_000 {
            let at = |b: &Case| open(b, seed(&seed_from(n), &seed_from(1), n), &[]);
            let looks = |all: &[Thing], least: Rarity| all.iter().filter(|t| matches!(t, Thing::Look { .. }) && t.rarity() >= least).count();
            let cards = |all: &[Thing], least: Finish| all.iter().filter(|t| matches!(t, Thing::Card { finish, .. } if *finish >= least)).count();
            assert!(looks(&at(&CHESTS[1]), Rarity::Rare) >= 1 && looks(&at(&CHESTS[2]), Rarity::Epic) >= 1 && looks(&at(&FIRST), Rarity::Rare) >= 1);
            assert!(cards(&at(&PACKS[0]), Finish::Foil) >= 1 && cards(&at(&PACKS[1]), Finish::Foil) >= 2);
            assert!(cards(&at(&PACKS[2]), Finish::Foil) == 5 && cards(&at(&PACKS[2]), Finish::Gold) >= 1);
        }
    }

    /// What I was given is looked over by my own Pyr: the seeds have to be the ones, and what was in it what they say.
    #[test]
    fn my_pyr_opens_it_again() {
        let (house, mine) = (seed_from(11), seed_from(12));
        let commit = crate::fair::commit(&house);
        let mut o = Opened { what: "pack1".into(), once: 5, nth: 3, first: false, things: open(&PACKS[1], seed(&house, &mine, 3), &[]), house, mine };
        let asked = Asked { what: "pack1".into(), once: 5, mine, commit, nth: 3, first: false, price: Price::Lux(200), people: Vec::new() };
        assert_eq!(o.check(&asked), Ok(()));
        assert!(o.check(&Asked { commit: crate::fair::commit(&seed_from(13)), ..asked.clone() }).is_err(), "another seed than it said");
        // (A house that tried others till it liked one: another of them, another pack, another place in the row.)
        for (n, what, first) in [(4, "pack1", false), (3, "pack0", false), (3, "pack1", true)] {
            let of = Good::from_id(what).unwrap().opened_as(first).unwrap();
            let other = Opened { what: what.into(), nth: n, first, things: open(of, seed(&house, &mine, n), &[]), ..o.clone() };
            assert!(other.check(&asked).is_err(), "{n} {what} {first}");
        }
        assert!(Opened { once: 6, ..o.clone() }.check(&asked).is_err());
        // (A look I had already came back as Lux: it's still what was in it.)
        let mut chest = Opened { what: "chest2".into(), things: open(&CHESTS[2], seed(&house, &mine, 3), &[]), ..o.clone() };
        for t in &mut chest.things {
            if let Thing::Look { back, .. } = t {
                *back = 280;
            }
        }
        assert_eq!(chest.check(&Asked { what: "chest2".into(), ..asked.clone() }), Ok(()));
        o.things.swap(0, 1);
        assert!(o.check(&asked).is_err(), "not what was in it");
    }

    /// Anybody's first Ember Chest is on the house, whatever they've opened before it, and it's the one with a look in it for sure; from then on it's as it says
    /// on it. My Pyr's told which of the two it was, and opens that one again.
    #[test]
    fn the_first_one_is_on_the_house() {
        let mut p = Purse { opened: 3, ..Default::default() };
        let ember = Good::Chest(0);
        assert_eq!((ember.price_for(&p), ember.opened_as(ember.is_first(&p))), (Price::Lux(0), Some(&FIRST)));
        assert_eq!((Good::Chest(1).price_for(&p), Good::Pack(0).price_for(&p)), (Price::Lux(CHESTS[1].lux), Price::Lux(PACKS[0].lux)));
        assert_eq!((FIRST.name, FIRST.things()), (CHESTS[0].name, CHESTS[0].things()));
        assert_eq!(Good::Chest(1).opened_as(true), Some(&CHESTS[1]));
        let (house, mine) = (seed_from(21), seed_from(22));
        let it = |first: bool, of: &Case| Opened { what: "chest0".into(), once: 1, nth: 3, first, things: open(of, seed(&house, &mine, 3), &[]), house, mine };
        let asked = |first: bool| Asked { what: "chest0".into(), once: 1, mine, commit: crate::fair::commit(&house), nth: 3, first, price: Price::Lux(0), people: Vec::new() };
        assert_eq!((it(true, &FIRST).check(&asked(true)), it(false, &CHESTS[0]).check(&asked(false))), (Ok(()), Ok(())));
        assert!(it(true, &CHESTS[0]).check(&asked(true)).is_err(), "not the one it said it was");
        assert!(it(false, &CHESTS[0]).check(&asked(true)).is_err(), "the free one was asked for");
        p.first = true;
        assert_eq!((ember.price_for(&p), ember.opened_as(ember.is_first(&p))), (Price::Lux(CHESTS[0].lux), Some(&CHESTS[0])));
    }

    /// Whoever has nobody meets somebody in every pack, whoever has everybody meets nobody new, and in between it's as often as it's said.
    #[test]
    fn how_likely_it_is_to_meet_somebody() {
        let all = avatars::all().len();
        assert_eq!((somebody_new(&PACKS[0], 0, all), somebody_new(&PACKS[0], all, all)), (1.0, 0.0));
        // (All but one: as many in a pack, of as many.)
        assert!((somebody_new(&PACKS[0], all - 1, all) - 5.0 / all as f64).abs() < 1e-9);
        let have: BTreeSet<&str> = avatars::all().iter().take(50).map(|a| a.key).collect();
        const N: u64 = 40_000;
        let new = (0..N).filter(|n| open(&PACKS[0], seed(&seed_from(*n), &seed_from(9), *n), &[]).iter().any(|t| matches!(t, Thing::Card { who, .. } if !have.contains(who.as_str())))).count();
        let (was, says) = (new as f64 / N as f64, somebody_new(&PACKS[0], 50, all));
        assert!((was - says).abs() < 4.5 * (says * (1.0 - says) / N as f64).sqrt(), "{was} of the time, and it says {says}");
    }

    /// Asked for again when things have moved on, it's asked for as they are now, but never at another price; and the first chest had meanwhile isn't free again.
    #[test]
    fn nothings_asked_for_at_another_price() {
        let v = |lux: u64, purse: Purse, commit: u8| StoreView { prices: Good::all().map(|g| (g.id(), if g == Good::Chest(1) { Price::Lux(lux) } else { g.price_for(&purse) })).collect(), purse, commit: [commit; 32], ..Default::default() };
        let asked = Asked::of(Good::Chest(1), &v(300, Purse { opened: 2, first: true, ..Default::default() }, 1), 9, [7; 32]).unwrap();
        assert_eq!((asked.nth, asked.commit, asked.price), (2, [1; 32], Price::Lux(300)));
        let now = asked.again(&v(300, Purse { opened: 3, first: true, ..Default::default() }, 2)).unwrap();
        assert_eq!((now.nth, now.commit, now.once, now.mine), (3, [2; 32], 9, [7; 32]));
        assert_eq!(asked.again(&v(350, Purse::default(), 2)), None);
        let free = Asked::of(Good::Chest(0), &v(300, Purse::default(), 1), 1, [0; 32]).unwrap();
        assert!(free.first && free.price == Price::Lux(0));
        assert_eq!(free.again(&v(300, Purse { opened: 1, first: true, ..Default::default() }, 2)), None);
    }

    /// Whatever's in here that my Pyr goes by to write on a chest and to open it again, put together: a change to any of it is another edition, and that's to be
    /// said ([`EDITION`]), or an older Pyr finds the house crooked. (Changed something? Two more, and the number this says.)
    #[test]
    fn its_the_edition_it_says() {
        use sha2::{Digest, Sha256};
        let all = format!("{CHESTS:?}{FIRST:?}{PACKS:?}{WARES:?}{LUX:?}{CHIPS:?}{:?}", avatars::all().iter().map(|a| a.key).collect::<Vec<_>>());
        let sum = Sha256::digest(all.as_bytes());
        let sum: String = sum[..6].iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!((EDITION, sum.as_str()), (6, "6b54c8f7de13"));
    }

    /// Both seeds count, and so does which it is.
    #[test]
    fn neither_can_pick_whats_in_it() {
        let (house, mine) = (seed_from(3), seed_from(4));
        let first = seed(&house, &mine, 1);
        assert_eq!(first, seed(&house, &mine, 1));
        for other in [seed(&seed_from(5), &mine, 1), seed(&house, &seed_from(5), 1), seed(&house, &mine, 2)] {
            assert_ne!(first, other);
        }
    }

    /// Everything's asked for by a name of its own and has a price; every look there is to win can be bought by itself too.
    #[test]
    fn everything_has_a_name_and_a_price() {
        let ids: Vec<String> = Good::all().map(|g| g.id()).collect();
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
        for g in Good::all() {
            assert_eq!(Good::from_id(&g.id()), Some(g));
            assert!(matches!(g.price(), Price::Lux(n) | Price::Cents(n) if n > 0));
            assert_eq!(matches!(g, Good::Lux(_)), matches!(g.price(), Price::Cents(_)), "only Lux is for money");
        }
        assert_eq!(Good::from_id("chest9"), None);
        for r in [Rarity::Rare, Rarity::Epic, Rarity::Legendary] {
            // (Five of a kind can't be drawn from fewer: `open` would have nobody left to give.)
            assert!(WARES.iter().filter(|w| w.rarity == r).count() >= CHESTS.iter().map(Case::things).max().unwrap(), "{r:?}");
        }
    }

    /// Given: the chips there were, the cards into the album, a look the first time, and Lux for it every time after.
    #[test]
    fn what_i_have_comes_back_as_lux() {
        let mut purse = Purse::default();
        let mut mine: BTreeSet<String> = BTreeSet::new();
        let things = vec![Thing::Chips(500), Thing::Card { who: "granite".into(), finish: Finish::Foil }, Thing::Look { id: "fire_azure".into(), back: 0 }];
        let (chips, shown) = give(&mut purse, &mut |id| !mine.insert(id.into()), things.clone());
        assert_eq!((chips, &shown, purse.lux), (500, &things, 0));
        let (_, shown) = give(&mut purse, &mut |id| !mine.insert(id.into()), things);
        assert_eq!((shown[2].clone(), purse.lux), (Thing::Look { id: "fire_azure".into(), back: Rarity::Rare.back() }, Rarity::Rare.back()));
        assert_eq!((purse.cards_of("granite"), purse.fresh.len(), purse.album(&Roster::default())), ([0, 2, 0], 1, (1, avatars::all().len(), 0)));
    }

    /// Four of a kind make one that's finer, till it's gold.
    #[test]
    fn four_of_a_kind_makes_a_finer_one() {
        let mut p = Purse::default();
        for _ in 0..19 {
            p.add("granite", Finish::Plain);
        }
        assert!(p.four_of_a_kind("nobody", Finish::Plain).is_err());
        for _ in 0..4 {
            assert_eq!(p.four_of_a_kind("granite", Finish::Plain), Ok(Finish::Foil));
        }
        assert!(p.four_of_a_kind("granite", Finish::Plain).is_err());
        assert_eq!(p.four_of_a_kind("granite", Finish::Foil), Ok(Finish::Gold));
        assert!(p.four_of_a_kind("granite", Finish::Gold).is_err());
        assert_eq!(p.cards_of("granite"), [3, 0, 1]);
    }

    /// A company's whole with a card of everybody in it, however they're finished.
    #[test]
    fn a_whole_company() {
        let mut p = Purse::default();
        let here = Roster::default();
        let them = here.of_company(3);
        for (i, a) in them.iter().enumerate() {
            assert!(!p.has_company(&here, 3), "{i}");
            p.add(a.key, Finish::ALL[i % 3]);
        }
        assert!(p.has_company(&here, 3) && !p.has_company(&here, 4));
    }

    /// A click that's sent twice buys once, however long ago the first was, as far back as forty things.
    #[test]
    fn a_click_buys_once() {
        let mut p = Purse::default();
        for n in 0..60u64 {
            assert!(!p.has_had(n));
            p.note("chest0".into(), 100, n as i64, n);
            assert!(p.has_had(n));
        }
        assert_eq!((p.log.len(), p.log[0].once), (KEPT, 20));
    }

    /// Somebody's taken out of the casino's cast: they're in no pack, however many are opened, and my Pyr finds the house as honest as before, knowing who's left; it wouldn't, of a
    /// house that said nothing of it. What I have of them stays mine, unseen, till they're back.
    #[test]
    fn whoevers_out_is_in_no_pack() {
        let out = |keys: &[&str]| Roster::of(&crate::roster::Cast::without(keys.iter().copied()));
        let here = out(&["shark", "fox"]);
        let people = here.people();
        assert_eq!((people.len(), edition(&people), edition(&[])), (avatars::all().len() - 2, EDITION + 1, EDITION));
        let (mine, mut usual) = (seed_from(3), 0);
        for n in 0..20_000 {
            let house = seed_from(n + 100);
            let things = open(&PACKS[2], seed(&house, &mine, n), &people);
            let who: Vec<&str> = things.iter().filter_map(|t| if let Thing::Card { who, .. } = t { Some(who.as_str()) } else { None }).collect();
            assert!(!who.contains(&"shark") && !who.contains(&"fox") && who.iter().collect::<BTreeSet<_>>().len() == who.len(), "{who:?}");
            if n < 200 {
                let o = Opened { what: "pack2".into(), once: 1, nth: n, first: false, things, house, mine };
                let asked = Asked { what: "pack2".into(), once: 1, mine, commit: crate::fair::commit(&house), nth: n, first: false, price: Price::Lux(1), people: people.clone() };
                assert_eq!(o.check(&asked), Ok(()));
                usual += usize::from(o.check(&Asked { people: Vec::new(), ..asked }).is_ok());
            }
        }
        assert!(usual < 5, "{usual} of 200 are what they'd be with everybody in");
        // (Everybody but three gone: a pack of five has somebody in it twice, and none of the others.)
        let three: Vec<String> = ["owl", "fox", "toad"].map(String::from).to_vec();
        for n in 0..200 {
            let things = open(&PACKS[2], seed(&seed_from(n), &mine, n), &three);
            assert!(things.len() == PACKS[2].things() && things.iter().all(|t| matches!(t, Thing::Card { who, .. } if three.contains(who))));
        }
        assert_eq!((somebody_new(&PACKS[2], 0, 3), somebody_new(&PACKS[2], 3, 3)), (1.0, 0.0));
        let mut p = Purse::default();
        for k in ["shark", "owl"] {
            p.add(k, Finish::Gold);
        }
        assert_eq!((p.album(&here), p.fresh_here(&here)), ((1, 61, 1), vec!["owl".to_string()]));
        assert_eq!((p.album(&Roster::default()), p.fresh_here(&Roster::default()).len()), ((2, 63, 2), 2));
        // The rest of a company's all of it, with one of them out; and nobody of it here is no company.
        for a in here.of_company(3) {
            p.add(a.key, Finish::Plain);
        }
        assert!(p.has_company(&here, 3) && p.cards_of("fox") == [0, 0, 0] && !p.has_company(&Roster::default(), 3));
        let gone: Vec<&str> = Roster::default().of_company(3).iter().map(|a| a.key).collect();
        assert!(!p.has_company(&out(&gone), 3));
    }
}
