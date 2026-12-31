//! Who's in the casino's cast here, and who's been taken out of it (0.18.1). Blue, Dec 30, 2026: "allow me to delete characters that can be played with deleted from
//! added in the the CMS menu", and "when a character is removed, I want no evidence of them in Pyr Casino other than in the CMS".
//!
//! The server keeps a [`Cast`] (who's out, and whoever was added here) and tells everybody's Pyr; a [`Roster`] is that made ready to be asked, and it's the only way to
//! somebody who can be played as: `avatars` hands nobody out by itself but to the control room ([`Roster::ever`]). So whatever's written later asks who's here, or it
//! doesn't compile. Somebody who's out is nobody's pick, sits at no table, is no bot's face, is in no pack and no album, in nobody else's story ([`Roster::story`]), and the
//! slot they host is closed ([`Roster::closed`]). It's all kept: put back, they're back whole, and whoever played as them does again.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};

use crate::avatars::{self, Avatar, SETS, Set};

/// Who's out and who's been added, as the server keeps it and tells it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cast {
    /// Whoever's been taken out, by their keys.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<String>,
    /// Whoever's been added here, in the order they came.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<Own>,
}

/// So many can be added at most: they all go round with every look at the lobby.
pub const OWN_MOST: usize = 40;
/// The longest each of their words may be, in letters, as everybody else's are: their name, their line, a fact (where they're from, what they brought, how they play), and their story.
pub const OWN_NAME: usize = 20;
pub const OWN_LINE: usize = 60;
pub const OWN_FACT: usize = 40;
pub const OWN_STORY: usize = 340;
/// What's said of somebody who was added without a line, or without a story.
pub const NO_LINE: &str = "Just walked in.";
pub const NO_STORY: &str = "Nobody's heard their story yet.";

/// Somebody who was added to a casino in its control room, with a picture, a name and a story of their own (0.18.1). They're somebody like everybody else from there on: a pick, a card, a bot's face, the
/// front seat's; they can be taken out and put back; and they can be changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    /// "own" and eight figures by chance ([`Own::is_key`]): nobody else's on any server, and never given to somebody else.
    pub key: String,
    /// Whose company they're in (one of [`SETS`]).
    pub set: u8,
    pub name: String,
    pub line: String,
    pub story: String,
    pub from: String,
    pub brought: String,
    pub plays: String,
    /// Their picture, head to toe: a file of the server's.
    pub pic: String,
    /// Where their face is in it, in thousandths: the middle of what a seat shows (how far across, how far down, as shares of the figure), how wide that is (a share of the figure's height), and how high
    /// over the ring's middle it may stand (in rings).
    pub face: [u16; 4],
}

impl Own {
    pub fn is_key(key: &str) -> bool {
        key.strip_prefix("own").is_some_and(|k| k.len() == 8 && k.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    }

    /// As it's kept: one line of each, with no space at either end or two in a row.
    pub fn tidied(mut self) -> Own {
        for t in [&mut self.name, &mut self.line, &mut self.story, &mut self.from, &mut self.brought, &mut self.plays] {
            let line: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            *t = line.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        self
    }

    /// Whether they can be somebody here; or what's still wanting, for whoever's writing them.
    pub fn check(&self) -> Result<(), String> {
        let n = |t: &str| t.chars().count();
        if n(&self.name) < 2 {
            return Err("they need a name".into());
        }
        if self.pic.is_empty() {
            return Err("they need a picture".into());
        }
        let words = [
            ("name", &self.name, OWN_NAME),
            ("line", &self.line, OWN_LINE),
            ("story", &self.story, OWN_STORY),
            ("home", &self.from, OWN_FACT),
            ("present", &self.brought, OWN_FACT),
            ("way to play", &self.plays, OWN_FACT),
        ];
        if let Some((what, _, most)) = words.iter().find(|(_, t, most)| n(t) > *most) {
            return Err(format!("their {what} can be {most} letters long at most"));
        }
        let [x, y, wide, up] = self.face;
        let there = x <= 1_000 && y <= 1_000 && (40..=2_500).contains(&wide) && (500..=3_000).contains(&up);
        if !there || self.set as usize >= SETS.len() || self.pic.len() > 64 || !self.pic.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("choose their picture once more, and a company for them".into());
        }
        Ok(())
    }

    /// Where their face is, as everybody's picture has it.
    pub fn at(&self) -> [f32; 4] {
        self.face.map(|v| v as f32 / 1_000.0)
    }
}

/// Somebody who was added, as everybody else is. What's drawn holds on to them, so they're kept as long as Pyr runs, once for each way they've been written. (None who can't be here; and there's an end to
/// it: a server might tell of one after another.)
fn kept(own: &Own) -> Option<&'static Avatar> {
    static KNOWN: LazyLock<Mutex<HashMap<Own, &'static Avatar>>> = LazyLock::new(Default::default);
    if !Own::is_key(&own.key) || own.check().is_err() {
        return None;
    }
    let written = Own { pic: String::new(), face: [0; 4], ..own.clone() };
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(a) = known.get(&written) {
        return Some(a);
    }
    if known.len() >= 4_096 {
        return None;
    }
    let keep = |t: &str| -> &'static str { Box::leak(t.to_string().into_boxed_str()) };
    let a: &'static Avatar = Box::leak(Box::new(Avatar {
        key: keep(&own.key),
        set: Some(own.set),
        name: keep(&own.name),
        line: if own.line.is_empty() { NO_LINE } else { keep(&own.line) },
        story: if own.story.is_empty() { NO_STORY } else { keep(&own.story) },
        from: keep(&own.from),
        brought: keep(&own.brought),
        plays: keep(&own.plays),
    }));
    known.insert(written, a);
    Some(a)
}

