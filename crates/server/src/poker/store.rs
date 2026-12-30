//! The casino's store (see `pyr_poker::store`), on the server: who's let in, what's taken and what's given. All of it's in one piece: a record's read, changed
//! and written back under the poker lock, so nothing's paid for and not given, or given twice.

use std::collections::HashMap;

use pyr_poker::fair::commit;
use pyr_poker::net::{ToApp, ToServer};
use pyr_poker::store::{self, CHIPS, Good, LUX, Opened, Price, Purse, StoreView};

use super::{Poker, State, progress_chips};
use crate::hub::Hub;

/// The house's seed for the next thing each person opens. (Kept while the server runs: they're shown a new one's fingerprint when it's started again.)
#[derive(Default)]
pub struct StoreState {
    seeds: HashMap<String, [u8; 32]>,
}

fn secret() -> [u8; 32] {
    let mut s = [0u8; 32];
    getrandom::getrandom(&mut s).expect("the system's random numbers");
    s
}

impl StoreState {
    /// What it was shown as is over, for everybody: whatever's clicked on next is shown as it is now, and nothing's opened with it.
    pub(super) fn shown_anew(&mut self) {
        self.seeds.clear();
    }

    fn seed(&mut self, uid: &str) -> [u8; 32] {
        *self.seeds.entry(uid.to_string()).or_insert_with(secret)
    }
}

impl Poker {
    /// Who's served in it: while it's a test, the casino's owner alone, at home. (Not every server's: anybody can start one, and there's Lux for nothing in here.)
    pub fn in_the_store(hub: &Hub, uid: &str) -> bool {
        Self::is_home(hub) && Self::is_owner(hub, uid)
    }

