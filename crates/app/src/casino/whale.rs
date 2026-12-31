//! (0.18.1) Since a spin may take ten million chips, there are people with thousands of millions: whatever somebody has, has won, or has coming to them, every page of the casino says it whole. Each page is drawn
//! as the app draws it, in windows of the sizes people have, by a real server (`kit`) with somebody that rich on it, and looked through: no two words lie on each other, none is under a button, none is cut off.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use eframe::egui::{Rect, Vec2, vec2};
use pyr_engine::poker::TableLive;
use pyr_poker::bots::Level;
use pyr_poker::cards::parse_cards;
use pyr_poker::casino::{self, Game, show as rules};
use pyr_poker::game::{Action, Event, Rules, Street, Variant};
use pyr_poker::levels;
use pyr_poker::net::{BigWin, BuyIn, CmsReq, PeriodStats, ToServer};
use pyr_poker::progress::CasinoStats;

use super::info::{InfoTab, StatsTab};
use crate::app::PyrApp;
use crate::kit::{Kit, Seen};
use crate::poker::cms::CmsPage;
use crate::poker::{NewTable, Tab};

/// The casino's page in a window of 1440×900 and of 1920×1032 at 150%, in one of 2400×1500, and in one that fills a big screen.
const PAGES: [Vec2; 4] = [vec2(648.0, 576.0), vec2(968.0, 664.0), vec2(1290.0, 976.0), vec2(2248.0, 1368.0)];
/// All of a page that's scrolled, at once.
const LONG: f32 = 9_000.0;

/// Somebody has `chips`, and has played with as much; and so have others, a little more and a little less.
fn riches(kit: &mut Kit, chips: u64) {
    let me = kit.view(|s| s.me.as_ref().unwrap().user_id.clone());
    let hub = kit.server.hub.clone();
    let day = pyr_proto::now_ms() as u64 / 86_400_000;
    let keys: Vec<String> = Game::ALL.iter().filter(|g| **g != Game::Reels).map(|g| g.id().to_string()).chain((0..rules::FIRST + rules::MACHINES.len() as u8).map(casino::reels_key)).collect();
    for (uid, name, of) in [(me.as_str(), "", 100), ("theo", "Theo", 170), ("juno", "Juno", 90), ("wren", "Wren", 40)] {
        if !name.is_empty() {
            let _ = hub.db.insert_user(uid, name, pyr_proto::control::Role::Member);
        }
        pyr_server::poker::Poker::record_for_tests(&hub, uid, |rec| {
            (rec.chips, rec.xp, rec.biggest_pot, rec.hands, rec.hands_won) = (chips / 100 * of + 8, levels::xp_for(45), chips / 3, 123_456, 23_456);
            (rec.ember_x100, rec.ember_week_x100, rec.ember_week, rec.weekly_ready) = (chips * 3, chips * 2, levels::week(day), chips / 40);
            for k in &keys {
                rec.casino.insert(k.clone(), CasinoStats { rounds: 1_234_567, wagered: chips * 600, paid: chips * 594, best_win: chips * 40, best_multiple_x100: 1_000_000 });
            }
        });
    }
    // (And the house's own books: what's been bet on each game, and the biggest wins there.)
    let won = |key: &str, name: &str| BigWin { name: name.into(), game: Game::Reels, wagered: 100_000_000, paid: chips * 40, what: "a spin on Fortune of Asgard".into(), at_ms: pyr_proto::now_ms() as u64, key: key.into(), cheer: 0, extra: Default::default() };
    for k in &keys {
        let _ = hub.db.set_meta(&format!("casino_all:{k}"), &serde_json::to_string(&PeriodStats { rounds: 12_345_678, wagered: chips * 900, paid: chips * 890, ..Default::default() }).unwrap());
        for list in ["casino_big:", "casino_lucky:"] {
            let _ = hub.db.set_meta(&format!("{list}{k}"), &serde_json::to_string(&["Theo", "Juno", "Mara"].map(|n| won(k, n))).unwrap());
        }
    }
    let asgard = casino::reels_key(rules::FIRST + rules::MACHINES.iter().position(|m| m.id == "asgard").unwrap() as u8);
    pyr_server::poker::Poker::big_wins_for_tests(&hub, &["Theo", "Juno", "Mara"].map(|n| won(&asgard, n)));
    // (And I hear of it: a gift from the control room tells me what I have, and each page asks for its own.)
    let gift = ToServer::Cms { req: CmsReq::Adjust { uid: me, delta: 992, note: "to round it off".into() } };
    kit.asks_till("I'm rich", gift, |s| s.poker.me.as_ref().is_some_and(|m| m.chips >= chips));
    kit.asks_till("everybody's chips are counted", ToServer::Leaderboard, |s| s.poker.leaderboard.as_ref().is_some_and(|l| l.len() >= 4 && l[0].chips > chips));
    kit.asks(ToServer::Casino { req: pyr_poker::net::CasinoReq::Open });
    kit.until("who's won what", |s| s.poker.casino.big_wins.first().is_some_and(|w| w.paid == chips * 40));
}

