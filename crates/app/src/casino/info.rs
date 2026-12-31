//! Every slot's Info panel, like a big casino site's game page: its Description (cover art,
//! what it pays back, how it plays and what it pays), the Game Statistics on this server
//! (everyone's spins in the last day, week, four weeks and all time; its biggest and luckiest
//! wins), Your Statistics, and its Challenges (the achievements it has to chase).

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::casino::{Game, reels as rr, slots as sv};
use pyr_poker::net::BigWin;

use super::reel_themes::{Humor, theme};
use super::{art, col, glow_text, pics, radial, vgrad_round};
use crate::app::PyrApp;
use crate::poker::cards::{chips_short, chips_text};
use super::lobby::{as_it_fits, fitted};
use crate::theme;

/// The panel's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoTab {
    Description,
    GameStats,
    Mine,
    Challenges,
}

/// Game Statistics' own tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StatsTab {
    #[default]
    Statistics,
    BigWins,
    LuckyWins,
}

/// A symbol in a paytable: its picture (a cell of a sheet, or Pyr Sevens' BAR, drawn), its
/// name, and what so many of it pay (the fewest first).
struct PayRow {
    sheet: String,
    cell: Option<usize>,
    drawn: Option<u8>,
    name: String,
    pays: Vec<String>,
}

/// A slot, as its Info panel tells it.
struct About {
    key: String,
    name: &'static str,
    cover: String,
    /// What it's called in the lobby (`floor::lettering`): its name stands on the cover in its own letters.
    art: String,
    /// Where the cover's cut from the picture (a fraction across).
    focus: f32,
    by: &'static str,
    tags: Vec<String>,
    paragraphs: Vec<String>,
    /// The paytable: what it's in (a heading), its rows, and the specials (picture, words).
    pays_head: String,
    pays: Vec<PayRow>,
    /// How many of one that's for: the most first.
    counts: &'static [&'static str],
    specials: Vec<(PayRow, String)>,
    challenges: Vec<&'static str>,
    accent: Color32,
}

const FIVES: &[&str] = &["5×", "4×", "3×"];

/// "99.00%" from hundredths of a percent.
pub fn percent_bp(bp: u32) -> String {
    format!("{}.{:02}%", bp / 100, bp % 100)
}

/// What a slot pays back, as its tag says it ("RTP: 99.00%").
pub fn rtp_tag(key: &str) -> Option<String> {
    pyr_poker::casino::slot_rtp_bp(key).map(|bp| format!("RTP: {}", percent_bp(bp)))
}

/// "a" or "an", by the word after it.
fn a(word: &str) -> String {
    let an = word.chars().next().is_some_and(|c| "aeiouAEIOU".contains(c));
    format!("{} {word}", if an { "an" } else { "a" })
}

/// A symbol's name without its "(wild)".
fn plain(name: &str) -> &str {
    name.trim_end_matches(" (wild)")
}

/// "×23.20" from ten-thousandths (or "×600" when it's whole).
fn times_tt(tt: u64) -> String {
    if tt % 10_000 == 0 { format!("×{}", tt / 10_000) } else { format!("×{}.{:02}", tt / 10_000, tt % 10_000 / 100) }
}

/// Where each machine's cover is cut from its picture (the middle unless said).
fn focus(id: &str) -> f32 {
    match id {
        "goldrush" => 0.3,
        "grind" => 0.42,
        _ => 0.5,
    }
}