impl Cast {
    /// Everybody but these.
    pub fn without<'a>(out: impl IntoIterator<Item = &'a str>) -> Cast {
        Cast { out: out.into_iter().map(String::from).collect(), ..Default::default() }
    }

    /// Somebody's added, or (by their key) whoever was added before is changed: whether they're new. Their name's nobody else's here, nor of anybody who's been taken out: put back, there'd be two.
    pub fn adds(&mut self, who: Own) -> Result<bool, String> {
        who.check()?;
        if !Own::is_key(&who.key) {
            return Err("there's nobody called that on this server's Pyr".into());
        }
        let name = who.name.to_lowercase();
        if Roster::of(self).ever().iter().copied().chain(&avatars::DEALERS).any(|a| a.key != who.key && a.name.to_lowercase() == name) {
            return Err(format!("{} is somebody else here already: give them a name of their own", who.name));
        }
        if let Some(was) = self.own.iter_mut().find(|o| o.key == who.key) {
            *was = who;
            return Ok(false);
        }
        if self.own.len() >= OWN_MOST {
            return Err(format!("{OWN_MOST} have been added, and that's a full house: change one of them into somebody new"));
        }
        self.own.push(who);
        Ok(true)
    }

    /// Everybody's in and nobody's been added: there's nothing to tell.
    pub fn is_usual(&self) -> bool {
        *self == Cast::default()
    }

    /// Takes `key` out, or puts them back; whether that changed anything. The last one there stays: somebody has to play.
    pub fn puts(&mut self, key: &str, on: bool) -> Result<bool, String> {
        let there = Roster::of(self);
        if !there.ever().iter().any(|a| a.key == key) {
            return Err("there's nobody called that on this server's Pyr".into());
        }
        let is_in = there.playable(key).is_some();
        if is_in == on {
            return Ok(false);
        }
        if on {
            self.out.retain(|k| k != key);
        } else {
            if there.everybody().len() == 1 {
                return Err("that's the last one: somebody has to stay and play".into());
            }
            self.out.push(key.into());
        }
        Ok(true)
    }
}

/// Who hosts which of the slots, by the machine and the one who's there. (The others' hosts play nobody at the tables.)
pub const HOSTS: [(&str, &str); 13] = [
    ("fish", "shark"),
    ("ronin", "ronin"),
    ("lives", "pharaoh"),
    ("frost", "viking"),
    ("light", "lamplighter"),
    ("double", "witch"),
    ("moon", "astronaut"),
    ("high", "diva"),
    ("grind", "grinder"),
    ("sticky", "bandit"),
    ("garden", "golem"),
    ("ember", "dragon"),
    ("bluff", "b1uff"),
];

/// Whoever of them comes to the party on Pyr Sevens as a guest. (Its other six play nobody at the tables: with one of them in there's somebody for each of its seven chairs.)
pub const GUESTS: [&str; 12] = ["viking", "golem", "witch", "diva", "shark", "dragon", "ronin", "lamplighter", "grinder", "pharaoh", "astronaut", "bandit"];

/// The slot somebody hosts, if they do.
pub fn hosts(key: &str) -> Option<&'static str> {
    HOSTS.iter().find(|(_, who)| *who == key).map(|(machine, _)| *machine)
}