/// A page, once whatever was on its way there is there.
fn page(kit: &mut Kit, size: Vec2, opens: &dyn Fn(&mut PyrApp)) -> Seen {
    let mut seen = Seen::default();
    for frame in 0..8 {
        let p = &mut kit.app.poker;
        (p.table, p.tourney, p.new_table, p.buy_in, p.tab, p.board_chips) = (None, None, None, None, Tab::Floor, false);
        (p.casino.game, p.casino.info, p.casino.games_menu, p.casino.store.album) = (None, None, false, None);
        // (What's just happened is told over a page for a moment, and that's as it's meant.)
        (p.news, p.burst, p.banner, p.knockouts) = Default::default();
        (p.casino.owed, p.casino.win_banner, p.casino.gain, p.cms.page) = (None, None, None, CmsPage::Overview);
        p.cast.leave();
        opens(&mut kit.app);
        // (Drawn as many times its size as Pyr draws it in a window of that size: a table that needs more room than there is has it, and is seen smaller.)
        let by = kit.app.casino_by(size);
        seen = kit.casino(size / by);
        if frame < 5 {
            kit.later(1.5);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    seen
}

/// What's wrong on it.
fn faults(seen: &Seen, scrolls: bool) -> Vec<String> {
    let on = |a: Rect, b: Rect| {
        let both = a.intersect(b);
        both.width() > 1.5 && both.height() > 1.5
    };
    let mut found = Vec::new();
    for (i, (a, ar)) in seen.at.iter().enumerate() {
        for (b, br) in &seen.at[i + 1..] {
            // (A shadow, or the light edge under letters pressed into gold, is the same word a point away.)
            if on(*ar, *br) && !(a == b && (ar.center() - br.center()).length() < 4.0) {
                found.push(format!("{a:?} {ar:.0?} and {b:?} {br:.0?} lie on each other"));
            }
        }
        for p in &seen.plates {
            if on(*ar, *p) && !p.expand(2.0).contains_rect(*ar) {
                found.push(format!("{a:?} {ar:.0?} is half on a button {p:.0?}"));
            }
        }
    }
    // (Where a page or a window's list is scrolled, the edge of it goes through whatever's there; all of a page at once has none.)
    found.extend(seen.cut.iter().chain(seen.half.iter().filter(|_| !scrolls)).map(|(w, r)| format!("{w:?} {r:.0?} is cut off")));
    found
}

#[test]
fn whatever_somebody_has_is_read_whole() {
    let mut kit = Kit::new("whale");
    let found = looked_through(&mut kit, 100);
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// And with bigger letters (the casino's Size button). (By hand: it's five times the pages.)
#[test]
#[ignore = "by hand: minutes"]
fn bigger_letters_are_read_whole_too() {
    let mut found = Vec::new();
    for percent in [115, 130, 150, 175, 200] {
        let mut kit = Kit::new(&format!("whale{percent}"));
        kit.app.casino_size = percent;
        let some = looked_through(&mut kit, percent);
        println!("{percent}%: {} faults", some.len());
        found.extend(some);
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// Every page of the casino, with somebody rich and somebody very rich there: what's wrong on them.
fn looked_through(kit: &mut Kit, percent: u16) -> Vec<String> {
    let table = super::traces::set_out(kit, &[]);
    let mut found = Vec::new();
    for chips in [2_140_002_000, 2_500_000_000_000] {
        riches(kit, chips);
        for size in PAGES {
            let long = vec2(size.x, LONG);
            let mut look = |kit: &mut Kit, name: &str, size: Vec2, opens: &dyn Fn(&mut PyrApp)| {
                println!("{name}, {:.0} wide at {percent}%, with {chips}", size.x);
                let seen = page(kit, size, opens);
                assert!(seen.at.len() > 3, "there's nothing on {name}: {:?}", seen.words);
                found.extend(faults(&seen, size.y < LONG).into_iter().map(|f| format!("{name}, {:.0} wide at {percent}%, with {chips}: {f}", size.x)));
            };
            look(kit, "the lobby", long, &|_| {});
            for (name, tab) in [("the VIP Club", Tab::Vip), ("the leaderboard", Tab::Leaderboard), ("my profile", Tab::Me), ("the staff's page", Tab::Staff), ("the store", Tab::Store)] {
                look(kit, name, long, &|a| a.poker.tab = tab);
            }
            look(kit, "the richest", long, &|a| (a.poker.tab, a.poker.board_chips) = (Tab::Leaderboard, true));
            for cms in [CmsPage::Overview, CmsPage::Players, CmsPage::Log, CmsPage::Announce, CmsPage::Face, CmsPage::Cast, CmsPage::Access] {
                look(kit, &format!("the control room's {cms:?}"), long, &|a| (a.poker.tab, a.poker.cms.page) = (Tab::Cms, cms));
            }
            look(kit, "a new table", size, &|a| a.poker.new_table = Some(NewTable { name: "Mine".into(), ..Default::default() }));
            look(kit, "a poker table", size, &|a| a.poker.table = Some(table));
            look(kit, "sitting down there", size, &|a| (a.poker.table, a.poker.buy_in) = (Some(table), Some((table, 0, 2_000))));
            for game in Game::ALL {
                if game != Game::Reels {
                    look(kit, &format!("{game:?}"), size, &|a| a.poker.casino.game = Some(game));
                }
            }
            for i in [0, 13] {
                let machine = rules::FIRST + i;
                let name = rules::MACHINES[i as usize].name;
                look(kit, name, size, &|a| a.show_open(machine));
                let of_all = [StatsTab::Statistics, StatsTab::BigWins, StatsTab::LuckyWins].map(|t| (InfoTab::GameStats, t));
                for (tab, stats) in [InfoTab::Description, InfoTab::Mine, InfoTab::Challenges].map(|t| (t, StatsTab::Statistics)).into_iter().chain(of_all) {
                    look(kit, &format!("{name}, its {tab:?} ({stats:?})"), size, &|a| {
                        a.show_open(machine);
                        (a.poker.casino.info, a.poker.casino.info_stats) = (Some(tab), stats);
                    });
                }
            }
        }
    }
    found
}

/// A poker table with a bot on every seat but the first.
fn a_table(kit: &Kit, rules: Rules) -> u64 {
    let others = rules.seats - 1;
    kit.asks(ToServer::Create { name: "The Kitchen".into(), rules: rules.clone(), bots: (1..=others).map(|i| (i, Level::Regular)).collect(), buy_in: BuyIn::default(), who: Vec::new() });
    kit.until("a table full of bots", |s| s.poker.tables.values().last().is_some_and(|t| t.view.rules == rules && t.view.seats.iter().flatten().count() >= others));
    kit.view(|s| *s.poker.tables.keys().last().unwrap())
}

/// A table as it is so long after a hand was won at it: the board there, what they'd `shown` who were in it to the end, and who won each of the pots, the main one
/// first (their seat, how much of it, and with what).
fn hand_over(t: &TableLive, ago: f32, shown: &[(usize, &str)], pots: &[(usize, u64, &str)]) -> TableLive {
    let since = |more: f32| Instant::now() - Duration::from_secs_f32(ago + more);
    let cards = |s: &str| parse_cards(s).expect("cards");
    let (mut t, board) = (t.clone(), cards("AhTh4h9s2h"));
    for (i, s) in t.view.seats.iter_mut().enumerate() {
        let Some(s) = s else { continue };
        let has = shown.iter().find(|x| x.0 == i);
        (s.bet, s.in_hand, s.folded, s.all_in, s.sitting_out) = (0, true, has.is_none(), false, false);
        s.cards = has.map_or(Vec::new(), |x| cards(x.1));
    }
    t.dealt.clone_from(&t.view.seats);
    let v = &mut t.view;
    (v.hand, v.street, v.to_act, v.legal, v.pot, v.board) = (Some(128), Some(Street::River), None, None, 0, board.clone());
    (t.clock, t.rabbit, t.ended_at) = (None, None, Some(since(0.0)));
    t.says.clear();
    t.emotes.clear();
    t.events = vec![(since(8.0), Event::Street { street: Street::River, cards: board.clone(), board })];
    t.events.extend(shown.iter().map(|(seat, c)| (since(2.0), Event::Shown { seat: *seat, cards: cards(c), hand: "shown".into() })));
    let won = |(i, (seat, chips, hand)): (usize, &(usize, u64, &str))| Event::Won { pot: i, seats: vec![*seat], amounts: vec![*chips], hand: Some(hand.to_string()), best: Vec::new() };
    t.events.extend(pots.iter().enumerate().map(|p| (since(0.0), won(p))));
    t
}

/// The end of a hand can be read, with side pots too. The hand that won is said in the middle of the cloth, once, the main pot's, and the room's name, which is printed there, makes way for it and comes back
/// (the check above came on "PYR CASINO" under "Two Pair, Nines and Threes" by chance, after a dozen times that it didn't); and whoever won more than one of the pots has one sum over them.
#[test]
fn the_hand_that_won_can_be_read() {
    let mut kit = Kit::new("won");
    let table = a_table(&kit, Rules::holdem(10, 20, 9));
    // (Its next hand would come in between: it's closed, and there again as it was whenever it's looked at.)
    let still = kit.view(|s| s.poker.tables[&table].clone());
    kit.asks(ToServer::Close { table });
    kit.until("the table's closed", |s| !s.poker.tables.contains_key(&table));
    let (won, side, room) = ("Flush, Ace high", "Pair of Tens", "Campfire \u{b7} ");
    let shown = [(2, "Kh3h"), (5, "Tc5d")];
    let both: &[(usize, u64, &str)] = &[(2, 40_500, won), (2, 9_000, won)];
    let each: &[(usize, u64, &str)] = &[(2, 40_500, won), (5, 9_000, side)];
    for size in PAGES {
        // (By the real clock: it goes on while a page is laid out.)
        for (pots, ago) in [both, each].into_iter().flat_map(|pots| [0.6, 2.5, 4.4, 6.4].map(|ago| (pots, ago))) {
            let seen = page(&mut kit, size, &|a| {
                a.poker.table = Some(table);
                a.engine.shared.state.write().servers[0].poker.tables.insert(table, hand_over(&still, ago, &shown, pots));
            });
            let what = format!("{:.0} wide, {ago} s after {pots:?}", size.x);
            // (And what each of them had is on their plate.)
            let times = |words: &str| seen.words.iter().filter(|w| *w == words).count();
            assert_eq!((times(won), times(side)), (1 + (ago < 6.0) as usize, 1), "{what}: {:?}", seen.words);
            let sums: BTreeSet<&str> = seen.words.iter().filter(|w| w.strip_prefix('+').is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))).map(String::as_str).collect();
            let should = if pots == both { BTreeSet::from(["+49,500"]) } else { BTreeSet::from(["+40,500", "+9,000"]) };
            assert!(!(1.9..6.0).contains(&ago) || sums == should, "{what}: {sums:?}");
            // (On a small page there's no room for it between the board and my cards.)
            let print = seen.words.iter().any(|w| w.starts_with(room));
            assert!(if ago < 6.0 { !print } else { print || size.x < 1200.0 }, "{what}, the room's name is there: {print}");
            let found = faults(&seen, false);
            assert!(found.is_empty(), "{what}:\n{}", found.join("\n"));
        }
    }
}

/// An evening of poker, played: nine at a table with small stakes, then six at an Omaha one with big ones. I'm on one of the seats, checking and calling, and put it all in every fourth hand; the others play as they do.
/// Every page there is, with letters of three sizes, is looked at over and over all the while, and whatever's on something else there is said once, with how often it was. (Not all of it is wrong: chips fly, and
/// cards turn over. What's there often is to be looked at.)
#[test]
#[ignore = "by hand: five minutes"]
fn an_evening_of_poker() {
    let mut kit = Kit::new("evening");
    riches(&mut kit, 2_140_002_000);
    let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let (mut pages, mut hands) = (0, BTreeSet::new());
    let omaha = Rules { variant: Variant::Omaha, ..Rules::holdem(500_000, 1_000_000, 6) };
    for (rules, chips) in [(Rules::holdem(10, 20, 9), 2_000), (omaha, 100_000_000)] {
        let table = a_table(&kit, rules);
        kit.asks_till("I've sat down", ToServer::Sit { table, seat: 0, chips }, |s| s.poker.tables[&table].view.my_seat == Some(0));
        let start = Instant::now();
        let (mut last, mut turn, mut broke) = (start, None::<(u64, usize, Instant, bool)>, start);
        while start.elapsed() < Duration::from_secs(150) {
            let (now, chips_left) = kit.view(|s| {
                let t = &s.poker.tables[&table];
                hands.extend(t.view.hand.map(|h| (table, h)));
                let mine = t.view.legal.filter(|_| t.view.to_act == Some(0));
                (t.view.hand.zip(mine).map(|(hand, legal)| (hand, t.events.len(), legal)), t.view.seats[0].as_ref().is_some_and(|m| m.stack > 0 || m.in_hand))
            });
            turn = match (now, turn) {
                (None, _) => None,
                // (Not at once: what there is to press is looked at as well.)
                (Some((hand, n, legal)), Some((h, m, since, done))) if (h, m) == (hand, n) => {
                    let ready = !done && since.elapsed() > Duration::from_millis(700);
                    if ready {
                        let action = if hand % 4 == 0 { Action::AllIn } else if legal.can_check { Action::Check } else { Action::Call };
                        kit.asks(ToServer::Act { table, hand, action });
                    }
                    Some((h, m, since, done || ready))
                }
                (Some((hand, n, _)), _) => Some((hand, n, Instant::now(), false)),
            };
            if chips_left {
                broke = Instant::now();
            } else if broke.elapsed() > Duration::from_secs(6) {
                kit.asks(ToServer::TopUp { table, chips });
                kit.asks(ToServer::SitOut { table, out: false });
                broke = Instant::now();
            }
            kit.later(last.elapsed().as_secs_f64());
            last = Instant::now();
            for (size, percent) in PAGES.into_iter().flat_map(|size| [100, 150, 200].map(|p| (size, p))) {
                kit.app.casino_size = percent;
                let p = &mut kit.app.poker;
                p.table = Some(table);
                (p.news, p.burst, p.banner, p.knockouts) = Default::default();
                let by = kit.app.casino_by(size);
                let seen = kit.casino(size / by);
                pages += 1;
                for f in faults(&seen, false) {
                    // (The same thing somewhere else, or with another number in it, is the same thing.)
                    let what: String = f.split("[[").enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once("]]").map_or("", |x| x.1) }).collect();
                    let what: String = what.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
                    found.entry(format!("{:.0} wide at {percent}%: {what}", size.x)).or_insert_with(|| (0, f)).0 += 1;
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        kit.asks(ToServer::Stand { table });
    }
    let mut all: Vec<_> = found.into_iter().collect();
    all.sort_by_key(|x| std::cmp::Reverse(x.1.0));
    println!("{pages} pages in {} hands, {} kinds of things on something else", hands.len(), all.len());
    for (what, (times, one)) in &all {
        println!("{times:>5} x {what}\n          {one}");
    }
}
