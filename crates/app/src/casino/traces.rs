//! (0.18.1) Blue, Dec 30: "when a character is removed, I want no evidence of them in Pyr Casino other than in the CMS." Each of the 65 there are to play as is taken out in the control room of a real server
//! (`kit`), every page the casino has is drawn as the app draws it, and they're looked for in what's written there and in the pictures it asks for; and then they're put back, and everything's as it was.

use std::collections::BTreeMap;

use eframe::egui::{Vec2, vec2};
use pyr_poker::avatars::{self, Avatar};
use pyr_poker::bots::Level;
use pyr_poker::casino::{self, Game, show as rules};
use pyr_poker::game::Rules;
use pyr_poker::net::{BigWin, BuyIn, CmsReq, GainsView, ToServer};
use pyr_poker::roster::{self, Roster};

use super::info::InfoTab;
use crate::app::PyrApp;
use crate::kit::{Kit, PATIENCE, Seen};
use crate::poker::cms::CmsPage;
use crate::poker::{NewTable, Tab};

const PAGE: Vec2 = vec2(1290.0, 976.0);
/// All of a page that's scrolled, at once.
const LONG: Vec2 = vec2(1290.0, 9_000.0);

/// A slot that `who` hosts, if they do: its place among them, and the older one it was made from, if any was: its key and its game.
fn slot_of(who: &str) -> Option<(usize, Option<(String, Game)>)> {
    let i = roster::hosts(who).and_then(|id| rules::MACHINES.iter().position(|m| m.id == id))?;
    let older = |was: &str| match was {
        "sevens" => ("slots".to_string(), Game::Slots),
        "dragon" => ("ember_dragon".to_string(), Game::Dragon),
        _ => (0..12).map(casino::reels_key).find(|k| super::lobby::older(k) == Some(was)).map(|k| (k, Game::Reels)).unwrap(),
    };
    Some((i, rules::MACHINES[i].was.map(older)))
}