/// What somebody's story says of somebody else, and what it says when they're out: (whose story, who's spoken of (either of two), as it's told, as it's told without them).
/// The dealers' too: they stay, and those they speak of may go.
const TOLD: &[(&str, &[&str], &str, &str)] = &[
    (
        "fish",
        &["genie"],
        "He fished a teapot out of the canal and got three wishes. He wished for a goldfish, then for a second so the first wouldn't be lonely. Then he asked the genie what he would like.",
        "He fished an old boot out of the canal, and there was a goldfish living in it. He went back for a second, so the first wouldn't be lonely. Every morning he asks them both how they slept.",
    ),
    ("fish", &["shark"], "He sits beside Gary the Shark, because that seat is always free.", "He always packs one sandwich too many, in case somebody's hungry."),
    (
        "shark",
        &["fish"],
        "the whole table left, except for a man in waders, who gave him half a sandwich. He's had the same seat ever since, and he has never taken that man's last chip.",
        "the whole table left. He said it to every empty chair instead, and tipped the dealer. By Friday they'd all come back, and he has never taken anybody's last chip.",
    ),
    ("astronaut", &["fish"], "The goldfish was a present from a man in waders. Nobody should go that far alone, he said.", "She'd taken a goldfish along, because nobody should go that far alone."),
    ("genie", &["fish"], "The last man wished for two goldfish, and then asked him what he would like.", "The last one to rub it was only doing the dishes, and asked him what he would like."),
    ("tourist", &["count"], "One of them came out blank, so he learned to draw.", "The light's too low for half of them, so he learned to draw."),
    ("count", &["tourist"], "Then a sunburned man in sandals sat down and drew him.", "So one evening he sat down and drew himself from memory."),
    (
        "grandma",
        &["reaper"],
        "Every Tuesday a tall gentleman in black plays her for something she won't discuss. Eleven years, and he hasn't won yet. His feet looked cold that first night, so she gave him slippers. Lovely manners, she says. No idea when to fold.",
        "She learned cards to keep the grandchildren busy one long winter, and they haven't won a hand since. Anybody who sits down with her gets a pair of slippers, because their feet look cold. She says that she's only in it for the company. She counts the company's chips.",
    ),
    (
        "rookie",
        &["heiress"],
        "just as a girl with a heavy bag asked if anybody was walking her way. He folded. He's never told her, and he'd do it again.",
        "just as the old man beside him put in his last chip. He folded. He's never told him, and he'd do it again.",
    ),
    (
        "heiress",
        &["rookie"],
        "One boy asked if it was heavy. It is. Now he carries it home for her, right across town, explaining poker the whole way. She hasn't told him that she has a driver. The driver follows with the lights off.",
        "Nobody asks if it's heavy. It is. She walks home with it, right across town, practicing her bluffs out loud. She thinks that she's alone. Her driver follows with the lights off, and says she's getting very good.",
    ),
    ("owl", &["lamplighter"], "the last lamp", "the night baker"),
    ("owl", &["admiral"], "the rowboat", "the milk cart"),
    ("owl", &["rookie", "heiress"], "the boy with the gold bag", "the girl from the flower stall"),
    ("duchess", &["jeweler"], "Only her jeweler knows.", "She hasn't told a soul."),
    ("jeweler", &["duchess"], "it was about a duchess's diamonds", "it was to somebody who needed to hear it"),
    (
        "diva",
        &["phantom"],
        "Somebody keeps the old piano at Pyr in perfect tune. She's never asked who. On Sundays she leaves a rose on the lid, and sings the last song to the floorboards.",
        "The old piano at Pyr is missing a key, and she sings that note herself. On Sundays she stays until closing, and gives the last song to whoever's sweeping up.",
    ),
    ("phantom", &["diva"], "at night, for a singer who never asked who did it", "at night, and nobody ever asked who did it"),
    ("whale", &["diva"], "He heard a woman singing, all the way down in the deep", "He heard music, all the way down in the deep"),
    ("whale", &["smith"], "The blacksmith built him the eighth.", "The eighth used to be part of a ship."),
    ("smith", &["whale"], "a chair for a very large gentleman", "a weathercock"),
    ("smith", &["android"], "once a face. She did the face in gold", "once a teacup. She did the teacup in gold"),
    ("android", &["granite"], "under a big brown coat", "under a borrowed blanket"),
    ("ronin", &["smith"], "He gave the steel to the blacksmith, and she made a kettle.", "He had the steel melted down, and made into a kettle."),
    (
        "fatso",
        &["smith"],
        "He only leaned over the blacksmith's pot to get his donut back. She offered to scrape the gold off.",
        "He only leaned over a pot of melted gold to get his donut back. They offered to scrape it off.",
    ),
    ("baron", &["hologram"], "a singer at Pyr told him", "a lady at Pyr told him"),
    (
        "hologram",
        &["baron"],
        "There's a thin man with a splendid mustache who stands up whenever she comes in. She wasn't made to look for him. She looks for him.",
        "The whole room stands up when she comes in. She wasn't made to blush. She blushes.",
    ),
    (
        "gunslinger",
        &["dragon"],
        "She carried it home inside her coat, took it for a coal, and put it on the fire. It hatched. She visits on birthdays.",
        "She carried it home inside her coat. On cold nights she lends it to whoever's sitting nearest the door.",
    ),
    ("dragon", &["salamander"], "It was the accountant.", "It was the queen of hearts, and the dealer wanted her back."),
    (
        "salamander",
        &["dragon"],
        "He never wanted children. Then something hatched in his grate and called him Mama. He's corrected it several times. He has also bought a very small chair.",
        "He says that he's only there for the warmth. On the first of every month he pays his rent to the fire, in exact change, and waits politely for a receipt.",
    ),
    ("don", &["pilot"], "The kitten was handed down to him off a roof by a very large machine, and nobody came for her.", "The kitten was asleep in his hat one morning, and nobody came for her."),
    ("bandit", &["grandma"], "an old lady handed him soup", "the cook handed him soup"),
    ("bounty", &["bandit"], "He's been after the bandit for six years", "He's been after the same man for six years"),
    ("bounty", &["bandit"], "and she's best friends with the raccoon", "and she cries when he raises his voice"),
    ("safecracker", &["don"], "what the Don keeps in his", "what the mayor keeps in his"),
    (
        "reaper",
        &["grandma"],
        "Eleven years ago he called on an old lady, and she told him to sit down, he was letting the cold in. They play every Tuesday, for the usual stakes. He's very good at cards. She doesn't know how good, and he isn't going to tell her.",
        "Eleven years ago he called on somebody who asked if there was time for one more hand. There was. There's been time every Tuesday since. He's very good at cards. Nobody at Pyr knows how good, and he isn't going to say.",
    ),
    ("widow", &["reaper"], "The only other one who always came was a tall man in slippers. He holds the door for her now.", "Every New Year she lays the table for eight, and tells them how the cards went."),
    ("panther", &["oracle"], "was wearing a blindfold.", "was the new cook, who nearly dropped the soup."),
    (
        "gargoyle",
        &["gorgon"],
        "Every morning a woman takes off her dark glasses, looks him straight in the eye and says hello. He'd wave, but there's a pigeon asleep. He thinks she knows.",
        "Every morning the whole street looks up to see if he's still there, and somebody always says hello. He'd wave, but there's a pigeon asleep. He thinks they know.",
    ),
    (
        "gorgon",
        &["gargoyle"],
        "There's one person in town that she can look at properly. He works on the roof. Every morning she takes up two coffees.",
        "Every morning she takes her coffee up on the roof, slips the glasses off, and has a good look at the whole town. From up there it's quite safe.",
    ),
    ("oracle", &["trickster"], "She knows what became of the sun, too, and who was to blame. She always saves him a seat.", "She knows when the sun's coming back, too. She's only waiting for somebody to ask."),
    (
        "jade",
        &["cardsharp"],
        "She caught the best cheat on the river with a single look, and he's played straight ever since. She knows which card he still keeps up his sleeve. She's been waiting nine years for him to play it.",
        "The day her sister had twins, she dealt the whole night shift and nobody noticed a thing. On her break she went out to the yard and danced. Only the cook saw, and he hasn't said a word.",
    ),
    ("lou", &["couturier"], "A famous designer keeps offering him a new one.", "People keep offering him a new one."),
];