/// What's a machine's own in what's said of the slots made anew.
struct Own {
    tags: [&'static str; 2],
    /// What there is to be earned here and nowhere else.
    earns: &'static [&'static str],
    how: Vec<String>,
    pays_head: &'static str,
    /// Its symbols that pay: what each is called, and what so many of them pay, the fewest first (hundredths of the bet).
    pays: Vec<(&'static str, Vec<u32>)>,
    /// How many that's for, the most first.
    counts: &'static [&'static str],
    /// And those that do something else.
    specials: Vec<(usize, &'static str, String)>,
}

fn zeus_own() -> Own {
    use pyr_poker::casino::show::zeus as z;
    const NAMES: [&str; z::KINDS] = ["His crown", "His helmet", "Medusa's shield", "The lyre", "The golden apple", "The wine", "The grapes", "The wreath", "The evil eye"];
    let of = |x100: u32| super::times(x100 as u64);
    let [polite, feet, crown] = z::RULES.seats;
    let seat = |s: (u32, u32, u32, u32), how: &str| format!("{how}: {} spins{}", s.0, if s.2 > 0 { format!(", {}× on the pile already", s.2) } else { ", the pile empty".into() });
    Own {
        tags: ["Pays anywhere", "Tumbles"],
        earns: &[],
        how: vec![
            "Six columns of five. Eight or more of a kind pay, wherever they lie. They burst, what's over them falls, more comes in, and it goes on for as long as that wins again.".into(),
            format!("Every burst makes Zeus angrier. The angrier he is, the more lightning he throws, and whatever it hits becomes a multiplier, from {}× to {}×. When the spin's over, all of them together multiply everything it won. At his angriest he loses it: he blasts the whole board, and all of it falls anew.", z::VALUES[0], chips_text(z::VALUES[z::VALUES.len() - 1] as u64)),
            format!("Four of his thrones and you're in his seat. How your goat sits there is up to you. {}. {}. {}. Every multiplier goes on the pile, the pile multiplies every win, and it only ever grows. Each way is worth the same.", seat(polite, "Politely"), seat(feet, "Feet up"), seat(crown, "Wearing his crown")),
            format!("Zeus remembers every throne that came up short, and once there are {}, the seat's yours. Each bet has a count of its own, and so does each way to spin.", z::RULES.grudge),
        ],
        pays_head: "So many of a kind, anywhere, pay times the bet",
        pays: (0..z::KINDS).map(|i| (NAMES[i], z::PAYS[i].to_vec())).collect(),
        counts: &["12+", "10", "8"],
        specials: vec![
            (z::THRONE as usize, "His throne", format!("Four, five or six anywhere put you in his seat, and pay {}, {} or {} times the bet.", of(z::THRONES_PAY[0]), of(z::THRONES_PAY[1]), of(z::THRONES_PAY[2]))),
            (10, "His lightning", "What a bolt hits becomes a multiplier: blue, purple, red and gold, from small to huge.".into()),
        ],
    }
}

fn candy_own() -> Own {
    use pyr_poker::casino::show::candy as c;
    const NAMES: [&str; c::KINDS] = ["The ruby", "The heart", "The star", "The bear", "The swirl", "The beans", "The orange slice"];
    let ladder: Vec<String> = c::LADDER.iter().filter(|x| **x > 0).map(|x| format!("{x}×")).collect();
    let (full, tiles, how) = c::RULES.jar;
    let hot = c::tiles_hot(&c::RULES, 3);
    let way = |w: usize, name: &str| {
        let (spins, _, how) = c::RULES.ways[w];
        format!("{name}: {spins} spins, about {} tiles {}", hot[w], if c::times(how) > 0 { format!("at {}× already", c::times(how)) } else { "cracked already".into() })
    };
    Own {
        tags: ["Clusters", "Hot ground"],
        earns: &[],
        how: vec![
            "Seven columns of seven. Five or more of a kind that touch burst, what's over them falls, more comes in, and it goes on for as long as that wins again.".into(),
            format!("The ground remembers. Where something bursts, the tile under it cracks. Where something bursts on a cracked tile it's worth {} from then on, then {} and at last {}. What bursts pays times all the tiles under it, added up. And a tile that gets to {}× quakes, and cracks the four beside it.", ladder[0], ladder[1..ladder.len() - 1].join(", "), ladder[ladder.len() - 1], c::times(c::QUAKES)),
            format!("Every sweet that bursts drops into the jar, and stays there. At {full} it tips over, and the next spin begins with {tiles} tiles at {}×. Each bet has a jar of its own, and so does each way to spin.", c::times(how)),
            format!("Three gumball machines open the mine. Down there the ground stays hot from the first spin to the last. How you go down is up to you. {}. {}. {}. Each way is worth the same.", way(0, "Take the stairs"), way(1, "Take the cart"), way(2, "Jump")),
            "Now and then a dry spin costs the miner his patience: he hits the ground, and makes a win of it. He always does on the last spin down there, if it needs him.".into(),
        ],
        pays_head: "So many of a kind that touch pay times the bet",
        pays: (0..c::KINDS).map(|i| (NAMES[i], vec![c::PAYS[i][0], c::PAYS[i][5], c::PAYS[i][10]])).collect(),
        counts: &["15+", "10", "5"],
        specials: vec![
            (c::MACHINE as usize, "The gumball machine", format!("Three anywhere open the mine, and every one more makes its ground hotter. Three down there are {} spins more.", c::RULES.again)),
            (10, "Hot ground", "What it's worth is on the tile, and it multiplies whatever bursts there.".into()),
        ],
    }
}

fn mole_own() -> Own {
    use pyr_poker::casino::show::mole as m;
    let of = |x100: u32| super::times(x100 as u64);
    const CHESTS: [&str; m::KINDS] = ["A wooden chest", "An iron chest", "A golden chest", "A diamond chest"];
    let blows = |t: u8| m::BLOWS[t as usize];
    Own {
        tags: ["Digging", "Stays dug"],
        earns: &[],
        how: vec![
            format!("Six shafts, four blocks deep, and a chest at the bottom of each. What falls through the hatches digs in the shaft it falls in: a spade {} blow, a pick {}, the big hammer {}. Every block of ore that breaks pays, and what's under the last one is yours.", blows(m::SPADE), blows(m::PICK), blows(m::HAMMER)),
            format!("What's dug stays dug, from one spin to the next and from one day to the next. When a chest is open its shaft goes on down, with four new blocks and another chest. Each bet has ground of its own, and so does each way to spin. Dynamite is worth {} blows, where it falls and on both sides of it. The drill goes straight down through all of them.", blows(m::TNT)),
            "When the canary sings there's something in it, every single time.".into(),
            format!("Three lamps bring the lift. Down there you have {} spins, and every chest you open gives you them back and makes everything worth one time more, for as long as you go on finding them. Which gallery is up to you: the near one has chests by the dozen, the far one almost pure gold. Each is worth the same.", m::RULES.lives),
        ],
        pays_head: "What's in a chest, in times the bet: the least, the middle and the most",
        pays: (0..m::KINDS).map(|k| {
            let p = m::RULES.prizes[k];
            (CHESTS[k], vec![p[0].0, p[p.len() / 2].0, p[p.len() - 1].0])
        }).collect(),
        counts: &["Most", "Middle", "Least"],
        specials: vec![
            (m::LAMP as usize, "The lamp", "Three anywhere bring the lift, and every one more makes all of it worth more from the start.".into()),
            (m::TNT as usize, "Dynamite", "It goes off once everything's stopped digging, and takes what's beside it too.".into()),
            (m::DRILL as usize, "The drill", "Straight down, through whatever's in the way.".into()),
            (7, "Ore", format!("The deeper the block, the more it pays: up to {} times the bet for one.", of(m::BLOCK[m::BLOCK.len() - 1].1))),
        ],
    }
}

fn fish_own() -> Own {
    use pyr_poker::casino::show::fish as f;
    const NAMES: [&str; f::KINDS] = ["The lobster", "The oyster", "The crab", "The glass float", "The chips", "The lemon", "The ketchup", "The mushy peas"];
    let sizes: Vec<String> = f::SIZES.iter().skip(1).map(|(n, x)| format!("{x} times over from {n} fish on")).collect();
    let [long, breeze, big] = f::RULES.spins;
    Own {
        tags: ["1,024 ways", "Gary grows"],
        earns: &[],
        how: vec![
            "Five reels of four. Three or more of a kind on reels side by side from the left pay, for every way they lie.".into(),
            "Fish swim in with a price on their side, and only Gary can cash them in. When Gary the Shark comes up he eats every fish there is, wherever it is, and pays what they were worth.".into(),
            format!("And he grows by what he eats. He pays {}. He stays as big as he is from one spin to the next and from one day to the next, till he's had one meal at his biggest: then he sleeps it off, and is small again. Each bet has a Gary of its own, and so does each way to spin.", sizes.join(", ")),
            format!("Three parcels and the tide goes out. Fish that land stay where they are, and there are more of them with every spin, till he comes and eats the lot. Every meal down there makes him bigger, up to {} times over, and on the last spin he always comes. How long the tide stays out is up to you: {long} spins of small fry, {breeze} of some of everything, or {big} of tuna and koi. Each is worth the same.", f::TIDE[f::TIDE.len() - 1]),
        ],
        pays_head: "So many reels side by side pay times the bet, for every way",
        pays: (0..f::KINDS).map(|i| (NAMES[i], f::PAYS[i].to_vec())).collect(),
        counts: FIVES,
        specials: vec![
            (f::GARY as usize, "Gary", "He goes for anything that pays, and eats every fish there is.".into()),
            (f::PARCEL as usize, "The parcel", format!("Three put the tide out. Four pay {} the bet as well, and five {}. Three out there are {} spins more.", super::times(f::RULES.parcels[0] as u64), super::times(f::RULES.parcels[1] as u64), f::RULES.again)),
            (15, "The golden koi", format!("The rarest of them, with up to {} times the bet on its side.", chips_text(f::RULES.prices.iter().flat_map(|p| p.iter()).map(|p| p.0).max().unwrap_or(0) as u64 / 100))),
        ],
    }
}

fn ronin_own() -> Own {
    use pyr_poker::casino::show::ronin as r;
    const NAMES: [&str; r::KINDS] = ["The katanas", "The dragon", "The oni", "The throwing star", "The coin", "The fan", "The sake", "The ramen", "The lantern"];
    let most = |hall: usize| r::RULES.blades[hall].iter().map(|b| b.0).max().unwrap_or(1);
    let hall = |w: usize, name: &str| format!("{name}: {} rounds, blades of up to {}×", r::RULES.rounds[w], most(1 + w));
    Own {
        tags: ["19 lines", "Duels"],
        earns: &[],
        how: vec![
            "Five reels of five and nineteen lines, from the left. The blossom goes for anything.".into(),
            format!("Where fists land there's a duel: the Ronin and a stranger, each with a number on his blade, up to {}×. It's fifty-fifty who's left standing. The whole reel goes wild with the winner's number on it, and every line through it pays that many times over. Go through two of them, and their numbers are added up. They only fight when there's something to fight for: where a line pays by it.", most(0)),
            format!("The Ronin gets sharper with every duel he wins in a row: his number is worth twice as much after one, three times as much after two, and so on up to {}×. It's kept from one spin to the next and from one day to the next, till he loses one. Each bet has a Ronin of its own, and so does each way to spin.", r::STREAK),
            format!("Three gates open the dojo. In there whoever wins a reel holds it for {} rounds, and now and then somebody dares him: whoever wins that, his number goes on top, and the reel is his for as long again. Which hall you go into is up to you. {}. {}. {}. Each is worth the same.", r::HOLDS, hall(0, "The bamboo hall"), hall(1, "The lantern hall"), hall(2, "The thunder hall")),
        ],
        pays_head: "So many of a kind on a line, from the left, pay times the bet",
        pays: (0..r::KINDS).map(|i| (NAMES[i], r::PAYS[i].to_vec())).collect(),
        counts: FIVES,
        specials: vec![
            (r::FISTS as usize, "The fists", "A duel for the whole reel.".into()),
            (r::BLOSSOM as usize, "The blossom", "It goes for anything but fists and gates.".into()),
            (r::GATE as usize, "The gate", format!("Three open the dojo. Four pay {} the bet as well, and five {}. Two in there are {} rounds more.", super::times(r::RULES.gates[0] as u64), super::times(r::RULES.gates[1] as u64), r::RULES.again)),
        ],
    }
}

fn lives_own() -> Own {
    use pyr_poker::casino::show::lives as l;
    const NAMES: [&str; l::KINDS] = ["The golden cat", "The mask", "The black cat", "The winged sun", "The harp", "The scarab", "The jar", "The lotus", "The ankh"];
    let [milk, nap, bowl] = l::RULES.lives[0];
    Own {
        tags: ["10 lines", "Nine lives"],
        earns: &[],
        how: vec![
            "Five reels of three and ten lines, from the left. The book goes for anything.".into(),
            format!("The cat has {} lives, and a dry spin costs her one. When the last of them is gone she's had enough: she picks something out, puts her paw on three reels or more, and they're full of it, on every line at once. Then she has all nine again. What she has left is kept from one spin to the next and from one day to the next. Each bet has a cat of its own, and so does each way to spin.", l::LIVES),
            format!("Three books open the tomb. Something is chosen in there, and wherever it lands on three reels or more it fills them from top to bottom and pays on all ten lines, wherever those reels are. You spin for as long as she has lives, and only a dry spin costs one. How it goes is up to you: {milk} lives and something small, {nap} lives and it could be anything, or {bowl} lives and one of the best. Each is worth the same."),
        ],
        pays_head: "So many of a kind on a line, from the left, pay times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], l::PAYS[i].to_vec())).collect(),
        counts: FIVES,
        specials: vec![(l::BOOK as usize, "The book", format!("It goes for anything, and three open the tomb. Four pay {} the bet as well, and five {}. Three more in there are {} lives more, and something else is chosen too.", super::times(l::RULES.books[0] as u64), super::times(l::RULES.books[1] as u64), l::RULES.again))],
    }
}

fn frost_own() -> Own {
    use pyr_poker::casino::show::frost as f;
    const NAMES: [&str; f::KINDS] = ["The golden ship", "The axe", "The raven", "The wolf", "The helmet", "The shield", "The horn", "The mittens", "The mead"];
    let night = |w: usize, name: &str| format!("{name}: {} spins, and crystals freeze {}", f::RULES.spins[w], ["as they are", "twice as big", "three times as big"][f::RULES.sizes[w] as usize - 1]);
    Own {
        tags: ["10 lines", "Frozen wilds"],
        earns: &[],
        how: vec![
            "Five reels of four and ten lines, from the left. The ice crystal goes for anything.".into(),
            format!("Where a crystal lands it freezes. It stays there for {} spins more, whatever goes by behind it, and then it thaws: the small ones on its ice say how many it has yet. Every time a line pays by it, it gets bigger, up to {}×, and a line through it pays that many times over. Go through two of them, and they're added up. What's frozen is kept from one spin to the next and from one day to the next. Each bet has ice of its own, and so does each way to spin.", f::HOLDS, f::BIGGEST[0]),
            format!("With one frozen on every reel there's a bridge, and Frostbeard walks over it into the great winter. Ice is for keeps there, and crystals grow up to {}×. What he takes with him is up to you. {}. {}. {}. Each is worth the same. A bridge out there holds: it's {} spins longer then, and every crystal's one bigger.", f::BIGGEST[1], night(0, "The mead"), night(1, "The old wolf"), night(2, "The golden ship"), f::RULES.again),
        ],
        pays_head: "So many of a kind on a line, from the left, pay times the bet",
        pays: (0..f::KINDS).map(|i| (NAMES[i], f::PAYS[i].to_vec())).collect(),
        counts: FIVES,
        specials: vec![(f::CRYSTAL as usize, "The ice crystal", format!("It goes for anything, one to a reel, and it freezes. Crystals alone on a line pay as ships do. In a cold snap ({} the bet) they freeze more often.", super::times(f::PLAYS[1].price)))],
    }
}

fn light_own() -> Own {
    use pyr_poker::casino::show::light as l;
    const NAMES: [&str; l::KINDS] = ["The sword", "The crown", "The raven", "The key", "The lantern", "The chalice", "The stone"];
    let way = |w: usize, name: &str| {
        let (spins, up) = l::RULES.ways[w];
        format!("{name}: {spins} spins, and its numbers begin at {}× to {}×", l::times(up), l::times(up + 2))
    };
    Own {
        tags: ["Clusters", "Stays lit"],
        earns: &[],
        how: vec![
            "Five columns of five, and a candle in every niche. Five or more of a kind that touch pay, what's over them falls, more comes in, and it goes on for as long as that wins again.".into(),
            format!("A dry spin lights a candle, and one that's burning already burns higher. Whatever pays over lit candles pays that many times more: once more for a small one, twice for a tall one, {} times for one that blazes, all added up. Then they go out, and the hall's a bit darker. What's lit stays lit from one spin to the next and from one day to the next. Each bet has a hall of its own, and so does each way to spin.", l::BLAZES),
            "Now and then the little flame gets out of its lantern, and lights three, four or five in one run. And the more of the hall is lit, the likelier it is that a dry spin sets off a wildfire, which lights all the rest at once.".into(),
            format!("With all {} lit the long night begins. Every niche has a number there, by how high its candle burned. A win's worth the highest number under it times over, every number under it doubles, up to {}×, and they only ever go up. A dry spin doubles {} of them all the same. The night's last spin always wins: if the reels come up dry, day breaks, and all the light falls on is the same, round the highest number there is. What the Lamplighter carries through it is up to you. {}. {}. {}. Each is worth the same.", l::CELLS, l::times(l::HOTTEST), ["zero", "one", "two", "three", "four"][l::RULES.flares.min(4) as usize], way(0, "The candelabra"), way(1, "The torch"), way(2, "The match")),
        ],
        pays_head: "So many of a kind that touch pay times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], vec![l::PAYS[i][0], l::PAYS[i][4], l::PAYS[i][8]])).collect(),
        counts: &["13+", "9", "5"],
        specials: vec![
            (9, "A small candle", "One time more for whatever pays over it.".into()),
            (10, "A tall candle", "Two times more.".into()),
            (11, "One that blazes", "Three times more: as high as they get.".into()),
            (7, "Storm glass", format!("For {} the bet there's glass round every candle: a win burns them down just one step. The long night comes round far sooner, and is worth a tenth less.", super::times(l::PLAYS[1].price))),
        ],
    }
}

fn double_own() -> Own {
    use pyr_poker::casino::show::double as l;
    const NAMES: [&str; l::KINDS] = ["The cat", "The moon", "The pumpkin", "The bones", "The toadstool", "The frog", "The crystals", "The bat"];
    let way = |w: usize, name: &str| {
        let (spins, [plain, hot]) = l::RULES.ways[w];
        format!("{name}: {spins} spins, and her number begins at about {} ({} if it's boiling)", (plain + 500) / 1_000, (hot + 500) / 1_000)
    };
    Own {
        tags: ["Every way pays", "Jars that stay"],
        earns: &[],
        how: vec![
            "Five reels of three. The same thing on three reels or more, side by side from the left, pays for every way there is through them. What wins bursts, what's over it falls, more comes in, and it goes on for as long as that wins again.".into(),
            "The number on the cauldron multiplies everything. It begins at 1 with every spin, and each burst adds one to it.".into(),
            format!("The toadstools, frogs, crystals and bats that burst drop into a jar each. {} fill one, and what's in there stays: from one spin to the next, and from one day to the next. Each bet has jars of its own, and so does each way to spin.", l::RULES.jar[0]),
            "A full jar is a potion. Once the wins have stopped she pours it into the cauldron: her number doubles, and something always comes of it. The red one doubles it twice, and blows everything off the reels to come down anew. The green one makes twins of three reels or more. The blue one turns some of the small things into one and the same better one. The purple one lets bats out, and where they land there's a hat, which goes for anything.".into(),
            format!("Three cauldrons on the reels are midnight. The jars are small ones there, {} to fill one, and her number stays from spin to spin. Three cauldrons in a spin there are {} spins more, and the last spin always ends in a potion, whatever's in the jars. How you begin it is up to you. {}. {}. {}. Each is worth the same. Four cauldrons pay {} times the bet besides, and five of them {}.", l::RULES.jar[2], l::RULES.again, way(0, "Stir it slowly"), way(1, "By the book"), way(2, "All at once"), l::RULES.four[0], l::RULES.four[1]),
        ],
        pays_head: "Each way through so many reels pays times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], l::PAYS[i].to_vec())).collect(),
        counts: &["5", "4", "3"],
        specials: vec![
            (l::HAT as usize, "The hat", "Goes for any of them. It comes from the second reel on.".into()),
            (l::POT as usize, "The cauldron", "Three of them, wherever they are, and it's midnight.".into()),
            (10, "A potion", "Her number doubles, and something always comes of it.".into()),
            (15, "A pinch more", format!("For {} the bet, all that goes in the jars counts twice. ({} fill a jar, then.)", super::times(l::PLAYS[1].price), l::RULES.jar[1])),
        ],
    }
}

fn moon_own() -> Own {
    use pyr_poker::casino::show::moon as l;
    const NAMES: [&str; l::KINDS] = ["The goldfish", "The helmet", "The saucer", "The star", "The rover", "The ray gun", "The telescope", "The satellite"];
    let aboard = |least: bool| l::RULES.aboard.iter().map(|x| x.0 as u64).reduce(|a, b| if least { a.min(b) } else { a.max(b) }).unwrap_or(0) / 100;
    let comet = l::RULES.comet.iter().map(|x| x.0).max().unwrap_or(1);
    Own {
        tags: ["20 lines", "Land or fly on"],
        earns: &[],
        how: vec![
            "Five reels of three and twenty lines, from the left. The golden rocket goes for anything.".into(),
            "A golden rocket in a win lifts off once the win's paid, with as much again aboard (your bet at the least). From there it's up to you, at every planet. Land, and it's yours. Fly to the next one and it doubles, one time in two. Or go straight on to the one after that, for five times as much, one time in five.".into(),
            "Each way on is worth exactly what it's flown with: the flight itself is free. What the reels paid is safe, only what's aboard is at stake, and the goldfish always makes it home. There are eight stops, and at the last one, the Sun, it lands by itself.".into(),
            format!("A golden rocket that stays behind leaves its fuel to the red one on its pad. At {} the tank's full, and the red one goes up by itself with {} to {} times your bet aboard. The fuel stays where it is, from one spin to the next and from one day to the next. Each bet has a tank of its own, and so does each way to spin.", l::RULES.tank, aboard(true), aboard(false)),
            format!("Three moons are zero gravity: everything lets go, and what floats in stays there with its price on it. You have {} spins, and whenever something floats in it's {} again. A row or a column that's full counts twice, and a full sky doubles all of it. At the end there's always a comet, and it makes one of them worth up to {comet} times as much. How far out you go is up to you: close to home plenty floats by, and at the far edge there's hardly anything, but it can be huge.", l::SPINS, l::SPINS),
        ],
        pays_head: "So many of a kind on a line, from the left, pay times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], l::PAYS[i].to_vec())).collect(),
        counts: FIVES,
        specials: vec![
            (l::ROCKET as usize, "The golden rocket", "Goes for any of them, and lifts off if it wins. It comes from the second reel on. In zero gravity it's worth all the rest together.".into()),
            (l::MOON as usize, "The moon", format!("Three of them are zero gravity. Four pay {} the bet as well, and five {}.", super::times(l::RULES.four[0] as u64 * 100), super::times(l::RULES.four[1] as u64 * 100))),
            (10, "The red rocket", "It goes up by itself when its tank's full, and always with plenty aboard.".into()),
            (12, "The comet", "It comes at the end of every zero gravity, whatever happened before.".into()),
        ],
    }
}

fn high_own() -> Own {
    use pyr_poker::casino::show::high as l;
    const NAMES: [&str; l::KINDS] = ["The tiara", "The violin", "The mask", "The opera glasses", "The fan", "The perfume", "The champagne", "The tickets"];
    let aria = |a: &l::Aria| format!("{} is {} spins, from {} on (×{}).", a.name, a.spins, l::NOTES[a.note as usize], l::times(a.note));
    Own {
        tags: ["Up to 15,625 ways", "Tumbles"],
        earns: &[],
        how: vec![
            "Six reels, each behind a curtain of its own that lets two to five of its places be seen. The same thing on the first three reels or more pays, wherever on them it lies, once for every way through them: two on each of three reels are eight ways. What's won bursts, the rest falls, and more comes in.".into(),
            format!("Every win is sung a note higher than the last. The first is Do, and pays what it says. The next is Re, and pays twice that, and so on up to the high C, which pays {} times. With every note the curtains go up by a place too, so there are more and more ways to win again.", l::times(l::HIGH_C)),
            format!("The champagne glasses each have a note engraved. When she gets to it the glass breaks, and it and whatever its shards hit turn to crystal, which goes for anything. Every glass broken lights one of her {} lamps, and those stay lit, from one spin to the next and from one day to the next. With all of them lit she sings an encore, from {} on, and it always wins. Each bet has lamps of its own, and so does each way to spin.", l::RULES.lamps, l::NOTES[l::RULES.encore as usize]),
            format!("Three roses are the Gala. There her note stays up between the spins, all the way up to ×{}, every rose that's thrown is one spin more, and in the last one the chandelier comes down in crystal. Which aria she sings is up to you. {} Each is worth the same.", l::times(l::TOP_C), l::ARIAS.iter().map(aria).collect::<Vec<_>>().join(" ")),
        ],
        pays_head: "On so many reels in a row, from the first, for every way: times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], l::PAYS[i].to_vec())).collect(),
        counts: &["6 reels", "5", "4", "3"],
        specials: vec![
            (10, "A champagne glass", "Breaks when she gets to its note, and the higher that is, the more its shards hit. Now and then, after a dry spin, she sings to one that's still standing.".into()),
            (l::CRYSTAL as usize, "Crystal", "Goes for any of them. It comes from the second reel on.".into()),
            (l::ROSE as usize, "The rose", "Three are the Gala, and every one beyond the third makes the aria longer from the start.".into()),
            (12, "Her lamps", format!("{} of them, kept for you. All lit, they're an encore.", l::RULES.lamps)),
        ],
    }
}

fn grind_own() -> Own {
    use pyr_poker::casino::show::grind as l;
    const NAMES: [&str; l::GOLDEN as usize] = ["The espresso", "The cup to go", "The red mug", "The latte", "The iced coffee", "The moka pot", "The carafe", "The espresso machine", "The coffee truck", "The golden mug"];
    let r = &l::RULES;
    let way = |i: usize, how: &str| format!("{how} ({} to start with, then {} a spin)", r.ways[i].0, r.ways[i].1);
    Own {
        tags: ["Merge the cups", "The desk stays"],
        earns: &[],
        how: vec![
            format!("A desk with room for {} cups. Every spin brings one to four more, each to an empty place. (An empty desk gets {}.) Two of a kind that touch, side by side or one over the other, become one, a size bigger, and making it pays. Three at once pay double, four three times. If what's been made touches one of its own kind, it goes on.", l::CELLS, r.first),
            "What's on the desk stays there, from one spin to the next and from one day to the next. Once the desk is full it's payday: every cup on the desk pays, and it's cleared. Each bet has a desk of its own, and so does each way to spin.".into(),
            "A thermos fills every cup it touches up to the next size. And now and then his mother calls. She thinks he works in an office, so he tidies the desk first, and then all that's of a kind stands together.".into(),
            format!(
                "Five paydays are a week, and Friday night is overtime. There the hour on the clock multiplies everything, and every spin is half an hour, so what's made late is worth far more than what's made early. It goes on for as long as there's room on the desk. When it's full his mother calls one last time, and what comes of that, and every cup that's left, is paid by the hour too. How he takes his coffee is up to you: {}, {} or {}. The fewer the cups, the longer the night, and the more, the later it is when he starts. Each is worth the same.",
                way(0, "by the cup"),
                way(1, "by the pot"),
                way(2, "by the bucket")
            ),
        ],
        pays_head: "What each of them pays, times the bet",
        pays: (0..l::GOLDEN as usize).map(|i| (NAMES[i], vec![r.stands.get(i).copied().unwrap_or(0), if i == 0 { 0 } else { r.made[i - 1] }])).collect(),
        counts: &["When it's made", "On payday"],
        specials: vec![
            (l::THERMOS as usize - 1, "The thermos", "It only comes where there's something to fill. Only a coffee truck is too big for it: that takes another truck.".into()),
            (l::GOLDEN as usize - 1, "World's best son", format!("Two coffee trucks make the golden mug. It pays {}, and it goes straight home to his mother.", super::times(r.made[l::GOLDEN as usize - 2] as u64))),
            (11, "Overtime", "Five paydays, or right away for its price. The hour on the clock multiplies everything.".into()),
            (12, "All-nighter", "Friday night with bigger cups, and the clock runs twice as fast: every spin is a whole hour.".into()),
        ],
    }
}

fn sticky_own() -> Own {
    use pyr_poker::casino::show::sticky as l;
    const NAMES: [&str; l::KINDS] = ["The silver teapot", "The pocket watch", "The pearls", "The emerald", "The ruby", "The gold bars", "The diamond", "The crown"];
    const MANY: [u32; 5] = [3, 5, 8, 12, l::BOXES as u32];
    let r = &l::RULES;
    let way = |i: usize, what: &str| format!("{what} are {} spins, with {} of them his from the start", r.ways[i].spins, r.ways[i].first[0]);
    Own {
        tags: ["Respins", "The sack stays"],
        earns: &[],
        how: vec![
            format!("A wall of {} deposit boxes. Every spin, some of their doors spring open. Three alike or more, wherever they are, and he grabs them. They stick, every other door shuts and opens again, and that goes on for as long as it brings him one more. Then he's paid for how many he has.", l::BOXES),
            // (The soup's Grandma Aces', while she's in the cast.)
            format!(
                "The raccoon goes for anything, and each one he has makes the lot worth once more: twice with one, three times with two. And with a bowl of {} in one of the boxes, he has another go when he comes up empty.",
                if crate::poker::cast::here().is_out("grandma") { "hot soup" } else { "the old lady's soup" }
            ),
            format!("All he's grabbed goes in the sack, and it stays there, from one spin to the next and from one day to the next. (Each bet has a sack of its own, and so does each way to spin.) At {} it tears, in that same spin, and {} or {} of a kind pour out into the boxes. They're his to begin with.", r.sack, r.tear / 1_000, r.tear / 1_000 + 1),
            format!(
                "Three keys are the heist, and what he's after is yours to say. {}, {}, and {}. What he grabs stays stuck till morning, and every spin pays for all of it. A key is a spin more. Once the whole wall's his, everything behind the next one is worth twice as much, then three times, and so on. All three are worth the same over a long run: what's different is how wild they are.",
                way(0, "The silver teapots"),
                way(1, "the rubies"),
                way(2, "the crowns")
            ),
        ],
        pays_head: "For so many of them, wherever they are: times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], MANY.iter().map(|n| l::worth(r, i as u8 + 1, *n) as u32).collect())).collect(),
        counts: &["20", "12", "8", "5", "3"],
        specials: vec![
            (l::RACCOON as usize - 1, "The raccoon", "Goes for anything, and makes all of it worth once more. That raccoon is with him.".into()),
            (l::SOUP as usize - 1, "The soup", "Another go, when he's come up empty. She's watching, so he finishes the bowl.".into()),
            (l::KEY as usize - 1, "The key", "Three of them are the heist, and each one beyond that makes the night a spin longer.".into()),
            (15, "A full sack", format!("Right away for its price: {} or {} of a kind, there from the start.", r.tear / 1_000, r.tear / 1_000 + 1)),
            (14, "The big heist", format!("More behind the doors, more of it his from the start, and {} raccoons with it.", r.gang)),
        ],
    }
}

fn asgard_own() -> Own {
    use pyr_poker::casino::show::asgard as l;
    const NAMES: [&str; l::KINDS] = ["The winged helm", "The ravens", "The wolf", "The golden apple", "The longship", "The shield", "The axe", "The tankard"];
    let r = &l::RULES;
    let [mini, major, grand] = l::GATES.map(|g| format!("{}×", chips_text((l::WORTH[g] + 50) / 100)));
    let [thor, loki, freya] = [0, 1, 2].map(|g| l::FEASTS[g].spins);
    Own {
        tags: ["4,096 ways and up", "3 jackpots"],
        earns: &[],
        how: vec![
            "Six reels, four places on each. The same symbol on three reels or more in a row, from the first, pays wherever on them it lands, once for every way through. With one symbol in every place that's 4,096 ways. Many places hold two, and every one of those adds more: 262,144 with two in all of them, and Thor can take it past that. The band over the reels counts them.".into(),
            "You choose which god fights for you: press a shield before any spin, it's free. Thor strikes reels that have won and doubles what's on them, about one spin in eight. Loki has the first reels spin in step, copies of one another, about one in ten. Freya turns whole reels wild: only one in forty, and that can be enormous. In the long run all three are worth the same, so pick the way you like to win.".into(),
            format!("Now and then a stone lies on a symbol, and goes into its god's shield: {} to each. They stay there from spin to spin and from day to day, whoever you call. (Each bet has shields of its own.) {} in 10 are the color of the god who's fighting, so you can steer which shield fills next. A stone for a shield that's full already pays {} instead.", l::STONES, r.own / 10, super::times(r.spare)),
            format!("With all {} set the golden bridge stands, in that very spin, and the Mini is yours at the foot of it. Take it, or walk on. Every step has three shields: two hold, one breaks, and which one breaks is pure luck, whichever you choose. The Major is halfway, the Grand at the far end. A fall pays {}.", l::STONES * 3, super::times(l::FALL)),
            format!("The jackpots start at {mini}, {major} and {grand}, and grow with every spin anybody here makes at your bet, until somebody takes them. A bigger one has what the smaller ones have grown by in it. While they're still where they start, taking it and walking on are worth the same at every step. As they grow, that changes: what's in your hand is certain, and the walk from one jackpot to the next comes off about once in eleven. So walk on when the next one has grown by more than eleven times as much as the one you're holding."),
            format!("Three horns are the feast in Valhalla, and you choose whose. Thor's is {thor} spins: the reels he splits stay split. Loki's is {loki}: reels in step stay in step, and more join them. Freya's is {freya}: one whole reel is wild from the start, and her trees spread. Every horn there is one more spin, the last spin always wins, and all three are worth the same."),
        ],
        pays_head: "On so many reels in a row, for every way through: times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], l::PAYS[i].to_vec())).collect(),
        counts: &["6 reels", "5", "4", "3"],
        specials: vec![
            (l::TREE as usize, "The World Tree", "Wild: it stands in for any of them. It comes from the second reel on.".into()),
            (l::HORN as usize, "The horn", "Three start the feast. Every one beyond the third makes it longer.".into()),
            (11, "A stone", "Red is Thor's, green is Loki's, blue is Freya's. All fifteen raise the golden bridge.".into()),
            (14, "Two in one place", "They count twice. At the golden feast, which can only be bought, far more places hold two.".into()),
        ],
    }
}

fn garden_own() -> Own {
    use pyr_poker::casino::show::garden as l;
    const NAMES: [&str; l::KINDS] = ["The hedgehog", "The robin", "The bee", "The snail", "The acorn", "The toadstool", "The clover", "The blueberries"];
    const MANY: [u32; 5] = [3, 6, 9, 15, l::MOST_OF as u32];
    let r = &l::RULES;
    let [one, two, three] = [0, 1, 2].map(|i| r.ways[i].spins[0]);
    let [grey, mossy, golden] = [l::GREY, l::MOSSY, l::GOLDEN];
    Own {
        tags: ["Any three reels", "The wall stays"],
        earns: &[],
        how: vec![
            "Five reels, three places on each. Anything that's on three reels side by side pays, wherever it begins, and it's paid for how many of it there are: the more, the better. Several things can pay at once.".into(),
            format!("A daisy is one more of whatever's around it, a double daisy two. And a garden of flowers alone pays by itself: {}, and twice as much every time it happens again in the same spin.", super::times(r.bloom)),
            format!("Now and then an old stone comes, as tall as its reel, and counts as three of anything. It wakes, he stamps, and it takes a step to the left, for free. Where it stood daisies come up, and they stay: {grey} for a gray stone, {mossy} for a mossy one, {golden} for a golden one. Everything else grows anew and pays again, step by step, until the stone is home."),
            format!("Home is the old wall beside the reels, and it stays there, from one spin to the next and from one day to the next. (Each bet has a wall of its own, and so does each way to spin.) With {} in it, it's spring. A golden stone fills every place that's left, all by itself.", l::WALL),
            format!("In spring they come out to play, and who comes is up to you: one stone for {one} spins, two for {two}, or three for {three}. They walk up and down the beds, and every bed they leave has a daisy more. A sun is one more spin. Each way is worth the same; three in a row is the wildest."),
            "On a dry spin he sometimes waters the garden himself: a daisy on three reels or more, side by side. That always pays.".into(),
        ],
        pays_head: "For so many of them, on reels side by side: times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], MANY.iter().map(|n| l::worth(r, i as u8, *n) as u32).collect())).collect(),
        counts: &["26 or more", "15", "9", "6", "3"],
        specials: vec![
            (11, "An old stone", "Three of anything. It walks home, and leaves daisies on the way.".into()),
            (l::DAISY as usize, "The daisy", "One more of whatever's around it. It stays till the stones are home.".into()),
            (l::DOUBLE as usize, "The double daisy", "Two more. That's what one turns into where a bed's already full of them.".into()),
            (l::SUN as usize, "The sun", "Only in spring: one more spin.".into()),
            (12, "After the rain", "A daisy or two are up before every spin.".into()),
            (14, "Full bloom", "Spring, with every daisy a double one. It can only be bought.".into()),
        ],
    }
}

fn ember_own() -> Own {
    use pyr_poker::casino::show::ember as l;
    const NAMES: [&str; l::KINDS] = ["The bellows", "The abacus", "The ledger", "The kettle", "The teacup", "The sock", "The marshmallows"];
    let r = &l::RULES;
    let [hatchling, toddler, schoolboy] = &r.ways;
    Own {
        tags: ["He counts to nine", "Embers are wild"],
        earns: &[],
        how: vec![
            "Six reels, five places on each. Three of a kind or more side by side pay, wherever in their row they begin. An ember goes for anything.".into(),
            "The poker chips have numbers on them, one to nine, and he's learning to count. When the next number he needs turns up, he counts it and spits that many embers: one for a one, five for a five, nine for a nine. The embers stay, everything else falls again for free, and so it goes on for as long as he finds the next number.".into(),
            "How far he's counted stays on the mantelpiece, from one spin to the next and from one day to the next. (Each bet has a count of its own, and so does each way to spin.) After nine he starts again at one.".into(),
            format!("A fireplace full of embers pays {}.", super::times(r.full as u64)),
            "Three dinner bells are feeding time: he climbs in himself. He goes for anything, and he grows with every number he finds, till he's five places wide and five high. Wherever he's been stays hot for the rest of that spin, and every number is one more spin. At nine he fills the whole fireplace, and from the next spin on everything pays double. Another nine doubles it again.".into(),
            format!("How far he's counted when he climbs in is up to you: from the very start, with {} spins; to {}, with {}; or to {}, with {}. Each way is worth the same.", hatchling.spins[0], toddler.counted, toddler.spins[0], schoolboy.counted, schoolboy.spins[0]),
        ],
        pays_head: "For so many of them side by side: times the bet",
        pays: (0..l::KINDS).map(|i| (NAMES[i], (3..=l::REELS).map(|n| l::worth(r, i as u8, n) as u32).collect())).collect(),
        counts: &["6 reels", "5", "4", "3"],
        specials: vec![
            (l::EMBER as usize, "The ember", "Goes for anything.".into()),
            (10, "The chips", "One to nine. The next one he needs is that many embers.".into()),
            (l::BELL as usize, "The dinner bell", "Three of them are feeding time, and each one beyond that is a spin more. When the table's laid, one's there before every spin.".into()),
            (15, "Nine!", format!("Nine embers right away, and they burn for {} spins. Your own count stays where it is.", r.burns[0])),
            (13, "Midnight snack", "Feeding time in the middle of the night, when he eats any chip, whatever's on it. It can only be bought.".into()),
        ],
    }
}

fn bluff_own() -> Own {
    use pyr_poker::casino::show::bluff as l;
    const NAMES: [&str; l::KINDS + 1] = ["The seven", "The bell", "Three bars", "Two bars", "One bar", "The plum", "The lemon", "The cherry", "The phoenix"];
    let r = &l::RULES;
    Own {
        tags: ["Three real drums", "Phoenix Jackpot"],
        earns: &["free_spins", "jackpot"],
        how: vec![
            format!("Three drums turn in his mouth, with {} pictures round each of them, and there's one line across the middle. Every picture is as likely to stop on it as any other, so what's over and under the line is what's really next to it. Three alike pay.", l::STOPS),
            "You can pull his lever yourself: take it by its red ball and drag it down. It does what the button does, with the very same odds.".into(),
            "He was built to catch people bluffing, and he's so honest that he catches himself. When what's missing is right above the line, he may bang on himself till it drops. Two alike he may hold while the third drum goes round again. And now and then his siren goes off when a spin's lost: he was bluffing, and it's three alike.".into(),
            "Every seven on the line brings a guest to his birthday table. They stay there from one spin to the next and from one day to the next. (Each bet has a table of its own, and so does each way to spin.) When all seven seats are taken, the party begins. Three sevens bring everybody at once, and then there's more than four times as much on the table.".into(),
            "At the party his drums show who's there. Whoever comes up folds to him, with a straight face, and you win what's in front of them, once for every drum they're on. The siren catches the richest one still playing, who pays double. Each time somebody folds all the candles burn again, and an empty pull blows one out. When the whole table has folded, all that you've won there doubles, and they sit down again.".into(),
            "How many candles are on the cake is up to you. With one there's far more in front of everybody, and with three it goes on for longer. Each way is worth the same, and somebody always folds on the first pull.".into(),
            format!("Three phoenixes are the Phoenix Jackpot, on top of {} your bet. A hundredth of every bet that's spun here goes into it, up to 1,000 chips a spin, whoever spins. At 100,000 a spin you win all of it. A smaller bet wins the same part of it as it is of 100,000, and a bigger one wins it as many times over: ten times at 1,000,000.", super::times(r.phoenix as u64)),
        ],
        pays_head: "For three of them on the line: times the bet",
        pays: (0..=l::KINDS).map(|i| (NAMES[i], vec![r.three.get(i).copied().unwrap_or(r.phoenix)])).collect(),
        counts: &["3 on the line"],
        specials: vec![
            (l::PHOENIX as usize, "The phoenix", "Goes for anything but a seven, and doubles what it's in. Two of them double it twice.".into()),
            (l::BAR2 as usize, "Any three bars", format!("However many bars are on each of them, they pay {}.", super::times(r.bars as u64))),
            (l::CHERRY as usize, "Two cherries", format!("On the first two drums they pay {}.", super::times(r.cherries as u64))),
            (15, "Plus one", "Everybody who comes brings a friend, and he's caught bluffing nearly five times as often.".into()),
            (9, "Caught bluffing", "His siren goes off on this spin, and that's a win for sure.".into()),
            (14, "High rollers", "The party with the most on the table. When the last candle's out a phoenix lights them all again, once. It can only be bought.".into()),
        ],
    }
}

/// One of the slots made anew (0.18).
fn anew(machine: u8, m: &'static pyr_poker::casino::show::Machine) -> About {
    let key = pyr_poker::casino::reels_key(machine);
    let own = match m.id {
        "candy" => candy_own(),
        "mole" => mole_own(),
        "fish" => fish_own(),
        "ronin" => ronin_own(),
        "lives" => lives_own(),
        "frost" => frost_own(),
        "light" => light_own(),
        "double" => double_own(),
        "moon" => moon_own(),
        "high" => high_own(),
        "grind" => grind_own(),
        "sticky" => sticky_own(),
        "asgard" => asgard_own(),
        "garden" => garden_own(),
        "ember" => ember_own(),
        "bluff" => bluff_own(),
        _ => zeus_own(),
    };
    let row = |cell: usize, name: &str| PayRow { sheet: STAGE.into(), cell: Some(cell), drawn: None, name: name.into(), pays: Default::default() };
    let mut paragraphs = own.how;
    paragraphs.push(format!("Other ways to play: {}. Each pays back what a spin does.", m.plays.iter().skip(1).filter(|w| w.price > m.plays[0].price).map(|w| format!("{} ({})", w.name, super::times(w.price))).collect::<Vec<_>>().join(", ")));
    paragraphs.push("It pays back 99% of what's bet over a long run, however it's played: worked out by playing it hundreds of millions of times. What comes of a round is decided by the house's secret seed and yours before anything moves, and then it only plays out.".into());
    About {
        name: m.name,
        cover: super::floor::poster(&super::floor::tile(m.id)).into(),
        art: super::floor::tile(m.id),
        focus: 0.5,
        by: "Pyr Originals",
        tags: vec![rtp_tag(&key).unwrap_or_default(), "Slots".into(), own.tags[0].into(), own.tags[1].into(), format!("Up to {}×", chips_text(m.most)), "Bonus buy".into(), "Provably fair".into(), "Only on Pyr".into()],
        key,
        paragraphs,
        pays_head: own.pays_head.into(),
        pays: own.pays.into_iter().enumerate().map(|(i, (name, pays))| PayRow { pays: pays.into_iter().map(|p| if p == 0 { "–".into() } else { super::times(p as u64) }).collect(), ..row(i, name) }).collect(),
        counts: own.counts,
        specials: own.specials.into_iter().map(|(cell, name, what)| (row(cell, name), what)).collect(),
        challenges: ["casino_first"].into_iter().chain(pyr_poker::casino::show::feats::of(machine)).chain(own.earns.iter().copied()).chain(["big_win", "whale"]).collect(),
        accent: col::GOLD,
    }
}

/// What a card of the paytable has beside its numbers: the picture, and the room round both.
const BESIDE: f32 = 86.0;

/// How wide each column of the paytable has to be for what's in it (how many, and what so many of any of them pay), the most first. (With five of them "26 or more" stood on "15", and "52.80×" on "2.46×".)
fn widths(ctx: &egui::Context, ab: &About) -> Vec<f32> {
    let wide = |t: &str, f: egui::FontId| ctx.fonts_mut(|x| x.layout_no_wrap(t.to_owned(), f, Color32::WHITE)).size().x;
    let many = ab.counts.len();
    (0..many).map(|k| ab.pays.iter().map(|pr| wide(&pr.pays[many - 1 - k], theme::bold_font(13.5))).fold(wide(ab.counts[k], theme::font(11.0)), f32::max) + 9.0).collect()
}

/// How many cards of the paytable go side by side on `w`, where their numbers need so much.
fn cards(w: f32, gap: f32, numbers: f32) -> usize {
    (2..=3).rev().find(|n| (w - gap * (*n - 1) as f32) / *n as f32 >= BESIDE + numbers).unwrap_or(1)
}

/// The sheet of a row whose picture is the machine's own, on its stage.
const STAGE: &str = "stage";

fn about(game: Game, machine: u8, v13: bool, remastered: bool) -> Option<About> {
    match game {
        Game::Reels if let Some(m) = pyr_poker::casino::show::machine(machine) => Some(anew(machine, m)),
        Game::Slots => {
            let key = Game::Slots.id().to_string();
            // (Pyr Sevens' sheet: cherry, lemon, plum, grapes, bell, diamond, seven, flame, star;
            // the BAR is drawn.)
            let cell = |s: u8| match s {
                sv::BAR => None,
                sv::DIAMOND => Some(5),
                sv::SEVEN => Some(6),
                sv::WILD => Some(7),
                sv::STAR => Some(8),
                s => Some(s as usize),
            };
            let row = |s: u8| PayRow {
                sheet: "sevens-symbols".into(),
                cell: cell(s),
                drawn: (s == sv::BAR).then_some(s),
                name: sv::symbol_name(s).to_string(),
                pays: [0, 1, 2].map(|k| format!("×{}", sv::PAYS[s as usize][k])).to_vec(),
            };
            let order = [sv::WILD, sv::SEVEN, sv::DIAMOND, sv::BAR, sv::BELL, sv::GRAPES, sv::PLUM, sv::LEMON, sv::CHERRY];
            Some(About {
                tags: [rtp_tag(&key).unwrap_or_default(), "Slots".into(), "20 lines".into(), "Free spins".into(), "Phoenix Jackpot".into(), "Provably fair".into(), "Only on Pyr".into()].into(),
                key,
                name: "Pyr Sevens",
                cover: "tile-sevens".into(),
                art: "tile-sevens".into(),
                focus: 0.5,
                by: "Pyr Originals",
                paragraphs: vec![
                    "Five reels, three rows and twenty lines. Three or more of a symbol in a row on a line, starting from the left, pays times the line bet.".into(),
                    "The wild flame stands in for every symbol but the star, and pays on its own. Five flames on a line win the Phoenix Jackpot, which grows with every spin anyone makes.".into(),
                    format!(
                        "Three, four or five stars anywhere pay {}, {} or {} times the bet and start {}, {} or {} free spins. Every win in them is tripled, and more stars add more spins.",
                        sv::STAR_PAYS[0],
                        sv::STAR_PAYS[1],
                        sv::STAR_PAYS[2],
                        sv::STAR_SPINS[0],
                        sv::STAR_SPINS[1],
                        sv::STAR_SPINS[2]
                    ),
                    "Over a long run the reels pay back 98% of what's bet, and the jackpot the 1% it takes from each spin: 99% in all.".into(),
                ]
                .into_iter()
                .chain(v13.then(|| features_line(super::stake::SlotKind::Sevens)))
                .collect(),
                pays_head: "A line pays, times the line bet (the bet is 20 line bets)".into(),
                pays: order.iter().map(|s| row(*s)).collect(),
                specials: vec![(
                    PayRow { sheet: "sevens-symbols".into(), cell: Some(8), drawn: None, name: "Star".into(), pays: Default::default() },
                    format!("Scatter: three or more anywhere start free spins and pay {}, {} or {} times the bet.", sv::STAR_PAYS[0], sv::STAR_PAYS[1], sv::STAR_PAYS[2]),
                )],
                counts: FIVES,
                challenges: vec!["casino_first", "free_spins", "jackpot", "big_win", "whale"],
                accent: col::EMBER,
            })
        }
        Game::Reels if v13 => {
            use pyr_poker::casino::reelrow as rw;
            let th = theme(machine);
            // (Remastered: each machine's own point of the bet.)
            let point = if remastered { pyr_poker::casino::remaster::MACHINES[(machine as usize).min(11)].point } else { rw::POINT_TENTHOUSANDTHS };
            let key = pyr_poker::casino::reels_key(machine);
            let sheet = format!("reels-{}-symbols", th.id);
            let row = |s: usize| PayRow {
                sheet: sheet.clone(),
                cell: Some(s),
                drawn: None,
                name: plain(th.symbols[s]).to_string(),
                pays: [0, 1, 2].map(|k| times_tt(rr::PAY[s][k] * point)).to_vec(),
            };
            let blank = |s: usize| PayRow { sheet: sheet.clone(), cell: Some(s), drawn: None, name: plain(th.symbols[s]).to_string(), pays: Default::default() };
            let (game_name, game_what) = rw::GAMES[(machine as usize).min(11)];
            let mut tags = vec![rtp_tag(&key).unwrap_or_default(), "Slots".into(), "243 ways".into()];
            if remastered {
                tags.push(pyr_poker::casino::remaster::MACHINES[(machine as usize).min(11)].feature.to_string());
            }
            tags.extend([game_name.to_string(), "Play Feature".into()]);
            if remastered {
                tags.push("Ante".into());
            }
            // (No "Funny" here: 0.13.28 has none, remastered or not.)
            tags.extend(["Provably fair".to_string(), "Only on Pyr".to_string()]);
            let wild = plain(th.symbols[rr::WILD as usize]);
            let mut paragraphs = vec![format!(
                "{} Five reels, three rows and 243 ways to win: three or more of a symbol on reels side by side from the left, in any row, pays for every way it's made. The {} stands in for every pay symbol, on reels 2, 3 and 4.",
                th.tagline,
                wild.to_lowercase()
            )];
            paragraphs.push(format!("Three or more {} anywhere (about 1 spin in 176) start its own mini game, the {game_name}: {game_what} It's worth about 59 times the bet on average, and up to 800 times.", th.scatters));
            paragraphs.push("No choice in it changes the odds: what's under what comes out of the round's random numbers in the order things are opened, so every pick has the same chances.".into());
            if remastered {
                paragraphs.extend(super::rmshow::info_paragraphs(machine));
                paragraphs.push(features_line(super::stake::SlotKind::Rm(machine)));
            } else {
                paragraphs.push(features_line(super::stake::SlotKind::Row(machine)));
            }
            match th.humor {
                Some(Humor::Heat) => paragraphs.push("It's a funny one: every spin that doesn't pay turns up the heat, from MILD all the way to SCOVILLED, and the chili sweats it out. Wins cool it down. (All for laughs: the heat never changes where the reels stop.)".into()),
                Some(Humor::Dentist) => paragraphs.push("It's a funny one: a sugar count beside the cabinet adds up every gram the reels land, and its host gets queasier the higher it goes. (For show: it never changes where the reels stop.)".into()),
                Some(Humor::Office) => paragraphs.push("It's a funny one: it runs on caffeine. The mug drains with every spin, wins top it up and a big one's an espresso shot; run dry and the reels slow down and doze off. (For show: where the reels stop is the house's either way.)".into()),
                Some(Humor::FishTales) => paragraphs.push("It's a funny one: your three biggest catches go up on the board beside the cabinet, and its host slips on the ice when you miss.".into()),
                None => {}
            }
            paragraphs.push(if remastered {
                "Over a long run it pays back 99% of what's bet, every way to play it: a spin, with Ante or without, and every Play Feature (worked out by playing each of them twenty million times).".into()
            } else {
                "Over a long run it pays back 99% of what's bet: about 65% from the reels, the rest from the mini game. Every Play Feature pays back the same.".into()
            });
            let specials = vec![
                (blank(rr::WILD as usize), "Wild, on reels 2, 3 and 4: it stands in for every pay symbol.".to_string()),
                (blank(rr::SCATTER as usize), format!("Scatter: three or more anywhere start the {game_name}.")),
            ];
            Some(About {
                key,
                name: th.name,
                cover: format!("rr-{}-bonus", th.id),
                art: format!("reels-{}-tile", th.id),
                focus: 0.5,
                by: "Reel Row · by Chimbita",
                tags,
                paragraphs,
                pays_head: "A way pays, times the bet (each way it's made pays)".into(),
                pays: (0..rr::PAY_SYMBOLS as usize).rev().map(row).collect(),
                specials,
                counts: FIVES,
                challenges: vec!["casino_first", "clean_sweep", "big_win", "whale"],
                accent: th.accent,
            })
        }
        Game::Reels => {
            let th = theme(machine);
            let key = pyr_poker::casino::reels_key(machine);
            let wheel = rr::bonus_kind(machine) == rr::BonusKind::Wheel;
            let sheet = format!("reels-{}-symbols", th.id);
            let row = |s: usize| PayRow {
                sheet: sheet.clone(),
                cell: Some(s),
                drawn: None,
                name: plain(th.symbols[s]).to_string(),
                pays: [0, 1, 2].map(|k| times_tt(rr::PAY[s][k] * rr::POINT_TENTHOUSANDTHS)).to_vec(),
            };
            let blank = |s: usize| PayRow { sheet: sheet.clone(), cell: Some(s), drawn: None, name: plain(th.symbols[s]).to_string(), pays: Default::default() };
            let mut tags = vec![rtp_tag(&key).unwrap_or_default(), "Slots".into(), "243 ways".into(), if wheel { "Prize wheel".into() } else { "Pick-and-dodge".into() }, "Bonus buy".into()];
            if th.humor.is_some() {
                tags.push("Funny".into());
            }
            tags.extend(["Provably fair".to_string(), "Only on Pyr".to_string()]);
            let wild = plain(th.symbols[rr::WILD as usize]);
            let mut paragraphs = vec![format!(
                "{} Five reels, three rows and 243 ways to win: three or more of a symbol on reels side by side from the left, in any row, pays for every way it's made. The {} stands in for every pay symbol, on reels 2, 3 and 4.",
                th.tagline,
                wild.to_lowercase()
            )];
            let lo = rr::OUTER.iter().filter(|x| **x != rr::UPGRADE).min().copied().unwrap_or(0);
            let hi = rr::OUTER.iter().max().copied().unwrap_or(0);
            if wheel {
                paragraphs.push(format!(
                    "Three or more {} anywhere spin the {}: {} slices worth {} to {} times the bet, and one Upgrade, which spins a second wheel worth {} to {} times.",
                    th.scatters,
                    th.bonus,
                    rr::OUTER.len() - 1,
                    lo,
                    hi,
                    rr::INNER[0],
                    rr::INNER[rr::INNER.len() - 1]
                ));
            } else {
                paragraphs.push(format!(
                    "Three or more {} anywhere start {}: {} covered tiles hide chips, {}, {} and {} {}. Each of those uses up a life; with none left, it's {} Find every safe tile for {}: {} times the bet on top.",
                    th.scatters,
                    th.bonus,
                    rr::TILES,
                    a(th.gold),
                    a(th.life),
                    rr::HAZARDS,
                    th.hazards,
                    th.busted,
                    th.finale,
                    rr::FINALE_X
                ));
            }
            paragraphs.push(format!("Or buy the bonus straight away, for {} times the bet.", rr::BUY_X));
            match th.humor {
                Some(Humor::Heat) => paragraphs.push("It's a funny one: every spin that doesn't pay turns up the heat, from MILD all the way to SCOVILLED, and the chili sweats it out. Wins cool it down. (All for laughs: the heat never changes where the reels stop.)".into()),
                Some(Humor::Dentist) => paragraphs.push("It's a funny one: a sugar count beside the cabinet adds up every gram the reels land, and its host gets queasier the higher it goes. (For show: it never changes where the reels stop.)".into()),
                Some(Humor::Office) => paragraphs.push("It's a funny one: it runs on caffeine. The mug drains with every spin, wins top it up and a big one's an espresso shot; run dry and the reels slow down and doze off. (For show: where the reels stop is the house's either way.)".into()),
                Some(Humor::FishTales) => paragraphs.push("It's a funny one: your three biggest catches go up on the board beside the cabinet, and its host slips on the ice when you miss.".into()),
                None => {}
            }
            paragraphs.push("Over a long run it pays back 99% of what's bet, bonus and all, and a bought bonus the same.".into());
            let mut specials = vec![
                (blank(rr::WILD as usize), format!("Wild, on reels 2, 3 and 4: it stands in for every pay symbol.")),
                (blank(rr::SCATTER as usize), if wheel { format!("Scatter: three or more anywhere spin the {}.", th.bonus) } else { format!("Scatter: three or more anywhere start {}.", th.bonus) }),
            ];
            if !wheel {
                specials.push((blank(8), format!("Only in {}: each one uses up a life.", th.bonus)));
            }
            Some(About {
                key,
                name: th.name,
                cover: format!("reels-{}-tile", th.id),
                art: format!("reels-{}-tile", th.id),
                focus: focus(th.id),
                by: "Reel Row · by Chimbita",
                tags,
                paragraphs,
                pays_head: "A way pays, times the bet (each way it's made pays)".into(),
                pays: (0..rr::PAY_SYMBOLS as usize).rev().map(row).collect(),
                specials,
                counts: FIVES,
                challenges: vec!["casino_first", if wheel { "upgrade" } else { "clean_sweep" }, "big_win", "whale"],
                accent: th.accent,
            })
        }
        Game::Dragon => {
            use pyr_poker::casino::dragon as dg;
            let key = Game::Dragon.id().to_string();
            const CELL: [usize; 9] = [8, 7, 2, 1, 0, 4, 3, 6, 5];
            const NAMES: [&str; 6] = ["Sapphire", "Ruby", "Sword", "Chalice", "Crown", "Chest"];
            let row = |s: usize| PayRow {
                sheet: "dragon-symbols".into(),
                cell: Some(CELL[s]),
                drawn: None,
                name: NAMES[s].to_string(),
                pays: [0, 1, 2].map(|k| times_tt(dg::PAY[s][k] * dg::POINT_TENTHOUSANDTHS)).to_vec(),
            };
            let blank = |s: usize| PayRow { sheet: "dragon-symbols".into(), cell: Some(CELL[s]), drawn: None, name: String::new(), pays: Default::default() };
            let ages: Vec<String> = dg::AGES.iter().map(|(g, name, m)| format!("{name} ×{m} ({g} eggs)")).collect();
            Some(About {
                tags: [rtp_tag(&key).unwrap_or_default(), "Slots".into(), "243 ways".into(), "Hold & spin".into(), "4 jackpots".into(), "Provably fair".into(), "Only on Pyr".into()].into(),
                key,
                name: "Ember Dragon",
                cover: "tile-dragon".into(),
                art: "tile-dragon".into(),
                focus: 0.5,
                by: "Pyr Originals",
                paragraphs: vec![
                    "Five reels, three rows and 243 ways to win: three or more of a symbol on reels side by side from the left, in any row, pays for every way it's made. The dragon coin stands in for every pay symbol, on reels 2, 3 and 4.".into(),
                    format!("Every egg that lands feeds your dragon, and as it grows it multiplies every reel win: {}. Each bet has its own dragon, kept for you between spins.", ages.join(", ")),
                    format!("Six or more fireballs anywhere start Ember Respins: the fireballs are held and the rest of the board spins again, {} times; every new fireball sticks and gives {} more. Each holds a prize of 1 to 25 times the bet, or a jackpot. Fill all fifteen spots for the Grand. When they're over the dragon has spent its fire, and hatches again from an egg.", dg::RESPINS, dg::RESPINS),
                    "Four jackpots: Mini 10, Minor 25, Major 100 and Grand 1,000 times the bet, each with a pool on top that grows with every spin on this server and pays its share for your bet (all of it at the most bet).".into(),
                    "Over a long run it pays back 99% of what's bet: about 98.5% from the reels and Ember Respins, and the half a percent that goes into the pools back out of them.".into(),
                ]
                .into_iter()
                .chain(v13.then(|| features_line(super::stake::SlotKind::Dragon)))
                .collect(),
                pays_head: "A way pays, times the bet (each way it's made pays; the dragon multiplies it)".into(),
                pays: (0..dg::PAY_SYMBOLS as usize).rev().map(row).collect(),
                specials: vec![
                    (blank(dg::WILD as usize), "Wild, on reels 2, 3 and 4: it stands in for every pay symbol.".to_string()),
                    (blank(dg::FIRE as usize), "Fireball: six or more anywhere start Ember Respins. Each holds a prize or a jackpot.".to_string()),
                    (blank(dg::EGG as usize), "Egg: feeds your dragon, which grows to multiply reel wins up to 5 times.".to_string()),
                ],
                counts: FIVES,
                challenges: vec!["casino_first", "elder", "full_board", "dragon_jackpot", "big_win"],
                accent: col::EMBER,
            })
        }
        _ => None,
    }
}

/// "3 hours ago", "just now".
fn ago(ms: u64) -> String {
    let now = pyr_proto::now_ms().max(0) as u64;
    let s = now.saturating_sub(ms) / 1000;
    match s {
        0..60 => "just now".into(),
        60..3_600 => format!("{} min ago", s / 60),
        3_600..86_400 => {
            let h = s / 3_600;
            format!("{h} hour{} ago", if h == 1 { "" } else { "s" })
        }
        _ => {
            let d = s / 86_400;
            format!("{d} day{} ago", if d == 1 { "" } else { "s" })
        }
    }
}

/// The share of `wagered` paid back, as a percentage ("–" when nothing's been bet).
fn paid_back(paid: u64, wagered: u64) -> String {
    if wagered == 0 { "–".into() } else { format!("{:.2}%", paid as f64 * 100.0 / wagered as f64) }
}

/// A pill to click (a tab): returns whether it was clicked.
fn pill(ui: &mut egui::Ui, r: Rect, id: &str, text: &str, on: bool, accent: Color32) -> bool {
    let resp = ui.interact(r, ui.id().with(("info-pill", id)), Sense::click());
    let p = ui.painter();
    let fill = if on { accent } else if resp.hovered() { Color32::from_white_alpha(34) } else { Color32::from_white_alpha(14) };
    p.rect_filled(r, theme::r(17), fill);
    if !on {
        p.rect_stroke(r, theme::r(17), Stroke::new(1.0f32, Color32::from_white_alpha(22)), StrokeKind::Inside);
    }
    let dark = (accent.r() as u32 + accent.g() as u32 + accent.b() as u32) > 420;
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::bold_font(13.0), if on { if dark { Color32::from_rgb(0x1a, 0x0c, 0x04) } else { Color32::WHITE } } else { col::TEXT });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A pill's width for its words.
fn pill_w(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(13.0), Color32::WHITE).size().x + 30.0
}