/// Something to see everywhere: a poker table full of bots, a spin behind me on every slot there is and ever was, all there is to earn earned, big wins on the slots of whoever's to be taken out (`part`), and
/// bots at each of the casino's tables. (The poker table's number.)
pub(super) fn set_out(kit: &mut Kit, part: &[&'static Avatar]) -> u64 {
    let win = |game: Game, key: String, on: &str| BigWin { name: "Theo".into(), game, wagered: 100, paid: 91_250, what: format!("a spin on {on}"), at_ms: pyr_proto::now_ms() as u64, key, cheer: 0, extra: Default::default() };
    let hosted = part.iter().filter_map(|a| slot_of(a.key));
    let wins: Vec<BigWin> = hosted.flat_map(|(i, old)| [Some(win(Game::Reels, casino::reels_key(rules::FIRST + i as u8), rules::MACHINES[i].name)), old.map(|(key, game)| win(game, key, game.name()))]).flatten().collect();
    assert!(wins.len() <= 12, "more than there's room for on the board");
    pyr_server::poker::Poker::big_wins_for_tests(&kit.server.hub, &wins);
    let me = kit.view(|s| s.me.as_ref().unwrap().user_id.clone());
    pyr_server::poker::Poker::record_for_tests(&kit.server.hub, &me, |rec| rec.achievements.extend(pyr_poker::progress::ACHIEVEMENTS.iter().map(|a| a.id.to_string())));
    let gift = ToServer::Cms { req: CmsReq::Adjust { uid: me, delta: 1_000, note: "to begin with".into() } };
    kit.asks_till("all of it's mine", gift, |s| s.poker.me.as_ref().is_some_and(|m| m.achievements.len() >= pyr_poker::progress::ACHIEVEMENTS.len()));
    kit.asks(ToServer::Create { name: "The Kitchen".into(), rules: Rules::holdem(10, 20, 9), bots: (1..9).map(|i| (i, Level::Regular)).collect(), buy_in: BuyIn::default(), who: Vec::new() });
    kit.until("a table full of bots", |s| s.poker.tables.values().any(|t| t.view.seats.iter().flatten().count() >= 8));
    let table = kit.view(|s| *s.poker.tables.keys().next().unwrap());
    kit.asks(ToServer::Casino { req: pyr_poker::net::CasinoReq::Open });
    kit.until("the casino, and who's won there", |s| s.poker.casino.open && s.poker.casino.commit.is_some() && s.poker.casino.big_wins.len() >= wins.len());
    let ever = (0..12).map(|machine| casino::Bet::Reels { machine, bet: 20, buy: false }).chain([casino::Bet::Slots { line_bet: 5 }, casino::Bet::Dragon { bet: 20, growth: 0 }]);
    let now = (0..rules::MACHINES.len()).map(|i| casino::Bet::Show(rules::Bet { machine: rules::FIRST + i as u8, bet: 20, play: 0, kept: 0 }));
    for bet in ever.chain(now) {
        let (commit, rounds) = kit.view(|s| (s.poker.casino.commit.unwrap(), s.poker.casino.turns));
        let key = kit.key.clone();
        kit.app.engine.casino_play(&key, commit, bet.clone());
        kit.until(&format!("a spin: {bet:?}"), |s| s.poker.casino.turns > rounds);
        // (No faster than the server lets anybody ask: twenty a second.)
        let a_moment = || std::thread::sleep(std::time::Duration::from_millis(50));
        a_moment();
        // (A bonus that asks how it goes on is counted once it's over: the first way there is, till then.)
        let casino::Bet::Show(rules::Bet { machine, .. }) = bet else { continue };
        while let Some((round, said)) = kit.view(|s| s.poker.casino.shows.get(&machine).map(|o| (o.commit, o.said.len()))) {
            kit.app.engine.casino_say(&key, machine, round, said as u32, 0);
            kit.until("a bonus that goes on", |s| s.poker.casino.shows.get(&machine).is_none_or(|o| o.said.len() > said));
            a_moment();
        }
    }
    for k in (0..rules::FIRST + rules::MACHINES.len() as u8).map(casino::reels_key).chain(["slots".into(), "ember_dragon".into()]) {
        kit.asks_till(&format!("my spin on {k}, counted"), ToServer::Casino { req: pyr_poker::net::CasinoReq::Open }, |s| s.poker.casino.stats.contains_key(&k));
    }
    for game in [Game::Blackjack, Game::Baccarat, Game::Roulette, Game::Craps, Game::Domino] {
        kit.app.poker.casino.game = Some(game);
        let end = std::time::Instant::now() + PATIENCE;
        let mut told = false;
        loop {
            let seen = kit.casino(PAGE);
            // (Dominó's bots are Havana's regulars: nobody of the cast's.)
            let there = if game == Game::Domino { kit.view(|s| s.poker.dom.as_ref().is_some_and(|d| d.view.seats.iter().flatten().count() >= 3)) } else { seen.pictures.iter().any(|p| p.starts_with("cast-")) };
            if told && there {
                break;
            }
            let p = |s: &pyr_engine::state::ServerView| match game {
                Game::Blackjack => s.poker.bj.as_ref().map(|b| b.view.id),
                Game::Baccarat => s.poker.bac.as_ref().map(|b| b.view.id),
                Game::Roulette => s.poker.rl.as_ref().map(|b| b.view.id),
                Game::Craps => s.poker.craps.as_ref().map(|b| b.view.id),
                _ => s.poker.dom.as_ref().map(|b| b.view.id),
            };
            if let Some(table) = kit.view(p).filter(|_| !told) {
                told = true;
                for seat in 0..3 {
                    kit.asks(match game {
                        Game::Blackjack => ToServer::BjBot { table, seat, add: true },
                        Game::Baccarat => ToServer::BacBot { table, seat, add: true },
                        Game::Roulette => ToServer::RlBot { table, seat, add: true },
                        Game::Craps => ToServer::CrapsBot { table, seat, add: true },
                        _ => ToServer::DomBot { table, seat, add: true },
                    });
                }
            }
            assert!(std::time::Instant::now() < end, "no bots at {game:?}");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    kit.app.poker.casino.game = None;
    table
}

/// Every page the casino has but the control room, by name, and what's on it.
fn tour(kit: &mut Kit, table: u64) -> BTreeMap<String, Seen> {
    let mut all = BTreeMap::new();
    let mut page = |kit: &mut Kit, name: &str, size: Vec2, opens: &mut dyn FnMut(&mut PyrApp)| {
        let p = &mut kit.app.poker;
        (p.table, p.tourney, p.new_table, p.buy_in, p.tab) = (None, None, None, None, Tab::Floor);
        (p.casino.game, p.casino.info, p.casino.games_menu, p.casino.store.album) = (None, None, false, None);
        p.cast.leave();
        opens(&mut kit.app);
        let mut seen = Seen::default();
        for _ in 0..3 {
            let now = kit.casino(size);
            seen.words.extend(now.words);
            seen.pictures.extend(now.pictures);
        }
        all.insert(name.to_string(), seen);
    };
    page(kit, "the lobby", LONG, &mut |_| {});
    page(kit, "the Games menu", PAGE, &mut |a| a.poker.casino.games_menu = true);
    for (name, tab) in [("the VIP Club", Tab::Vip), ("the leaderboard", Tab::Leaderboard), ("my profile", Tab::Me), ("the staff's page", Tab::Staff), ("the store", Tab::Store)] {
        page(kit, name, LONG, &mut |a| a.poker.tab = tab);
    }
    let purse = kit.view(|s| s.poker.store.as_ref().map(|v| v.purse.clone())).unwrap_or_default();
    page(kit, "the album", LONG, &mut |a| {
        a.poker.tab = Tab::Store;
        a.poker.casino.store.album = Some(super::album::Open::new(&purse));
    });
    page(kit, "everybody", LONG, &mut |a| a.poker.cast.all = true);
    page(kit, "a new table", PAGE, &mut |a| a.poker.new_table = Some(NewTable { name: "Mine".into(), ..Default::default() }));
    page(kit, "a poker table", PAGE, &mut |a| a.poker.table = Some(table));
    page(kit, "sitting down there", PAGE, &mut |a| (a.poker.table, a.poker.buy_in) = (Some(table), Some((table, 0, 2_000))));
    for game in Game::ALL {
        if game != Game::Reels {
            page(kit, &format!("{game:?}"), PAGE, &mut |a| a.poker.casino.game = Some(game));
        }
    }
    // (The twelve that some of them were made from are still there for whoever's on their page.)
    for machine in 0..12 {
        page(kit, &format!("the older {}", casino::reels_key(machine)), PAGE, &mut |a| (a.poker.casino.game, a.poker.casino.reels.machine) = (Some(Game::Reels), machine));
    }
    for (i, m) in rules::MACHINES.iter().enumerate() {
        page(kit, m.name, PAGE, &mut |a| a.show_open(rules::FIRST + i as u8));
        for tab in [InfoTab::Description, InfoTab::GameStats, InfoTab::Mine, InfoTab::Challenges] {
            page(kit, &format!("{}, its {tab:?}", m.name), LONG, &mut |a| {
                a.show_open(rules::FIRST + i as u8);
                a.poker.casino.info = Some(tab);
            });
        }
    }
    all
}

/// A picture on a slot that has a character's word for a name (theirs are written "Bones", "The Raven", "The Phoenix"): somebody else's bones, birds on other slots' reels.
const PICTURES: [&str; 4] = ["The bones", "The raven", "The ravens", "The phoenix"];
/// The pot Pyr Sevens has had since long before there was anybody to play as.
const POT: &str = "the phoenix jackpot";
/// Blackjack's achievement that's called what the witch's slot is called.
const AT_BLACKJACK: (&str, &str) = ("Double Trouble", "Split at blackjack and win every hand.");

/// What there is of somebody on a page: their name, their picture, and the slot they host, by its name and its pictures.
fn traces(who: &Avatar, seen: &Seen) -> Vec<String> {
    let mut found: Vec<String> = seen.pictures.iter().filter(|p| **p == format!("cast-{}", who.key)).map(|p| format!("the picture {p}")).collect();
    // (With what's written round it: where that is.)
    let says = |name: &str| {
        let name = name.to_lowercase();
        let round = |i: usize, n: usize| &seen.words[i.saturating_sub(n)..(i + n + 1).min(seen.words.len())];
        let there = |i: usize| format!("{:?} among {:?}", seen.words[i], round(i, 5));
        let theirs = |i: &usize| {
            let w = &seen.words[*i];
            let another = PICTURES.contains(&w.as_str()) || w == AT_BLACKJACK.0 && round(*i, 2).iter().any(|w| w == AT_BLACKJACK.1);
            !another && w.to_lowercase().replace(POT, "").contains(&name)
        };
        (0..seen.words.len()).filter(theirs).map(there).collect::<Vec<_>>()
    };
    found.extend(says(who.name));
    if let Some(m) = roster::hosts(who.key).and_then(|id| rules::MACHINES.iter().find(|m| m.id == id)) {
        let tile = format!("tile-{}", m.id);
        let poster = super::floor::poster(&tile);
        found.extend(seen.pictures.iter().filter(|p| **p == tile || **p == poster).map(|p| format!("the picture {p}")));
        found.extend(says(m.name));
    }
    found.sort();
    found.dedup();
    found
}

/// (Dec 31) Somebody's taken out, or put back, right after the lobby was asked for, as an open page does now and then: the newer of the two stays, every time. (An answer was taken in by a task of
/// its own, so the lobby from before came last now and then: they were on the page again till anybody did anything.)
#[test]
fn whats_newer_stays() {
    let kit = Kit::new("newer");
    let mut older = Vec::new();
    for n in 1..=60 {
        let on = n % 2 == 0;
        kit.asks(ToServer::Lobby);
        kit.asks(ToServer::Cms { req: CmsReq::Cast { key: "fox".into(), on } });
        kit.until("an answer", |s| s.poker.cms.done.len() == n);
        // (Whatever was still on its way has been taken in by then. And no faster than the server lets anybody ask.)
        std::thread::sleep(std::time::Duration::from_millis(100));
        if kit.view(|s| s.poker.cast.is_out("fox")) == on {
            older.push(n);
        }
    }
    assert!(older.is_empty(), "the older one stayed {} times of 60: {older:?}", older.len());
}

#[test]
fn whoevers_out_leaves_no_trace() {
    let everybody = Roster::default().everybody().to_vec();
    let parts: Vec<Vec<&'static Avatar>> = (0..4).map(|n| everybody.iter().skip(n).step_by(4).copied().collect()).collect();
    let found: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = parts.iter().enumerate().map(|(n, part)| scope.spawn(move || of_these(n, part))).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(found.is_empty(), "{} traces:\n{}", found.len(), found.join("\n"));
}

fn of_these(n: usize, part: &[&'static Avatar]) -> Vec<String> {
    let mut kit = Kit::new(&format!("traces{n}"));
    let table = set_out(&mut kit, part);
    // (Twice: what a page asks for as it opens is there the next time.)
    tour(&mut kit, table);
    std::thread::sleep(std::time::Duration::from_secs(4));
    let before = tour(&mut kit, table);
    let mut found = Vec::new();
    for who in part {
        // (They're there to be found, to begin with: by name and by picture.)
        let there = &before["everybody"];
        assert!(there.says(who.name) && there.pictures.contains(&format!("cast-{}", who.key)), "{} isn't there to begin with", who.name);
        // (Their slot's where I was last, and where I've just earned what there is to earn on it; with somebody's win there, on the board and on the banner.)
        if let Some((i, old)) = slot_of(who.key) {
            let (key, on) = (casino::reels_key(rules::FIRST + i as u8), rules::MACHINES[i].name);
            assert!(!traces(who, &before["the lobby"]).is_empty() && before["the lobby"].words.iter().any(|w| w.contains("Theo won") && w.contains(on)), "{on} isn't there to begin with: {:?}", before["the lobby"].words);
            kit.app.casino_recent = std::iter::once(key.clone()).chain(old.map(|(k, _)| k)).collect();
            for n in super::news::of_gains(&GainsView { achievements: vec![rules::feats::of(rules::FIRST + i as u8).unwrap().into()], ..Default::default() }, &[]) {
                assert!(n.about.contains(on), "{n:?}");
                kit.app.poker.news.tell(n, Default::default());
            }
            kit.app.poker.casino.win_banner = Some(super::cheer::WinBanner { since: std::time::Instant::now(), text: format!("Theo just won 91,250 on {on}"), key, cheer: 0 });
        }
        // I play as them, and out they go.
        kit.asks_till(&format!("I'm {}", who.name), ToServer::Equip { id: format!("{}{}", avatars::EQUIP, who.key) }, |s| s.poker.me.as_ref().is_some_and(|m| m.avatar.as_deref() == Some(who.key)));
        let out = ToServer::Cms { req: CmsReq::Cast { key: who.key.into(), on: false } };
        kit.asks_till(&format!("{} is out", who.name), out, |s| s.poker.cast.is_out(who.key) && s.poker.me.as_ref().is_some_and(|m| m.avatar.as_deref() == Some("")));
        // (What's been done since is on the staff's page: that asks for its list as it's opened, and the one from before said nothing of it, whatever the server put in the next.)
        let since = format!("the pages since: {}", part.iter().position(|a| a.key == who.key).unwrap());
        let me = kit.view(|s| s.me.as_ref().unwrap().user_id.clone());
        kit.asks(ToServer::Cms { req: CmsReq::Adjust { uid: me, delta: 1, note: since.clone() } });
        kit.asks_till("the staff's page as it is now", ToServer::Staff, |s| s.poker.staff.as_ref().is_some_and(|v| v.owner && v.log.iter().any(|l| l.what.contains(&since))));
        let all = tour(&mut kit, table);
        assert!(all["the staff's page"].words.iter().any(|w| w.contains(&since)), "the staff's page isn't as it is now: {:?}", all["the staff's page"].words);
        for (page, seen) in &all {
            found.extend(traces(who, seen).into_iter().map(|t| format!("{} on {page}: {t}", who.name)));
        }
        // (Whoever's at their slot as it closes is told so, and somebody on an older Pyr, which still shows it, asks for a spin there: neither hears which it was, nor whose.)
        if let Some(i) = roster::hosts(who.key).and_then(|id| rules::MACHINES.iter().position(|m| m.id == id)) {
            let machine = rules::FIRST + i as u8;
            (kit.app.poker.news, kit.app.poker.casino.info) = (Default::default(), None);
            kit.app.show_open(machine);
            let (mut told, mut asked, end) = (Seen::default(), None, std::time::Instant::now() + PATIENCE);
            while !(told.says("the slot you were on") && told.says("that slot is closed")) {
                assert!(std::time::Instant::now() < end, "{}: nobody's told that their slot is closed: {:?}", who.name, told.words.iter().collect::<std::collections::BTreeSet<_>>());
                // (Asked for again till it's heard: the server says no to too much in too short a time, as in `Kit::asks_till`.)
                if asked.is_none_or(|at: std::time::Instant| at.elapsed().as_millis() > 400) {
                    asked = Some(std::time::Instant::now());
                    let commit = kit.view(|s| s.poker.casino.commit.unwrap());
                    kit.app.engine.casino_play(&kit.key, commit, casino::Bet::Show(rules::Bet { machine, bet: 20, play: 0, kept: 0 }));
                }
                let now = kit.casino(PAGE);
                told.words.extend(now.words);
                told.pictures.extend(now.pictures);
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            found.extend(traces(who, &told).into_iter().map(|t| format!("{} as their slot closes: {t}", who.name)));
        }
        // (There's somebody at every table all along: whoever's bot was them is somebody else.)
        for (page, least) in [("a poker table", 8), ("Blackjack", 1), ("Baccarat", 1), ("Roulette", 1), ("Craps", 1)] {
            let faces = all[page].pictures.iter().filter(|p| p.starts_with("cast-")).count();
            assert!(faces >= least, "{} is out, and there are {faces} at {page}", who.name);
        }
        // (In the control room they still are, to be put back.)
        kit.app.poker.cast.leave();
        (kit.app.poker.casino.game, kit.app.poker.casino.info, kit.app.poker.tab, kit.app.poker.cms.page) = (None, None, Tab::Cms, CmsPage::Cast);
        let seen = (0..3).map(|_| kit.casino(LONG)).last().unwrap();
        assert!(seen.says(who.name) && seen.pictures.contains(&format!("cast-{}", who.key)), "{} isn't in the control room: {:?}", who.name, seen.words.iter().take(40).collect::<Vec<_>>());
        // And back, as they were: I'm them again, and there's nobody more or less than there was.
        let back = ToServer::Cms { req: CmsReq::Cast { key: who.key.into(), on: true } };
        kit.asks_till(&format!("{} is back", who.name), back, |s| !s.poker.cast.is_out(who.key) && s.poker.me.as_ref().is_some_and(|m| m.avatar.as_deref() == Some(who.key)));
    }
    // (I'm nobody again, as I was at first: then the lobby asks me who I'd like to be.)
    kit.asks_till("I'm myself", ToServer::Equip { id: avatars::EQUIP.into() }, |s| s.poker.me.as_ref().is_some_and(|m| m.avatar.as_deref() == Some("")));
    let after = tour(&mut kit, table);
    for page in ["everybody", "the album", "the Games menu"] {
        assert_eq!(before[page].pictures, after[page].pictures, "{page}");
    }
    found
}