/// Who's here, ready to be asked.
#[derive(Clone, Debug)]
pub struct Roster {
    cast: Cast,
    /// Everybody who can be played as here, in the order they're shown.
    here: Vec<&'static Avatar>,
    /// And everybody there ever was, whoever's out among them.
    ever: Vec<&'static Avatar>,
    /// Who each of the bots is here: usually whoever they always were.
    bots: Vec<(&'static str, &'static Avatar)>,
    /// Whoever's out, by their keys.
    away: Vec<&'static str>,
}

impl Default for Roster {
    fn default() -> Self {
        Self::of(&Cast::default())
    }
}

impl PartialEq for Roster {
    fn eq(&self, other: &Self) -> bool {
        self.cast == other.cast
    }
}

impl Roster {
    pub fn of(cast: &Cast) -> Self {
        let mut ever: Vec<&'static Avatar> = avatars::all().iter().collect();
        for (i, own) in cast.own.iter().enumerate().take(OWN_MOST) {
            let Some(a) = kept(own).filter(|_| !cast.own[..i].iter().any(|o| o.key == own.key)) else { continue };
            // (After the last of their company: so they're shown, and so one turns from each to the next.)
            let at = ever.iter().rposition(|b| b.set == a.set).map_or(ever.len(), |k| k + 1);
            ever.insert(at, a);
        }
        let mut here: Vec<&'static Avatar> = ever.iter().copied().filter(|a| !cast.out.iter().any(|k| k == a.key)).collect();
        // (Nobody at all: that's no cast. A server never says so.)
        if here.is_empty() {
            here = ever.clone();
        }
        let bots = avatars::bots_among(&here);
        let away = ever.iter().map(|a| a.key).filter(|k| !here.iter().any(|a| a.key == *k)).collect();
        Self { cast: cast.clone(), here, ever, bots, away }
    }

    pub fn cast(&self) -> &Cast {
        &self.cast
    }

    /// Everybody who can be played as here, in the order they're shown.
    pub fn everybody(&self) -> &[&'static Avatar] {
        &self.here
    }

    /// **For the control room alone**: everybody there ever was, whoever's out too. (A test looks for who else asks.)
    pub fn ever(&self) -> &[&'static Avatar] {
        &self.ever
    }

    /// What was written of somebody who's been added here, with their picture; none for those who have always been there.
    pub fn own(&self, key: &str) -> Option<&Own> {
        self.cast.own.iter().find(|o| o.key == key)
    }

    /// Whoever's been added here, taken out again or not: so that their pictures are there when they're wanted.
    pub fn added(&self) -> &[Own] {
        &self.cast.own
    }

    /// The companies that have somebody here, each with who's in it.
    pub fn companies(&self) -> Vec<(&'static Set, Vec<&'static Avatar>)> {
        SETS.iter().enumerate().map(|(i, s)| (s, self.of_company(i as u8))).filter(|(_, them)| !them.is_empty()).collect()
    }