impl PyrApp {
    /// Opens or closes the Info panel (on its Description).
    pub fn info_toggle(&mut self) {
        self.poker.casino.info = if self.poker.casino.info.is_some() { None } else { Some(InfoTab::Description) };
        self.poker.casino.info_opens += 1;
    }

    /// The Info panel, over the game (Esc or a click beside it closes it).
    pub(super) fn info_panel(&mut self, ctx: &egui::Context, s: &ServerView, area: Rect) {
        let Some(tab) = self.poker.casino.info else { return };
        let Some(game) = self.poker.casino.game else { return };
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        let remastered = s.has(pyr_proto::control::REMASTER_FEATURE);
        let Some(mut ab) = about(game, self.poker.casino.reels.machine, v13, remastered) else {
            self.poker.casino.info = None;
            return;
        };
        // A Reel Row machine's top prize (its progressive jackpot's pool as it stands).
        if v13 && game == Game::Reels && pyr_poker::casino::show::machine(self.poker.casino.reels.machine).is_none() {
            ab.paragraphs.insert(1.min(ab.paragraphs.len()), super::floor::top_words(s, self.poker.casino.reels.machine));
        }
        // The game's statistics: asked for as it opens, and every 15 seconds while they show.
        let supported = s.has(pyr_proto::control::CASINO_012_FEATURE);
        let stale = match &self.poker.casino.info_asked {
            Some((k, at)) => *k != ab.key || (tab == InfoTab::GameStats && at.elapsed() > Duration::from_secs(15)),
            None => true,
        };
        if supported && stale {
            self.poker.casino.info_asked = Some((ab.key.clone(), Instant::now()));
            self.engine.casino_stats(&s.key, &ab.key);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.poker.casino.info = None;
            return;
        }
        // The game, dimmed: a click on it closes the panel.
        let closed = egui::Area::new(super::look::own(ctx, "casino-info-back"))
            .order(egui::Order::Middle)
            .fixed_pos(area.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(area.size(), Sense::click());
                ui.painter().rect_filled(r, 0, Color32::from_black_alpha(175));
                #[cfg(test)]
                pics::asked::behind();
                resp.clicked()
            })
            .inner;
        if closed {
            self.poker.casino.info = None;
            return;
        }
        let w = (area.width() - 40.0).clamp(320.0, 940.0);
        let h = (area.height() - 36.0).clamp(300.0, 680.0);
        let card = Rect::from_center_size(area.center(), vec2(w, h));
        egui::Area::new(super::look::own(ctx, "casino-info")).order(egui::Order::Foreground).fixed_pos(card.min).show(ctx, |ui| {
            let (card, _) = ui.allocate_exact_size(card.size(), Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(card.translate(vec2(0.0, 14.0)), theme::r(24), Color32::from_black_alpha(150));
            vgrad_round(&p, card, 22.0, Color32::from_rgb(0x1e, 0x19, 0x28), Color32::from_rgb(0x0d, 0x0b, 0x13));
            radial(&p, card.left_top() + vec2(card.width() * 0.25, 0.0), card.width() * 0.55, ab.accent.gamma_multiply(0.10), Color32::TRANSPARENT);
            p.rect_stroke(card, theme::r(22), Stroke::new(1.5f32, col::GOLD_DARK), StrokeKind::Inside);
            // The tabs, and the close button.
            let mut x = card.left() + 20.0;
            for (t, name) in [(InfoTab::Description, "Description"), (InfoTab::GameStats, "Game Statistics"), (InfoTab::Mine, "Your Statistics"), (InfoTab::Challenges, "Challenges")] {
                let pw = pill_w(ui, name);
                if x + pw > card.right() - 64.0 {
                    break;
                }
                if pill(ui, Rect::from_min_size(pos2(x, card.top() + 18.0), vec2(pw, 34.0)), name, name, tab == t, col::GOLD) {
                    self.poker.casino.info = Some(t);
                }
                x += pw + 8.0;
            }
            let close = Rect::from_center_size(pos2(card.right() - 36.0, card.top() + 35.0), vec2(34.0, 34.0));
            let cr = ui.interact(close, ui.id().with("info-close"), Sense::click());
            p.circle_filled(close.center(), 17.0, if cr.hovered() { Color32::from_white_alpha(40) } else { Color32::from_white_alpha(16) });
            crate::icons::close(&p, close.shrink(11.0), col::TEXT);
            if cr.on_hover_text("Close (Esc)").clicked() {
                self.poker.casino.info = None;
            }
            p.line_segment([pos2(card.left() + 20.0, card.top() + 66.0), pos2(card.right() - 20.0, card.top() + 66.0)], Stroke::new(1.0f32, Color32::from_white_alpha(18)));
            let body = Rect::from_min_max(pos2(card.left() + 22.0, card.top() + 78.0), pos2(card.right() - 22.0, card.bottom() - 16.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body);
            egui::ScrollArea::vertical().id_salt(("casino-info-body", tab as u8, self.poker.casino.info_opens)).auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                match tab {
                    InfoTab::Description => self.info_description(ui, &ab),
                    InfoTab::GameStats => self.info_game_stats(ui, s, &ab, supported),
                    InfoTab::Mine => self.info_mine(ui, s, &ab),
                    InfoTab::Challenges => self.info_challenges(ui, s, &ab),
                }
                ui.add_space(8.0);
            });
        });
    }

    /// A picture of the machine's own, off its stage. Whether that's what it is.
    fn stage_symbol(&mut self, p: &egui::Painter, ctx: &egui::Context, pr: &PayRow, r: Rect) -> bool {
        let (true, Some(cell)) = (pr.sheet == STAGE, pr.cell) else { return false };
        if let Some((tex, uv)) = self.poker.casino.show.symbol(ctx, cell, (r.width() * ctx.pixels_per_point() * 1.15) as u32) {
            p.add(egui::epaint::RectShape::filled(r.expand(r.width() * 0.07), egui::CornerRadius::ZERO, Color32::WHITE).with_texture(tex, uv));
        }
        true
    }

    fn info_description(&mut self, ui: &mut egui::Ui, ab: &About) {
        let ctx = ui.ctx().clone();
        let w = ui.available_width() - 14.0;
        // The cover beside the words (above them when it's narrow).
        let wide = w >= 600.0;
        let cover_w = if wide { (w * 0.3).clamp(180.0, 250.0) } else { (w * 0.5).clamp(140.0, 220.0) };
        let cover_h = cover_w * 4.0 / 3.0;
        let text_w = if wide { w - cover_w - 26.0 } else { w };
        let p = ui.painter().clone();
        // Lay the words out first, to know how tall the top is.
        let title = p.layout_no_wrap(ab.name.to_string(), theme::bold_font(30.0), col::GOLD2);
        let paras: Vec<_> = ab.paragraphs.iter().map(|t| p.layout(t.clone(), theme::font(14.0), col::TEXT, text_w)).collect();
        // The tags, wrapped into rows.
        let mut rows: Vec<Vec<(String, f32)>> = vec![Vec::new()];
        let mut row_w = 0.0;
        for t in ab.tags.iter().filter(|t| !t.is_empty()) {
            let tw = p.layout_no_wrap(t.clone(), theme::bold_font(12.5), Color32::WHITE).size().x + 26.0;
            if row_w + tw > text_w && !rows.last().unwrap().is_empty() {
                rows.push(Vec::new());
                row_w = 0.0;
            }
            rows.last_mut().unwrap().push((t.clone(), tw));
            row_w += tw + 8.0;
        }
        let tags_h = rows.len() as f32 * 36.0;
        let words_h = title.size().y + 28.0 + tags_h + 10.0 + paras.iter().map(|g| g.size().y + 10.0).sum::<f32>();
        let top_h = if wide { cover_h.max(words_h) } else { cover_h + 18.0 + words_h };
        let (top, _) = ui.allocate_exact_size(vec2(w, top_h), Sense::hover());
        // The cover.
        let cover = Rect::from_min_size(if wide { top.min } else { pos2(top.center().x - cover_w / 2.0, top.top()) }, vec2(cover_w, cover_h));
        p.rect_filled(cover.translate(vec2(0.0, 8.0)), theme::r(18), Color32::from_black_alpha(120));
        if !pics::cover_rounded(&p, &ctx, &ab.cover, cover, 16.0, (ab.focus, 0.5), 512, Color32::WHITE) {
            p.rect_filled(cover, theme::r(16), Color32::from_white_alpha(10));
        }
        // (The machine's name on its cover, like a box.)
        super::vgrad(&p.with_clip_rect(cover), Rect::from_min_max(pos2(cover.left(), cover.bottom() - cover_h * 0.34), cover.max), Color32::TRANSPARENT, Color32::from_black_alpha(215));
        if super::floor::name_on(&p, cover, &ab.art, 14.0).is_none() {
            let name_g = p.layout(ab.name.to_uppercase(), theme::bold_font((cover_w * 0.1).clamp(14.0, 22.0)), col::GOLD2, cover_w - 20.0);
            p.galley(pos2(cover.center().x - name_g.size().x / 2.0, cover.bottom() - 14.0 - name_g.size().y), name_g, col::GOLD2);
        }
        p.rect_stroke(cover, theme::r(16), Stroke::new(1.5f32, ab.accent.gamma_multiply(0.8)), StrokeKind::Inside);
        // The words.
        let mut y = if wide { top.top() } else { cover.bottom() + 18.0 };
        let x = if wide { cover.right() + 26.0 } else { top.left() };
        let th = title.size().y;
        p.galley(pos2(x, y), title, col::GOLD2);
        y += th + 2.0;
        p.text(pos2(x, y), Align2::LEFT_TOP, ab.by, theme::font(13.0), col::MUTED);
        y += 26.0;
        for row in &rows {
            let mut tx = x;
            for (i, (t, tw)) in row.iter().enumerate() {
                let r = Rect::from_min_size(pos2(tx, y), vec2(*tw, 28.0));
                let first = t.starts_with("RTP");
                p.rect_filled(r, theme::r(14), if first { col::GOLD.gamma_multiply(0.95) } else { Color32::from_white_alpha(16) });
                if !first {
                    p.rect_stroke(r, theme::r(14), Stroke::new(1.0f32, Color32::from_white_alpha(26)), StrokeKind::Inside);
                }
                p.text(r.center(), Align2::CENTER_CENTER, t, theme::bold_font(12.5), if first { Color32::from_rgb(0x22, 0x10, 0x04) } else { col::TEXT });
                tx += tw + 8.0;
                let _ = i;
            }
            y += 36.0;
        }
        y += 10.0;
        for g in paras {
            let gh = g.size().y;
            p.galley(pos2(x, y), g, col::TEXT);
            y += gh + 10.0;
        }
        ui.add_space(22.0);
        // The paytable.
        let (hr, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        p.text(hr.left_center(), Align2::LEFT_CENTER, "PAYTABLE", theme::bold_font(14.0), col::GOLD);
        p.text(pos2(hr.left() + 90.0, hr.center().y), Align2::LEFT_CENTER, &ab.pays_head, theme::font(12.5), col::MUTED);
        ui.add_space(6.0);
        let gap = 10.0;
        let many = ab.counts.len().max(1);
        let wide = widths(&ctx, ab);
        let cols = cards(w, gap, wide.iter().sum());
        let cw = (w - gap * (cols - 1) as f32) / cols as f32;
        for chunk in ab.pays.chunks(cols) {
            let (r, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
            for (i, pr) in chunk.iter().enumerate() {
                let c = Rect::from_min_size(pos2(r.left() + i as f32 * (cw + gap), r.top()), vec2(cw, 76.0));
                p.rect_filled(c, theme::r(14), Color32::from_white_alpha(9));
                p.rect_stroke(c, theme::r(14), Stroke::new(1.0f32, Color32::from_white_alpha(18)), StrokeKind::Inside);
                let pic = Rect::from_min_size(c.left_top() + vec2(8.0, 8.0), vec2(60.0, 60.0));
                if !self.stage_symbol(&p, &ctx, pr, pic) {
                    symbol(&p, &ctx, pr, pic);
                }
                let tx = pic.right() + 10.0;
                p.text(pos2(tx, c.top() + 18.0), Align2::LEFT_CENTER, &pr.name, theme::bold_font(13.5), col::TEXT);
                let spare = ((cw - BESIDE - wide.iter().sum::<f32>()) / many as f32).max(0.0);
                for (k, n) in ab.counts.iter().enumerate() {
                    let cx = tx + wide[..k].iter().sum::<f32>() + k as f32 * spare;
                    p.text(pos2(cx, c.top() + 42.0), Align2::LEFT_CENTER, *n, theme::font(11.0), col::MUTED);
                    p.text(pos2(cx, c.top() + 58.0), Align2::LEFT_CENTER, &pr.pays[many - 1 - k], theme::bold_font(13.5), if k == 0 { col::GOLD2 } else { col::TEXT });
                }
            }
        }
        for (pr, what) in &ab.specials {
            let g = p.layout(what.clone(), theme::font(13.0), col::TEXT, w - 90.0);
            let hgt = g.size().y.max(48.0) + 16.0;
            let (r, _) = ui.allocate_exact_size(vec2(w, hgt + 8.0), Sense::hover());
            let c = Rect::from_min_size(r.min, vec2(w, hgt));
            p.rect_filled(c, theme::r(14), Color32::from_white_alpha(6));
            let pic = Rect::from_min_size(c.left_top() + vec2(10.0, (hgt - 52.0) / 2.0), vec2(52.0, 52.0));
            if !self.stage_symbol(&p, &ctx, pr, pic) {
                symbol(&p, &ctx, pr, pic);
            }
            p.text(pos2(pic.right() + 14.0, c.top() + 18.0), Align2::LEFT_CENTER, &pr.name, theme::bold_font(13.5), col::GOLD2);
            p.galley(pos2(pic.right() + 14.0, c.top() + 30.0), g, col::TEXT);
        }
        ui.add_space(12.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        let g = p.layout(
            format!("Every spin is played from the house's secret seed and one from your Pyr, and your Pyr plays it again afterwards to check it. {}", super::store::only_play(self.poker.casino.store.here)),
            theme::font(12.0),
            theme::DIM(),
            w,
        );
        p.galley(r.min, g, theme::DIM());
    }

    fn info_game_stats(&mut self, ui: &mut egui::Ui, s: &ServerView, ab: &About, supported: bool) {
        let w = ui.available_width() - 14.0;
        let p = ui.painter().clone();
        let msg = |ui: &mut egui::Ui, text: &str| {
            let (r, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
            let g = ui.painter().layout(text.to_string(), theme::font(14.0), col::MUTED, w - 40.0);
            ui.painter().galley(r.center() - g.size() / 2.0, g, col::MUTED);
        };
        if !supported {
            msg(ui, "This server's Pyr is older than 0.12: its game statistics come when it's updated.");
            return;
        }
        let Some(gs) = s.poker.casino.game_stats.get(&ab.key).cloned() else {
            msg(ui, "Asking the house for the numbers…");
            return;
        };
        // Statistics, Big Wins, Lucky Wins.
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        let mut x = r.left();
        let cur = self.poker.casino.info_stats;
        for (t, name) in [(StatsTab::Statistics, "Statistics"), (StatsTab::BigWins, "Big Wins"), (StatsTab::LuckyWins, "Lucky Wins")] {
            let pw = pill_w(ui, name);
            if pill(ui, Rect::from_min_size(pos2(x, r.top()), vec2(pw, 32.0)), &format!("st-{name}"), name, cur == t, ab.accent) {
                self.poker.casino.info_stats = t;
            }
            x += pw + 8.0;
        }
        if gs.playing > 0 {
            let t = format!("● {} playing now", gs.playing);
            p.text(pos2(r.right(), r.top() + 16.0), Align2::RIGHT_CENTER, t, theme::bold_font(13.0), col::WIN);
        }
        ui.add_space(10.0);
        match cur {
            StatsTab::Statistics => {
                // What it pays back by design, and what it has paid back here.
                let (r, _) = ui.allocate_exact_size(vec2(w, 104.0), Sense::hover());
                let all = gs.periods.last().cloned().unwrap_or_default();
                let cards = [
                    ("RTP", pyr_poker::casino::slot_rtp_bp(&ab.key).map(percent_bp).unwrap_or("–".into()), "What it pays back over the long run, by design"),
                    ("PAID BACK HERE", paid_back(all.paid, all.wagered), "Of every chip bet on it on this server, all time"),
                    ("TOTAL PLAYS", chips_text(all.rounds), "Spins on this server, all time"),
                ];
                let cw = (w - 20.0) / 3.0;
                for (i, (head, big, sub)) in cards.iter().enumerate() {
                    let c = Rect::from_min_size(pos2(r.left() + i as f32 * (cw + 10.0), r.top()), vec2(cw, 96.0));
                    vgrad_round(&p, c, 14.0, Color32::from_white_alpha(16), Color32::from_white_alpha(6));
                    p.rect_stroke(c, theme::r(14), Stroke::new(1.0f32, if i == 0 { col::GOLD_DARK } else { Color32::from_white_alpha(20) }), StrokeKind::Inside);
                    p.text(c.left_top() + vec2(16.0, 14.0), Align2::LEFT_TOP, *head, theme::bold_font(11.5), col::MUTED);
                    let (big, size) = as_it_fits(&p, &[big.to_string()], theme::bold_font, (26.0, 15.0), cw - 28.0);
                    glow_text(&p, c.left_top() + vec2(16.0, 32.0 + 0.6 * (26.0 - size)), Align2::LEFT_TOP, &big, theme::bold_font(size), if i == 0 { col::GOLD2 } else { col::TEXT }, Color32::from_black_alpha(90));
                    let g = p.layout(sub.to_string(), theme::font(11.0), theme::DIM(), cw - 28.0);
                    p.galley(c.left_top() + vec2(16.0, 68.0), g, theme::DIM());
                }
                ui.add_space(12.0);
                // The periods.
                let heads = ["", "Plays", "Wagered", "Paid out", "Paid back"];
                let col_x = |i: usize| -> f32 { if i == 0 { 16.0 } else { w * (0.28 + 0.18 * (i - 1) as f32) } };
                let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
                for (i, h) in heads.iter().enumerate() {
                    p.text(pos2(r.left() + col_x(i), r.center().y), Align2::LEFT_CENTER, *h, theme::bold_font(12.0), col::MUTED);
                }
                let names = ["Last 24 hours", "Last 7 days", "Last 28 days", "All time"];
                for (i, name) in names.iter().enumerate() {
                    let ps = gs.periods.get(i).cloned().unwrap_or_default();
                    let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
                    let row = r.shrink2(vec2(0.0, 3.0));
                    p.rect_filled(row, theme::r(10), Color32::from_white_alpha(if i % 2 == 0 { 10 } else { 5 }));
                    // (Every figure of them where its column has room, and trillions said short.)
                    let both = |n: u64| vec![chips_text(n), chips_short(n)];
                    let cells = [vec![name.to_string()], both(ps.rounds), both(ps.wagered), both(ps.paid), vec![paid_back(ps.paid, ps.wagered)]];
                    for (k, t) in cells.iter().enumerate() {
                        let color = if k == 0 {
                            col::TEXT
                        } else if k == 4 && ps.wagered > 0 {
                            if ps.paid >= ps.wagered { col::WIN } else { col::GOLD2 }
                        } else {
                            col::TEXT
                        };
                        let font = |size: f32| if k == 0 { theme::bold_font(size) } else { theme::font(size) };
                        let room = if k < 4 { col_x(k + 1) } else { w } - col_x(k) - 10.0;
                        let (t, size) = as_it_fits(&p, t, font, (13.5, 11.5), room);
                        p.text(pos2(row.left() + col_x(k), row.center().y), Align2::LEFT_CENTER, t, font(size), color);
                    }
                }
                ui.add_space(10.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
                let g = p.layout(
                    "Paid back over a short time swings well above and below the RTP; the more spins, the closer it comes. Everyone's spins on this server count.".into(),
                    theme::font(12.0),
                    theme::DIM(),
                    w,
                );
                p.galley(r.min, g, theme::DIM());
            }
            StatsTab::BigWins | StatsTab::LuckyWins => {
                let list: &Vec<BigWin> = if cur == StatsTab::BigWins { &gs.big } else { &gs.lucky };
                if list.is_empty() {
                    msg(ui, if cur == StatsTab::BigWins { "The first big win on it could be yours." } else { "The wins that paid the most times their bet show here. Yours could be the first." });
                    return;
                }
                let heads = ["#", "Player", "Bet", "Win", "Multiplier", "When"];
                let xs = [14.0, 52.0, w * 0.40, w * 0.55, w * 0.71, w * 0.85];
                let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
                for (i, h) in heads.iter().enumerate() {
                    p.text(pos2(r.left() + xs[i], r.center().y), Align2::LEFT_CENTER, *h, theme::bold_font(12.0), col::MUTED);
                }
                for (i, b) in list.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
                    let row = r.shrink2(vec2(0.0, 3.0));
                    let medal = match i {
                        0 => Some(col::GOLD),
                        1 => Some(Color32::from_rgb(0xc8, 0xcc, 0xd4)),
                        2 => Some(Color32::from_rgb(0xd0, 0x8a, 0x4a)),
                        _ => None,
                    };
                    p.rect_filled(row, theme::r(10), Color32::from_white_alpha(if i % 2 == 0 { 10 } else { 5 }));
                    if let Some(m) = medal {
                        p.circle_filled(pos2(row.left() + xs[0] + 8.0, row.center().y), 11.0, m);
                        p.text(pos2(row.left() + xs[0] + 8.0, row.center().y), Align2::CENTER_CENTER, (i + 1).to_string(), theme::bold_font(11.5), Color32::from_rgb(0x1a, 0x10, 0x04));
                    } else {
                        p.text(pos2(row.left() + xs[0] + 8.0, row.center().y), Align2::CENTER_CENTER, (i + 1).to_string(), theme::bold_font(12.0), col::MUTED);
                    }
                    let name = fitted(&p, &b.name, theme::bold_font(13.5), col::TEXT, xs[2] - 10.0 - xs[1], 1);
                    p.galley(pos2(row.left() + xs[1], row.center().y - name.size().y / 2.0), name, col::TEXT);
                    let m = pyr_poker::casino::multiple_x100(b.paid, b.wagered);
                    let cells = [vec![chips_text(b.wagered), chips_short(b.wagered)], vec![chips_text(b.paid), chips_short(b.paid)], vec![super::times(m)], vec![ago(b.at_ms)]];
                    for (k, t) in cells.iter().enumerate() {
                        let color = match k {
                            1 => col::WIN,
                            2 => col::GOLD2,
                            3 => col::MUTED,
                            _ => col::TEXT,
                        };
                        let (t, size) = as_it_fits(&p, t, theme::bold_font, (13.0, 11.5), xs.get(k + 3).copied().unwrap_or(w) - xs[k + 2] - 8.0);
                        p.text(pos2(row.left() + xs[k + 2], row.center().y), Align2::LEFT_CENTER, t, theme::bold_font(size), color);
                    }
                }
            }
        }
    }

    fn info_mine(&mut self, ui: &mut egui::Ui, s: &ServerView, ab: &About) {
        let w = ui.available_width() - 14.0;
        let p = ui.painter().clone();
        let Some(st) = s.poker.casino.stats.get(&ab.key).cloned().filter(|st| st.rounds > 0) else {
            let (r, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
            p.text(r.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, format!("{} is new to you", ab.name), theme::bold_font(17.0), col::TEXT);
            p.text(r.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, "Your spins, wins and best moments will show here.", theme::font(13.0), col::MUTED);
            return;
        };
        let net = st.paid as i64 - st.wagered as i64;
        // (All the figures of each where its tile has room for them, and trillions said short: they lay on each other.)
        let both = |sign: &str, n: u64| vec![format!("{sign}{}", chips_text(n)), format!("{sign}{}", chips_short(n))];
        let tiles = [
            ("SPINS", both("", st.rounds), col::TEXT),
            ("WAGERED", both("", st.wagered), col::TEXT),
            ("PAID BACK", both("", st.paid), col::TEXT),
            ("UP OR DOWN", both(if net > 0 { "+" } else if net < 0 { "−" } else { "" }, net.unsigned_abs()), if net > 0 { col::WIN } else if net < 0 { col::LOSE } else { col::TEXT }),
            ("YOUR RTP", vec![paid_back(st.paid, st.wagered)], col::GOLD2),
            ("BEST WIN", if st.best_win > 0 { both("+", st.best_win) } else { vec!["–".into()] }, col::WIN),
            ("BEST MULTIPLIER", vec![if st.best_multiple_x100 > 0 { super::times(st.best_multiple_x100) } else { "–".into() }], col::GOLD2),
        ];
        let cols = if w >= 640.0 { 4 } else { 2 };
        let cw = (w - 10.0 * (cols - 1) as f32) / cols as f32;
        for chunk in tiles.chunks(cols) {
            let (r, _) = ui.allocate_exact_size(vec2(w, 96.0), Sense::hover());
            for (i, (head, big, color)) in chunk.iter().enumerate() {
                let c = Rect::from_min_size(pos2(r.left() + i as f32 * (cw + 10.0), r.top()), vec2(cw, 86.0));
                vgrad_round(&p, c, 14.0, Color32::from_white_alpha(16), Color32::from_white_alpha(6));
                p.rect_stroke(c, theme::r(14), Stroke::new(1.0f32, Color32::from_white_alpha(20)), StrokeKind::Inside);
                p.text(c.left_top() + vec2(16.0, 16.0), Align2::LEFT_TOP, *head, theme::bold_font(11.5), col::MUTED);
                let (big, size) = as_it_fits(&p, big, theme::bold_font, (24.0, 15.0), cw - 28.0);
                p.text(c.left_top() + vec2(16.0, 40.0 + 0.6 * (24.0 - size)), Align2::LEFT_TOP, big, theme::bold_font(size), *color);
            }
        }
        ui.add_space(6.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        let g = p.layout(format!("Just you, on {}, since your first spin. The game itself pays back 99% over a long run; any one stretch can be well above or below that.", s.name), theme::font(12.0), theme::DIM(), w);
        p.galley(r.min, g, theme::DIM());
    }

    fn info_challenges(&mut self, ui: &mut egui::Ui, s: &ServerView, ab: &About) {
        let w = ui.available_width() - 14.0;
        let p = ui.painter().clone();
        let have: Vec<String> = s.poker.me.as_ref().map(|m| m.achievements.clone()).unwrap_or_default();
        let best = s.poker.casino.stats.get(&ab.key).map(|st| st.best_multiple_x100).unwrap_or(0);
        let done_n = ab.challenges.iter().filter(|c| have.iter().any(|h| h == *c)).count();
        let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
        p.text(r.left_center(), Align2::LEFT_CENTER, format!("{done_n} of {} done", ab.challenges.len()), theme::bold_font(15.0), col::GOLD2);
        p.text(r.right_center(), Align2::RIGHT_CENTER, "Achievements earn experience toward your level.", theme::font(12.0), col::MUTED);
        ui.add_space(6.0);
        for id in &ab.challenges {
            let Some(a) = pyr_poker::progress::achievement(id) else { continue };
            let done = have.iter().any(|h| h == id);
            let (r, _) = ui.allocate_exact_size(vec2(w, 78.0), Sense::hover());
            let c = Rect::from_min_size(r.min, vec2(w, 70.0));
            if done {
                vgrad_round(&p, c, 14.0, Color32::from_rgb(0x3a, 0x2c, 0x10), Color32::from_rgb(0x1e, 0x16, 0x08));
                p.rect_stroke(c, theme::r(14), Stroke::new(1.5f32, col::GOLD), StrokeKind::Inside);
            } else {
                p.rect_filled(c, theme::r(14), Color32::from_white_alpha(9));
                p.rect_stroke(c, theme::r(14), Stroke::new(1.0f32, Color32::from_white_alpha(20)), StrokeKind::Inside);
            }
            let badge = pos2(c.left() + 36.0, c.center().y);
            if done {
                p.circle_filled(badge, 20.0, col::GOLD);
                crate::icons::tick(&p, Rect::from_center_size(badge, vec2(20.0, 20.0)), Color32::from_rgb(0x2a, 0x14, 0x04));
            } else {
                p.circle_stroke(badge, 19.0, Stroke::new(2.0f32, Color32::from_white_alpha(60)));
                crate::icons::star(&p, Rect::from_center_size(badge, vec2(20.0, 20.0)), Color32::from_white_alpha(90), false);
            }
            p.text(pos2(c.left() + 70.0, c.top() + 24.0), Align2::LEFT_CENTER, a.name, theme::bold_font(15.0), if done { col::GOLD2 } else { col::TEXT });
            let mut about = a.about.to_string();
            if *id == "big_win" && !done && best > 0 {
                about = format!("{about} Your best on it so far: {}.", super::times(best));
            }
            p.text(pos2(c.left() + 70.0, c.top() + 48.0), Align2::LEFT_CENTER, about, theme::font(13.0), col::MUTED);
            let xp = format!("+{} XP", chips_text(a.xp));
            let xr = Rect::from_center_size(pos2(c.right() - 52.0, c.center().y), vec2(76.0, 28.0));
            p.rect_filled(xr, theme::r(14), if done { col::GOLD.gamma_multiply(0.9) } else { Color32::from_white_alpha(16) });
            p.text(xr.center(), Align2::CENTER_CENTER, xp, theme::bold_font(12.5), if done { Color32::from_rgb(0x22, 0x10, 0x04) } else { col::TEXT });
        }
    }
}

/// A paytable's symbol picture.
fn symbol(p: &egui::Painter, ctx: &egui::Context, pr: &PayRow, r: Rect) {
    match (pr.cell, pr.drawn) {
        (_, Some(s)) => art::paint_symbol(p, r, s, Color32::WHITE),
        (Some(i), None) => {
            pics::cell(p, ctx, &pr.sheet, i, r, (r.width() * 3.0) as u32, Color32::WHITE);
        }
        _ => {}
    }
}

/// A slot's Play Feature, in a few words with what each costs.
fn features_line(kind: super::stake::SlotKind) -> String {
    use pyr_poker::casino::feature::Feature;
    let parts: Vec<String> = [Feature::Chance, Feature::Wild, Feature::Builds, Feature::Bonus, Feature::Super, Feature::Mystery, Feature::AllIn]
        .into_iter()
        .filter_map(|f| {
            let h = kind.price(f)?;
            let x = if h % 100 == 0 { format!("{}×", h / 100) } else { format!("{:.2}×", h as f64 / 100.0) };
            Some(format!("{} ({x})", kind.describe(f).0))
        })
        .collect();
    format!("Play Feature, beside the spin button, plays it other ways, each priced to pay back the same: {}. Fairness shows your own seed for it (change it any time), the house's next seed's fingerprint, and any round played again from the two.", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use pyr_poker::casino::show;

    /// What so many of anything pay stands beside the next, never on it: on every machine's page, however wide that is.
    #[test]
    fn what_it_pays_can_be_read() {
        let ctx = eframe::egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        for (i, m) in show::MACHINES.iter().enumerate() {
            let ab = super::anew(show::FIRST + i as u8, m);
            assert!(ab.pays.iter().all(|p| p.pays.len() == ab.counts.len()), "{}", m.name);
            let wide = super::widths(&ctx, &ab);
            let all: f32 = wide.iter().sum();
            for w in [360.0f32, 480.0, 588.0, 700.0, 860.0, 1_100.0] {
                let n = super::cards(w, 10.0, all);
                let card = (w - 10.0 * (n - 1) as f32) / n as f32;
                assert!(card >= super::BESIDE + all, "{}: {n} cards of {card} on {w}, and its numbers are {all} wide: {wide:?}", m.name);
            }
        }
    }

    /// Every machine has a challenge of its own on its page, told by what's to be done on that very machine; and there's something to every one that's listed.
    #[test]
    fn every_machine_has_a_challenge_of_its_own() {
        for (i, m) in show::MACHINES.iter().enumerate() {
            let ab = super::anew(show::FIRST + i as u8, m);
            let own = show::feats::of(show::FIRST + i as u8).unwrap();
            assert_eq!(ab.challenges.iter().filter(|c| **c == own).count(), 1, "{}", m.name);
            for (k, c) in ab.challenges.iter().enumerate() {
                let a = pyr_poker::progress::achievement(c).unwrap_or_else(|| panic!("{}: there's no {c}", m.name));
                assert!(!ab.challenges[k + 1..].contains(c), "{} twice on {}", a.name, m.name);
                assert!(show::MACHINES.iter().all(|o| o.name == m.name || !a.about.contains(o.name)), "{} is another machine's: {}", a.name, m.name);
            }
        }
    }

    /// None of the slots says no: not its name, its tile, its pitch, its ways to spin, its page, its challenges, nor what stands round its stage. (What the stage writes itself is held to it by a test of its
    /// own: `files::tests::no_machine_says_no`.) Every line tells what does happen. (Blue, Dec 27 and 28, 2026: "rename the Zeus slot, and don't say Don't anywhere on the slot", then "Zeus on Tilt is
    /// perfect"; "take out the word Nothing, use a different word", "don't use words like this".)
    #[test]
    fn no_slot_says_no() {
        let m = show::machine(show::FIRST).unwrap();
        assert_eq!((m.id, m.name), ("zeus", "Zeus on Tilt"));
        assert_eq!(super::super::floor::lettering("tile-zeus").0.join(" "), "ZEUS ON TILT");
        for (i, m) in show::MACHINES.iter().enumerate() {
            let ab = super::anew(show::FIRST + i as u8, m);
            let mut said: Vec<String> = [m.name, m.pitch, m.bonus, ab.name, ab.by].into_iter().chain(m.tales.iter().copied()).chain(m.plays.iter().flat_map(|p| [p.name, p.says, p.mark])).map(String::from).collect();
            let (tile, _, studio) = super::super::floor::lettering(&ab.art);
            said.extend(tile.iter().map(|t| t.to_string()).chain([studio.to_string(), super::super::lobby::in_a_few_words(&ab.key).to_string()]));
            said.extend(ab.tags.into_iter().chain(ab.paragraphs).chain([ab.pays_head]).chain(ab.counts.iter().map(|c| c.to_string())));
            said.extend(ab.pays.into_iter().flat_map(|p| p.pays.into_iter().chain([p.name])));
            said.extend(ab.specials.into_iter().flat_map(|(p, says)| [p.name, says]));
            said.extend(ab.challenges.iter().filter_map(|c| pyr_poker::progress::achievement(c)).flat_map(|a| [a.name.to_string(), a.about.to_string()]));
            assert!(said.len() > 20, "{}: only {} lines", m.name, said.len());
            for s in &said {
                assert!(!says_no(s), "{}: {s}", m.name);
            }
        }
        // (What's round every stage, while one's fetched, and the boards they come up on.)
        let own = |s: &'static str| s.split("#[cfg(test)]\nmod ").next().unwrap();
        for source in [own(include_str!("show.rs")), own(include_str!("packs.rs")), own(include_str!("floor.rs")), own(include_str!("news.rs")), own(include_str!("cheer.rs"))] {
            for line in source.lines().filter(|l| !l.trim_start().starts_with("//") && !["panic!(", ".expect(", "unreachable!(", "assert", "tracing::", "bail!(", "anyhow!(", "heard_in_a_film("].iter().any(|m| l.contains(m))) {
                for s in line.split('"').skip(1).step_by(2) {
                    assert!(!says_no(s), "{s}");
                }
            }
        }
        for no in ["Nothing frozen", "NOT ONE LEFT", "He won't", "It didn\u{2019}t look up", "never less"] {
            assert!(says_no(no), "{no}");
        }
        assert!(!says_no("Ready to freeze: another note, a knot, a fire"));
    }

    /// Whether there's a "no" in it.
    fn says_no(said: &str) -> bool {
        const NO: [&str; 11] = ["no", "not", "none", "nothing", "nobody", "nowhere", "never", "neither", "nor", "without", "cannot"];
        said.replace('\u{2019}', "'").to_lowercase().split(|c: char| !c.is_alphabetic() && c != '\'').any(|w| NO.contains(&w) || w.ends_with("n't"))
    }
}