    pub(super) fn store_req(&self, hub: &Hub, st: &mut State, uid: &str, msg: ToServer) -> Result<Option<ToApp>, String> {
        if !Self::in_the_store(hub, uid) {
            return Err("the store isn't open yet".into());
        }
        let (mut rec, held) = hub.db.poker_record(uid);
        let (mut opened, mut stale) = (None, None);
        let here = Self::roster(hub);
        let people = here.people();
        let ours = store::edition(&people);
        match msg {
            // (A click that's been seen to: what was opened with it once more, for whoever's never heard. Nothing's paid.)
            ToServer::StoreBuy { once, .. } if rec.store.has_had(once) => opened = rec.store.last.clone().filter(|o| o.once == once),
            ToServer::StoreBuy { edition, .. } if edition != ours => {
                return Err(if edition < ours { "there's more in the store than this Pyr knows: update Pyr, and it's yours to open".into() } else { "this server's store is an older one than your Pyr's: it has to be updated first".into() });
            }
            ToServer::StoreBuy { what, once, seed: mine, commit: shown, price, .. } => {
                let good = Good::from_id(&what).ok_or("the store doesn't have that")?;
                // (Won or bought, it's theirs.)
                let theirs: Vec<&str> = rec.unlocked().iter().map(|c| c.id).collect();
                if matches!(good, Good::Look(w) if theirs.contains(&w.id)) {
                    return Err("you have that already".into());
                }
                let price_now = good.price_for(&rec.store);
                if shown != commit(&st.store.seed(uid)) || price != price_now {
                    // (It isn't as it was shown any more: nothing's sold, and here's how it is.)
                    stale = Some(once);
                } else {
                let lux = match price_now {
                    // (For money: a test. Nothing's charged, by anybody, anywhere.)
                    Price::Cents(_) => 0,
                    Price::Lux(n) if rec.store.lux < n => return Err(format!("that's {} Lux, and you have {}", progress_chips(n), progress_chips(rec.store.lux))),
                    Price::Lux(n) => n,
                };
                rec.store.lux -= lux;
                match good {
                    Good::Lux(i) => rec.store.lux = rec.store.lux.saturating_add(LUX[i].1),
                    Good::Chips(i) => {
                        rec.chips = rec.chips.saturating_add(CHIPS[i].1);
                        rec.store.chips = rec.store.chips.saturating_add(CHIPS[i].1);
                    }
                    Good::Look(w) => {
                        rec.gifts.insert(w.id.to_string());
                    }
                    Good::Chest(_) | Good::Pack(_) => {
                        let (house, nth, first) = (st.store.seed(uid), rec.store.opened, good.is_first(&rec.store));
                        let of = good.opened_as(first).ok_or("the store doesn't have that")?;
                        let things = store::open(of, store::seed(&house, &mine, nth), &people);
                        rec.store.opened += 1;
                        rec.store.first |= first;
                        let gifts = &mut rec.gifts;
                        let (chips, things) = store::give(&mut rec.store, &mut |id| !gifts.insert(id.to_string()) || theirs.contains(&id), things);
                        rec.chips = rec.chips.saturating_add(chips);
                        rec.store.chips = rec.store.chips.saturating_add(chips);
                        // (It's been shown: the next one has another.)
                        st.store.seeds.insert(uid.to_string(), secret());
                        opened = Some(Opened { what: what.clone(), once, nth, first, things, house, mine });
                        rec.store.last = opened.clone();
                    }
                }
                rec.store.note(what, lux, pyr_proto::now_ms(), once);
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
                }
            }
            ToServer::StoreFour { who, finish } => {
                rec.store.four_of_a_kind(&who, finish)?;
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            }
            ToServer::StoreSeen if !rec.store.fresh.is_empty() => {
                // (Whoever's out of the cast wasn't there to be looked at.)
                rec.store.fresh.retain(|k| here.is_out(k));
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
        let me = Self::view(hub, uid, &rec, st.held(uid));
        let prices = Good::all().map(|g| (g.id(), g.price_for(&rec.store))).collect();
        // (What was opened last is told when it's asked for, not every time.)
        let view = StoreView { purse: Purse { last: None, ..rec.store }, prices, commit: commit(&st.store.seed(uid)), opened, stale, people };
        hub.send_poker(uid, ToApp::Record { me, gains: None });
        Ok(Some(ToApp::Store { view }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use pyr_poker::fair::seed_from;
    use pyr_poker::store::{Asked, CHESTS, EDITION, Finish, Rarity, Thing};
    use pyr_proto::control::Role;

    fn hub() -> std::sync::Arc<Hub> {
        let dir = std::env::temp_dir().join(format!("pyr-store-test-{}", std::process::id()));
        Hub::new(Db::open_in_memory().unwrap(), [0; 32], "127.0.0.1".into(), 1, dir)
    }

    /// The casino's home, and its owner in it.
    fn home() -> std::sync::Arc<Hub> {
        let hub = hub();
        let _ = hub.poker.home_for_tests.set(hub.fingerprint);
        hub.db.insert_user("blue", "Blue", Role::Owner).unwrap();
        hub
    }

    fn ask(hub: &Hub, uid: &str, msg: ToServer) -> Result<StoreView, String> {
        match hub.poker.handle(hub, uid, false, msg)? {
            Some(ToApp::Store { view }) => Ok(view),
            other => Err(format!("{other:?}")),
        }
    }

    /// One of its goods asked for as `v` shows it.
    fn asked(v: &StoreView, what: &str, once: u64) -> Asked {
        Asked::of(Good::from_id(what).unwrap(), v, once, seed_from(once)).unwrap()
    }

    fn click(a: &Asked) -> ToServer {
        ToServer::StoreBuy { what: a.what.clone(), once: a.once, seed: a.mine, commit: a.commit, price: a.price, edition: EDITION }
    }

    /// Looked at, and bought.
    fn buy(hub: &Hub, what: &str, once: u64) -> Result<StoreView, String> {
        let v = ask(hub, "blue", ToServer::Store)?;
        ask(hub, "blue", click(&asked(&v, what, once)))
    }

    /// (0.18.1) Somebody's taken out of the casino's cast: they're in no pack from then on, and my Pyr finds the house as honest as ever, since it's told who's left. A click on what was shown before
    /// that opens nothing; and a Pyr that knows nothing of it is told to be updated.
    #[test]
    fn whoevers_out_is_in_no_pack_that_is_opened() {
        use pyr_poker::net::CmsReq;
        let hub = home();
        let mut rec = hub.db.poker_record("blue").0;
        rec.store.lux = 1_000_000;
        hub.db.set_poker_record("blue", &rec, 0).unwrap();
        let before = ask(&hub, "blue", ToServer::Store).unwrap();
        assert!(before.people.is_empty());
        let old = asked(&before, "pack2", 1);
        // (Everybody but five of them, so that whoever's out would be seen in a pack or two.)
        let all: Vec<&str> = pyr_poker::roster::Roster::default().everybody().iter().map(|a| a.key).collect();
        for key in &all[5..] {
            hub.poker.handle(&hub, "blue", false, ToServer::Cms { req: CmsReq::Cast { key: key.to_string(), on: false } }).unwrap();
        }
        assert!(ask(&hub, "blue", click(&old)).unwrap_err().contains("update Pyr"));
        let new = |a: &Asked| ToServer::StoreBuy { what: a.what.clone(), once: a.once, seed: a.mine, commit: a.commit, price: a.price, edition: store::edition(&a.people) };
        let stale = ask(&hub, "blue", new(&Asked { people: all[..5].iter().map(|k| k.to_string()).collect(), ..old })).unwrap();
        assert_eq!((stale.stale, stale.opened.is_none(), stale.purse.lux, stale.people.len()), (Some(1), true, 1_000_000, 5));
        for once in 10..30 {
            let a = asked(&ask(&hub, "blue", ToServer::Store).unwrap(), "pack2", once);
            assert_eq!(a.people, all[..5]);
            let o = ask(&hub, "blue", new(&a)).unwrap().opened.unwrap();
            assert_eq!(o.check(&a), Ok(()));
            assert!(o.things.iter().all(|t| matches!(t, Thing::Card { who, .. } if all[..5].contains(&who.as_str()))), "{:?}", o.things);
        }
        // Everybody back: it's as it always was.
        for key in &all[5..] {
            hub.poker.handle(&hub, "blue", false, ToServer::Cms { req: CmsReq::Cast { key: key.to_string(), on: true } }).unwrap();
        }
        let a = asked(&ask(&hub, "blue", ToServer::Store).unwrap(), "pack2", 90);
        assert_eq!((a.people.len(), ask(&hub, "blue", click(&a)).unwrap().opened.unwrap().check(&a)), (0, Ok(())));
    }

    /// What's bought is paid for once, what's too dear isn't sold, and what comes out of a chest is what its two seeds say, the house's the one whose fingerprint
    /// was shown before.
    #[test]
    fn whats_bought_is_paid_for_once_and_checks_out() {
        let hub = home();
        let first = ask(&hub, "blue", ToServer::Store).unwrap();
        assert_eq!((first.purse.lux, first.prices.len()), (0, Good::all().count()));
        // The first chest's on the house, and it's the first alone.
        assert_eq!(first.prices.iter().find(|p| p.0 == "chest0").unwrap().1, Price::Lux(0));
        let a = asked(&first, "chest0", 10);
        let gift = ask(&hub, "blue", click(&a)).unwrap();
        let o = gift.opened.as_ref().unwrap();
        o.check(&a).unwrap();
        // (And there's a look in it, for sure.)
        assert!(o.first && gift.purse.first && o.things.iter().any(|t| matches!(t, Thing::Look { .. }) && t.rarity() >= Rarity::Rare));
        assert_eq!(gift.prices.iter().find(|p| p.0 == "chest0").unwrap().1, Price::Lux(100));
        // (What came back in it for a look I had, there were none: there's nothing to buy another with.)
        assert!(buy(&hub, "chest0", 1).unwrap_err().contains("100 Lux"));
        // (What was in it's put aside: what follows counts from here.)
        let start = hub.db.poker_record("blue").0.chips;
        let had = gift.purse.chips;
        assert!(ask(&hub, "blue", ToServer::StoreBuy { what: "chest7".into(), once: 2, seed: [0; 32], commit: gift.commit, price: Price::Lux(0), edition: EDITION }).is_err());
        // Lux, for nothing; the same click again, for nothing more.
        assert_eq!(buy(&hub, "lux1", 3).unwrap().purse.lux, LUX[1].1);
        assert_eq!(buy(&hub, "lux1", 3).unwrap().purse.lux, LUX[1].1);
        // A chest: what's in it is what it says, and mine.
        let before = buy(&hub, "lux2", 4).unwrap();
        let a = asked(&before, "chest1", 5);
        let after = ask(&hub, "blue", click(&a)).unwrap();
        let o = after.opened.clone().unwrap();
        assert_eq!((o.nth, o.things.len(), o.mine), (1, CHESTS[1].things(), seed_from(5)));
        o.check(&a).unwrap();
        assert!(o.check(&asked(&after, "chest1", 5)).is_err() && after.commit != before.commit);
        // (A look that was in the first one too comes back as Lux.)
        let back: u64 = o.things.iter().map(|t| if let Thing::Look { back, .. } = t { *back } else { 0 }).sum();
        assert_eq!(after.purse.lux, before.purse.lux - CHESTS[1].lux + back);
        let (rec, _) = hub.db.poker_record("blue");
        let chips: u64 = o.things.iter().map(|t| if let Thing::Chips(n) = t { *n } else { 0 }).sum();
        assert_eq!((rec.chips, rec.store.chips), (start + chips, had + chips));
        for t in &o.things {
            match t {
                Thing::Card { who, finish } => assert!(rec.store.cards_of(who)[*finish as usize] > 0),
                Thing::Look { id, .. } => assert!(rec.gifts.contains(id)),
                Thing::Chips(_) => {}
            }
        }
        // A look by itself, once.
        let look = store::WARES.iter().find(|w| !rec.gifts.contains(w.id) && w.rarity.price() < after.purse.lux).unwrap();
        assert_eq!(buy(&hub, look.id, 6).unwrap().purse.lux, after.purse.lux - look.rarity.price());
        assert!(buy(&hub, look.id, 7).unwrap_err().contains("already"));
        hub.poker.handle(&hub, "blue", false, ToServer::Equip { id: look.id.into() }).unwrap();
        // And a heap of chips: what's had from here is counted, to be taken back when it's wiped.
        let had = hub.db.poker_record("blue").0;
        buy(&hub, "chips0", 8).unwrap();
        let rec = hub.db.poker_record("blue").0;
        assert_eq!((rec.chips, rec.store.chips), (had.chips + CHIPS[0].1, had.store.chips + CHIPS[0].1));
    }

    /// The answer to a click may go with the connection. Asked for once more with the same one, it's what was opened then, as it was, and nothing's paid again;
    /// after the server's been started again too.
    #[test]
    fn a_lost_answer_is_given_again() {
        let hub = home();
        buy(&hub, "lux2", 1).unwrap();
        let v = ask(&hub, "blue", ToServer::Store).unwrap();
        let a = asked(&v, "chest2", 2);
        let was = ask(&hub, "blue", click(&a)).unwrap();
        hub.poker.state.lock().store = StoreState::default();
        let again = ask(&hub, "blue", click(&a)).unwrap();
        assert_eq!((again.opened.as_ref(), &again.purse, again.stale), (was.opened.as_ref(), &was.purse, None));
        again.opened.unwrap().check(&a).unwrap();
        // (It isn't told every time, only to whoever asks with that click.)
        let now = ask(&hub, "blue", ToServer::Store).unwrap();
        assert!(now.opened.is_none() && now.purse.last.is_none() && hub.db.poker_record("blue").0.store.last.is_some());
        // One that opened nothing has nothing to tell but that it's been.
        let lux = ask(&hub, "blue", ToServer::StoreBuy { what: "lux2".into(), once: 1, seed: [0; 32], commit: [0; 32], price: Price::Lux(0), edition: EDITION }).unwrap();
        assert!(lux.opened.is_none() && lux.purse.has_had(1) && lux.purse.lux == now.purse.lux);
    }

    /// It's sold as it was shown or not at all: another seed than the one I had the fingerprint of (the server's been started again; something was opened on
    /// another PC), another price, another edition of the store. Nothing's taken, and how it is now comes back, to ask for it again.
    #[test]
    fn its_sold_as_it_was_shown_or_not_at_all() {
        let hub = home();
        let v = ask(&hub, "blue", ToServer::Store).unwrap();
        // Free on two PCs: the second doesn't pay for it.
        let (one, two) = (asked(&v, "chest0", 1), asked(&v, "chest0", 2));
        assert!(ask(&hub, "blue", click(&one)).unwrap().opened.is_some());
        buy(&hub, "lux2", 3).unwrap();
        let was = hub.db.poker_record("blue").0;
        let stale = ask(&hub, "blue", click(&two)).unwrap();
        assert_eq!((stale.stale, stale.opened, two.again(&StoreView { purse: stale.purse.clone(), prices: stale.prices.clone(), commit: stale.commit, ..Default::default() })), (Some(2), None, None));
        assert_eq!(hub.db.poker_record("blue").0.store, was.store);
        // Started again in between: asked for once more as things are now, it's sold, and fair.
        let a = asked(&ask(&hub, "blue", ToServer::Store).unwrap(), "pack1", 4);
        hub.poker.state.lock().store = StoreState::default();
        let stale = ask(&hub, "blue", click(&a)).unwrap();
        assert_eq!((stale.stale, stale.purse.lux), (Some(4), was.store.lux));
        let now = a.again(&stale).unwrap();
        let sold = ask(&hub, "blue", click(&now)).unwrap();
        assert!(sold.stale.is_none() && sold.purse.lux < was.store.lux);
        sold.opened.unwrap().check(&now).unwrap();
        // Another edition, newer or older.
        let a = asked(&ask(&hub, "blue", ToServer::Store).unwrap(), "chest1", 5);
        for (edition, says) in [(EDITION + 1, "this server's store is an older one"), (EDITION - 1, "update Pyr")] {
            let ToServer::StoreBuy { what, once, seed, commit, price, .. } = click(&a) else { unreachable!() };
            assert!(ask(&hub, "blue", ToServer::StoreBuy { what, once, seed, commit, price, edition }).unwrap_err().contains(says));
        }
    }

    /// While it's a test it's the casino's owner's alone, at home: not a member's, an admin's or a Game Master's, nor the owner's of any other server (anybody can
    /// start one). And nobody can give what it sells away.
    #[test]
    fn nobody_else_is_let_in() {
        let hub = home();
        for (uid, role) in [("gonz", Role::Member), ("mag", Role::Admin)] {
            hub.db.insert_user(uid, uid, role).unwrap();
            assert!(!Poker::in_the_store(&hub, uid));
            assert!(ask(&hub, uid, ToServer::Store).is_err() && ask(&hub, uid, ToServer::StoreFour { who: "granite".into(), finish: Finish::Plain }).is_err());
        }
        assert!(ask(&hub, "nobody", ToServer::Store).is_err() && Poker::in_the_store(&hub, "blue"));
        let elsewhere = hub_of_somebody_elses();
        assert!(!Poker::in_the_store(&elsewhere, "blue") && ask(&elsewhere, "blue", ToServer::Store).is_err());
        let gift = |item: &str| hub.poker.handle(&hub, "blue", true, ToServer::Gift { uid: "gonz".into(), chips: 0, item: Some(item.into()), note: String::new() });
        assert!(gift("fire_violet").is_err() && gift("back_inferno").is_ok());
        assert!(!hub.db.poker_record("gonz").0.gifts.contains("fire_violet"));
    }

    fn hub_of_somebody_elses() -> std::sync::Arc<Hub> {
        let hub = hub();
        hub.db.insert_user("blue", "Blue", Role::Owner).unwrap();
        hub
    }

    /// Four of a kind are one finer one; and new cards are new till they've been looked at.
    #[test]
    fn cards_are_kept_and_made_finer() {
        let hub = home();
        let (mut rec, held) = hub.db.poker_record("blue");
        rec.store.cards.insert("granite".into(), [5, 0, 0]);
        rec.store.fresh.push("granite".into());
        hub.db.set_poker_record("blue", &rec, held).unwrap();
        let v = ask(&hub, "blue", ToServer::StoreFour { who: "granite".into(), finish: Finish::Plain }).unwrap();
        assert_eq!(v.purse.cards_of("granite"), [1, 1, 0]);
        assert!(ask(&hub, "blue", ToServer::StoreFour { who: "granite".into(), finish: Finish::Plain }).is_err());
        assert_eq!(v.purse.fresh, ["granite"]);
        assert!(ask(&hub, "blue", ToServer::StoreSeen).unwrap().purse.fresh.is_empty());
    }
}