    /// Who's here of a company.
    pub fn of_company(&self, set: u8) -> Vec<&'static Avatar> {
        self.here.iter().copied().filter(|a| a.set == Some(set)).collect()
    }

    /// One that can be played as here.
    pub fn playable(&self, key: &str) -> Option<&'static Avatar> {
        self.here.iter().copied().find(|a| a.key == key)
    }

    /// The one after `who`, or before them (`by`: 1 or -1), round and round. (After somebody who isn't here: the first; before them, the last.)
    pub fn beside(&self, who: &Avatar, by: i32) -> &'static Avatar {
        let n = self.here.len() as i32;
        let i = self.here.iter().position(|a| a.key == who.key).map_or(if by > 0 { -1 } else { 0 }, |i| i as i32);
        self.here[(i + by).rem_euclid(n) as usize]
    }

    /// Who has the front seat in the lobby, by what the server says: whoever was picked in the control room, or the casino's own; either of them out, whoever's first.
    /// (A newer server's may be somebody this Pyr doesn't know.)
    pub fn front_seat(&self, picked: &str) -> &'static Avatar {
        self.playable(picked).or_else(|| self.playable(avatars::FACE)).unwrap_or(self.here[0])
    }

    /// Who the bot called `name` is here ("Ace"; "Ace 2", at a tournament with more bots than names, is somebody else who's free).
    pub fn of_bot(&self, name: &str) -> &'static Avatar {
        let mut words = name.split_whitespace();
        let first = words.next().unwrap_or(name);
        if words.next().is_none()
            && let Some((_, a)) = self.bots.iter().find(|(n, _)| n.eq_ignore_ascii_case(first))
        {
            return a;
        }
        let free: Vec<&'static Avatar> = self.here.iter().copied().filter(|a| !self.bots.iter().any(|(_, b)| b.key == a.key)).collect();
        let among = if free.is_empty() { &self.here } else { &free };
        among[(avatars::mixed(avatars::by_letters(name)) % among.len() as u64) as usize]
    }

    /// Somebody's story as it's told here: without a word of whoever's out.
    pub fn story(&self, who: &Avatar) -> Cow<'static, str> {
        let mut told: Cow<'static, str> = Cow::Owned(who.story.to_string());
        for (_, of, says, instead) in TOLD.iter().filter(|(teller, ..)| *teller == who.key) {
            if of.iter().any(|k| self.is_out(k)) {
                told = Cow::Owned(told.replace(says, instead));
            }
        }
        told
    }

    /// Whoever's been taken out, by their keys: for what has to do without them (a slot that has them as a guest, or a word of them).
    pub fn away(&self) -> &[&'static str] {
        &self.away
    }

    /// Their names: for what might still say one of them, to be unsaid.
    pub fn away_names(&self) -> impl Iterator<Item = &'static str> {
        self.ever.iter().filter(|a| self.is_out(a.key)).map(|a| a.name)
    }

    /// Whether somebody's been taken out.
    pub fn is_out(&self, key: &str) -> bool {
        self.away.contains(&key)
    }

    /// Whether a slot's closed here: whoever hosts it is out; or, for the party, all of the guests who could be.
    pub fn closed(&self, machine: &str) -> bool {
        !self.away.is_empty() && (HOSTS.iter().any(|(m, who)| *m == machine && self.is_out(who)) || machine == "bluff" && GUESTS.iter().all(|k| self.is_out(k)))
    }

    /// Who can be had out of a pack here, as the store tells it and its packs are opened by; empty, everybody as they come.
    pub fn people(&self) -> Vec<String> {
        let usual = self.here.iter().map(|a| a.key).eq(avatars::all().iter().map(|a| a.key));
        if usual { Vec::new() } else { self.here.iter().map(|a| a.key.to_string()).collect() }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn without(out: &[&str]) -> Roster {
        Roster::of(&Cast::without(out.iter().copied()))
    }

    fn somebody(key: &str, name: &str) -> Own {
        Own {
            key: key.into(),
            set: 3,
            name: name.into(),
            line: "Knows every lock in town by its first name.".into(),
            story: "One winter she opened a safe and found somebody asleep in it. She closed it again, softly, and came back with a blanket.".into(),
            from: "the house with two doors".into(),
            brought: "a key that fits everything".into(),
            plays: "with her ear to the table".into(),
            pic: "00ff17".into(),
            face: [500, 170, 360, 1_600],
        }
    }

    /// Blue, Dec 30: "added in the the CMS menu". Somebody who's added is somebody like everybody else.
    #[test]
    fn somebody_of_ones_own_is_one_of_them() {
        let mut c = Cast::default();
        let (juno, wren) = (somebody("own0123abcd", "Juno"), somebody("own4567cdef", "Wren"));
        assert_eq!((c.adds(juno.clone()), c.adds(Own { set: 0, ..wren.clone() })), (Ok(true), Ok(true)));
        assert!(!c.is_usual());
        let r = Roster::of(&c);
        let who = r.playable("own0123abcd").unwrap();
        assert_eq!((who.name, who.set, r.story(who).as_ref(), r.own(who.key)), ("Juno", Some(3), juno.story.as_str(), Some(&juno)));
        assert_eq!((r.everybody().len(), r.ever().len(), r.added().len(), r.own("fox")), (67, 67, 2, None));
        // With their company, after the last of it: in the list of them, and from one to the next.
        let them = r.of_company(3);
        assert_eq!((them.len(), them.last().unwrap().key), (9, "own0123abcd"));
        assert_eq!(r.beside(them[7], 1).key, "own0123abcd");
        assert_eq!(r.beside(r.of_company(4)[0], -1).key, "own0123abcd");
        // The same one whoever asks, whichever picture they have; and somebody else once they're written anew.
        let again = |o: &Own| kept(o).unwrap();
        assert!(std::ptr::eq(again(&juno), who) && std::ptr::eq(again(&Own { pic: "ab".into(), ..juno.clone() }), who));
        assert_eq!(again(&Own { line: "Sleeps in it.".into(), ..juno.clone() }).line, "Sleeps in it.");
        // In the front seat, in the packs, and as a face for a bot that has nobody's.
        assert_eq!(r.front_seat("own0123abcd").key, "own0123abcd");
        assert!(r.people().len() == 67 && r.people().iter().any(|k| k == "own4567cdef"));
        assert!((2..400).any(|n| r.of_bot(&format!("Ace {n}")).key.starts_with("own")));
        for p in &crate::bots::persona::ALL {
            assert_eq!(r.of_bot(p.name).key, Roster::default().of_bot(p.name).key, "{} is who they always were", p.name);
        }
        // Taken out, and put back; and the last one there may be one of them.
        assert_eq!((c.puts("own0123abcd", false), c.puts("own0123abcd", false)), (Ok(true), Ok(false)));
        let r = Roster::of(&c);
        assert!(r.playable("own0123abcd").is_none() && r.is_out("own0123abcd") && r.away_names().eq(["Juno"]) && r.ever().len() == 67);
        for a in Roster::of(&c).everybody().to_vec().iter().filter(|a| a.key != "own4567cdef") {
            assert_eq!(c.puts(a.key, false), Ok(true));
        }
        assert!(c.puts("own4567cdef", false).is_err());
        let r = Roster::of(&c);
        assert_eq!((r.everybody().len(), r.people(), r.front_seat("").name, r.of_bot("Ace").name), (1, vec!["own4567cdef".to_string()], "Wren", "Wren"));
        // As it's kept, and as it's told; and by a server that says none of it.
        assert_eq!(serde_json::from_str::<Cast>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        assert_eq!(serde_json::from_str::<Cast>(r#"{"out":["fox"]}"#).unwrap(), Cast::without(["fox"]));
    }

    #[test]
    fn whoever_is_added_is_whole() {
        let mut c = Cast::default();
        let juno = somebody("own0123abcd", "Juno");
        c.adds(juno.clone()).unwrap();
        // Changed: the same one, by another name if need be, and nobody new.
        assert_eq!((c.adds(Own { name: "Juno Bright".into(), ..juno.clone() }), c.own.len(), c.own[0].name.as_str()), (Ok(false), 1, "Juno Bright"));
        // A name that's somebody else's, however it's written: one of those who were always there, one who's out, a dealer.
        c.puts("reaper", false).unwrap();
        for name in ["Gary the Shark", "the reaper", "JUNO BRIGHT", avatars::DEALERS[0].name] {
            assert!(c.adds(somebody("own4567cdef", name)).is_err(), "{name}");
        }
        // Wanting something, or too long, or nobody's picture; and what's told of somebody like that by a server is nobody.
        let wrong: [(&str, Own); 9] = [
            ("name", Own { name: "J".into(), ..juno.clone() }),
            ("picture", Own { pic: String::new(), ..juno.clone() }),
            ("name", Own { name: "J".repeat(OWN_NAME + 1), ..juno.clone() }),
            ("story", Own { story: "word ".repeat(80), ..juno.clone() }),
            ("line", Own { line: "w".repeat(OWN_LINE + 1), ..juno.clone() }),
            ("home", Own { from: "w".repeat(OWN_FACT + 1), ..juno.clone() }),
            ("picture", Own { pic: "../../config".into(), ..juno.clone() }),
            ("picture", Own { face: [500, 170, 0, 1_600], ..juno.clone() }),
            ("company", Own { set: SETS.len() as u8, ..juno.clone() }),
        ];
        for (what, own) in wrong {
            let no = own.check().unwrap_err();
            assert!(no.contains(what), "{what}: {no}");
            assert!(c.adds(own.clone()).is_err());
            assert_eq!(Roster::of(&Cast { own: vec![own], ..Default::default() }).ever().len(), 65, "{what}");
        }
        for key in ["", "fox", "own", "own0123ABCD", "own0123abcde", "own0123abc/"] {
            assert!(!Own::is_key(key) && c.adds(Own { key: key.into(), ..somebody("", "Kit") }).is_err(), "{key}");
        }
        // The longest there can be is fine; and what's typed with spaces and line ends is tidied.
        let full = Own { name: "é".repeat(OWN_NAME), line: "é".repeat(OWN_LINE), story: "é".repeat(OWN_STORY), from: "é".repeat(OWN_FACT), brought: "é".repeat(OWN_FACT), plays: "é".repeat(OWN_FACT), ..juno.clone() };
        assert_eq!(full.check(), Ok(()));
        assert_eq!(Own { story: "  One\r\n\r\nand   two\t".into(), ..juno.clone() }.tidied().story, "One and two");
        // Told of twice, they're one; and there's an end to how many there can be.
        assert_eq!(Roster::of(&Cast { own: vec![juno.clone(), juno.clone()], ..Default::default() }).ever().len(), 66);
        let mut c = Cast::default();
        for i in 0..OWN_MOST {
            assert_eq!(c.adds(somebody(&format!("own{i:08x}"), &format!("Kit {i}"))), Ok(true));
        }
        assert!(c.adds(somebody("ownffffffff", "Kit")).unwrap_err().contains("full house"));
        assert_eq!(Roster::of(&c).ever().len(), 65 + OWN_MOST);
        // (All of them go round with every look at the lobby.)
        let told = serde_json::to_string(&c).unwrap().len();
        assert!(told < 32_000, "{told} bytes");
    }

    #[test]
    fn everybodys_in_till_somebody_is_taken_out() {
        let all = Roster::default();
        assert_eq!((all.everybody().len(), all.ever().len(), all.companies().len()), (65, 65, 8));
        assert!(all.cast().is_usual() && all.people().is_empty());
        assert_eq!(all.front_seat("").key, avatars::FACE);
        assert_eq!((all.front_seat("whale").key, all.front_seat("somebody newer").key), ("whale", avatars::FACE));
        for a in all.everybody() {
            let r = without(&[a.key]);
            assert_eq!(r.everybody().len(), 64);
            assert!(r.playable(a.key).is_none() && r.is_out(a.key) && !r.people().iter().any(|k| k == a.key), "{}", a.key);
            assert!(r.companies().iter().all(|(_, them)| !them.iter().any(|b| b.key == a.key)));
            assert_ne!(r.front_seat(a.key).key, a.key);
            assert_ne!(r.beside(a, 1).key, a.key);
            assert_ne!(r.beside(a, -1).key, a.key);
        }
        assert!(!all.is_out("nobody at all"));
    }

    #[test]
    fn taken_out_and_put_back() {
        let mut c = Cast::default();
        assert_eq!((c.puts("fox", false), c.puts("fox", false), c.out.clone()), (Ok(true), Ok(false), vec!["fox".to_string()]));
        assert_eq!((c.puts("fox", true), c.puts("fox", true)), (Ok(true), Ok(false)));
        assert!(c.is_usual());
        assert!(c.puts("jade", false).is_err() && c.puts("nobody", false).is_err() && c.puts("", false).is_err(), "a dealer deals, and nobody's nobody");
        // Down to the last one, and they stay.
        let all: Vec<&str> = Roster::default().ever().iter().map(|a| a.key).collect();
        for k in &all[1..] {
            assert_eq!(c.puts(k, false), Ok(true));
        }
        assert!(c.puts(all[0], false).is_err());
        let r = Roster::of(&c);
        assert_eq!((r.everybody().len(), r.front_seat("").key, r.of_bot("Ace").key, r.of_bot("Rook 7").key), (1, all[0], all[0], all[0]));
        assert_eq!((r.beside(r.everybody()[0], 1).key, r.companies().len()), (all[0], 1));
        // As it's kept, and as it's told: nothing at all while everybody's in.
        assert_eq!(serde_json::to_string(&Cast::default()).unwrap(), "{}");
        let c = without(&["fox"]).cast().clone();
        assert_eq!(serde_json::from_str::<Cast>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
    }

    /// The bots are who they always were, and as many people as there are bots, whoever's out.
    #[test]
    fn a_bot_whose_face_is_out_is_somebody_else() {
        let usual = Roster::default();
        for p in &crate::bots::persona::ALL {
            let was = usual.of_bot(p.name);
            let r = without(&[was.key]);
            assert_ne!(r.of_bot(p.name).key, was.key, "{} is still {}", p.name, was.key);
            for q in crate::bots::persona::ALL.iter().filter(|q| q.name != p.name) {
                assert_eq!(r.of_bot(q.name).key, usual.of_bot(q.name).key, "{} became somebody else, and it's {} who's out", q.name, was.key);
            }
            let faces: BTreeSet<&str> = crate::bots::persona::ALL.iter().map(|q| r.of_bot(q.name).key).collect();
            assert_eq!(faces.len(), crate::bots::persona::ALL.len(), "two bots are the same person without {}", was.key);
            assert_ne!(r.of_bot(&format!("{} 2", p.name)).key, was.key);
        }
    }

    /// The words somebody might be known by in somebody else's story.
    const KNOWN_BY: &[(&str, &[&str])] = &[
        ("granite", &["brown coat"]),
        ("tourist", &["sandals", "sunburned"]),
        ("grandma", &["old lady"]),
        ("fish", &["waders", "two goldfish"]),
        ("rookie", &["boy with the gold", "One boy", "explaining poker"]),
        ("duchess", &["duchess"]),
        ("heiress", &["gold bag", "heavy bag"]),
        ("baron", &["mustache"]),
        ("diva", &["who never asked", "woman singing"]),
        ("admiral", &["rowboat"]),
        ("jeweler", &["jeweler"]),
        ("couturier", &["designer"]),
        ("gunslinger", &["gunslinger"]),
        ("don", &["the Don"]),
        ("bandit", &["bandit", "raccoon"]),
        ("cardsharp", &["best cheat", "sleeve"]),
        ("shark", &["Gary", "Shark"]),
        ("whale", &["large gentleman"]),
        ("count", &["came out blank"]),
        ("gargoyle", &["works on the roof"]),
        ("phantom", &["perfect tune", "floorboards"]),
        ("dragon", &["hatched", "Mama", "birthdays"]),
        ("smith", &["blacksmith"]),
        ("salamander", &["accountant"]),
        ("lamplighter", &["last lamp"]),
        ("android", &["face in gold", "once a face"]),
        ("hologram", &["a singer at Pyr"]),
        ("pilot", &["large machine"]),
        ("oracle", &["blindfold"]),
        ("gorgon", &["dark glasses"]),
        ("trickster", &["who was to blame"]),
        ("genie", &["genie", "teapot", "wishes"]),
        ("reaper", &["gentleman in black", "man in slippers"]),
    ];

    /// Blue, Dec 30: "when a character is removed, I want no evidence of them in Pyr Casino". Whoever's out, nobody else's story knows them; and every one of them is still a
    /// story, short and whole, whichever of those it speaks of are gone.
    #[test]
    fn nobody_tells_of_whoever_is_out() {
        let usual = Roster::default();
        let tellers: Vec<&'static Avatar> = usual.ever().iter().copied().chain(&avatars::DEALERS).collect();
        for (teller, of, says, instead) in TOLD {
            let who = tellers.iter().find(|a| a.key == *teller).unwrap_or_else(|| panic!("there's no {teller}"));
            assert_eq!(who.story.matches(says).count(), 1, "{teller}'s story doesn't say \u{201c}{says}\u{201d}");
            assert!(of.iter().all(|k| usual.playable(k).is_some() && k != teller), "{teller}: {of:?}");
            assert!(!who.story.contains(instead) && !instead.contains('\u{2014}'), "{teller}");
        }
        for (key, words) in KNOWN_BY {
            assert!(usual.playable(key).is_some(), "{key}");
            let r = without(&[key]);
            for a in tellers.iter().filter(|a| a.key != *key) {
                let told = r.story(a);
                for w in *words {
                    assert!(!told.contains(w), "{} is out, and {}'s story says \u{201c}{w}\u{201d}: {told}", key, a.name);
                }
            }
        }
        // (By their names, everybody.)
        for x in usual.ever() {
            let r = without(&[x.key]);
            let name = x.name.trim_start_matches("The ");
            for a in tellers.iter().filter(|a| a.key != x.key) {
                assert!(!r.story(a).contains(name), "{} is out, and {} tells of them", x.name, a.name);
                for w in [a.line, a.from, a.brought, a.plays] {
                    // ("The Fish", and a fish: who's a word by themselves isn't meant by every fish.)
                    assert!(!w.contains(x.name), "{}: {w}", a.name);
                }
            }
        }
        // Any of those a story speaks of gone, and any others with them.
        for a in &tellers {
            assert_eq!(usual.story(a), a.story);
            let of: BTreeSet<&str> = TOLD.iter().filter(|t| t.0 == a.key).flat_map(|t| t.1.iter().copied()).collect();
            let of: Vec<&str> = of.into_iter().collect();
            for some in 1u32..1 << of.len() {
                let out: Vec<&str> = of.iter().enumerate().filter(|(i, _)| some >> i & 1 == 1).map(|(_, k)| *k).collect();
                let told = without(&out).story(a).into_owned();
                let words = told.split_whitespace().count();
                assert!((25..=60).contains(&words) && told != a.story, "{} without {out:?}: {words} words: {told}", a.name);
                assert!(told.ends_with(['.', '?', '!']) && !told.contains("  ") && !told.contains(".."), "{told}");
            }
        }
    }

    /// Whoever's spoken of here is somebody who hosts it: the one the slot's page shows.
    #[test]
    fn a_slot_closes_with_its_host() {
        use crate::casino::show::MACHINES;
        let usual = Roster::default();
        assert!(MACHINES.iter().all(|m| !usual.closed(m.id)));
        for (machine, who) in HOSTS {
            assert!(MACHINES.iter().any(|m| m.id == machine), "{machine}");
            let r = without(&[who]);
            let closed: Vec<&str> = MACHINES.iter().map(|m| m.id).filter(|m| r.closed(m)).collect();
            assert_eq!(closed, [machine], "{who}");
            assert_eq!(hosts(who), Some(machine));
        }
        assert_eq!((hosts("fox"), without(&["fox"]).closed("fish")), (None, false));
    }
}
