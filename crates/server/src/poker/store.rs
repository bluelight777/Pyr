//! The casino's store (see `pyr_poker::store`), on the server: who's let in, what's taken and what's given. All of it's in one piece: a record's read, changed
//! and written back under the poker lock, so nothing's paid for and not given, or given twice.

use std::collections::HashMap;

use pyr_poker::fair::commit;
use pyr_poker::net::{ToApp, ToServer};
use pyr_poker::store::{self, CHIPS, Good, LUX, Opened, Price, StoreView};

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
    fn seed(&mut self, uid: &str) -> [u8; 32] {
        *self.seeds.entry(uid.to_string()).or_insert_with(secret)
    }
}

impl Poker {
    /// Who's served in it: while it's a test, the server's owner.
    pub fn in_the_store(hub: &Hub, uid: &str) -> bool {
        Self::is_owner(hub, uid)
    }

    pub(super) fn store_req(&self, hub: &Hub, st: &mut State, uid: &str, msg: ToServer) -> Result<Option<ToApp>, String> {
        if !Self::in_the_store(hub, uid) {
            return Err("the store isn't open yet".into());
        }
        let (mut rec, held) = hub.db.poker_record(uid);
        let mut opened = None;
        match msg {
            ToServer::StoreBuy { what, once, seed: mine } if !rec.store.has_had(once) => {
                let good = Good::from_id(&what).ok_or("the store doesn't have that")?;
                if matches!(good, Good::Look(w) if rec.gifts.contains(w.id)) {
                    return Err("you have that already".into());
                }
                let lux = match good.price_for(&rec.store) {
                    // (For money: a test. Nothing's charged, by anybody, anywhere.)
                    Price::Cents(_) => 0,
                    Price::Lux(n) if rec.store.lux < n => return Err(format!("that's {} Lux, and you have {}", progress_chips(n), progress_chips(rec.store.lux))),
                    Price::Lux(n) => n,
                };
                rec.store.lux -= lux;
                match good {
                    Good::Lux(i) => rec.store.lux = rec.store.lux.saturating_add(LUX[i].1),
                    Good::Chips(i) => rec.chips = rec.chips.saturating_add(CHIPS[i].1),
                    Good::Look(w) => {
                        rec.gifts.insert(w.id.to_string());
                    }
                    Good::Chest(_) | Good::Pack(_) => {
                        let (house, nth, first) = (st.store.seed(uid), rec.store.opened, good.is_first(&rec.store));
                        let of = good.opened_as(first).ok_or("the store doesn't have that")?;
                        let things = store::open(of, store::seed(&house, &mine, nth));
                        rec.store.opened += 1;
                        rec.store.first |= first;
                        let gifts = &mut rec.gifts;
                        let (chips, things) = store::give(&mut rec.store, &mut |id| !gifts.insert(id.to_string()), things);
                        rec.chips = rec.chips.saturating_add(chips);
                        // (It's been shown: the next one has another.)
                        st.store.seeds.insert(uid.to_string(), secret());
                        opened = Some(Opened { what: what.clone(), once, nth, first, things, house, mine });
                    }
                }
                rec.store.note(what, lux, pyr_proto::now_ms(), once);
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            }
            ToServer::StoreFour { who, finish } => {
                rec.store.four_of_a_kind(&who, finish)?;
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            }
            ToServer::StoreSeen if !rec.store.fresh.is_empty() => {
                rec.store.fresh.clear();
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
        let me = Self::view(hub, uid, &rec, st.held(uid));
        let prices = Good::all().map(|g| (g.id(), g.price_for(&rec.store))).collect();
        let view = StoreView { purse: rec.store, prices, commit: commit(&st.store.seed(uid)), opened };
        hub.send_poker(uid, ToApp::Record { me, gains: None });
        Ok(Some(ToApp::Store { view }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use pyr_poker::fair::seed_from;
    use pyr_poker::store::{CHESTS, Finish, Rarity, Thing};
    use pyr_proto::control::Role;

    fn hub() -> std::sync::Arc<Hub> {
        let dir = std::env::temp_dir().join(format!("pyr-store-test-{}", std::process::id()));
        Hub::new(Db::open_in_memory().unwrap(), [0; 32], "127.0.0.1".into(), 1, dir)
    }

    fn ask(hub: &Hub, uid: &str, msg: ToServer) -> Result<StoreView, String> {
        match hub.poker.handle(hub, uid, false, msg)? {
            Some(ToApp::Store { view }) => Ok(view),
            other => Err(format!("{other:?}")),
        }
    }

    fn buy(hub: &Hub, what: &str, once: u64) -> Result<StoreView, String> {
        ask(hub, "blue", ToServer::StoreBuy { what: what.into(), once, seed: seed_from(once) })
    }

    /// The owner's served, and nobody else; what's bought is paid for once however often it's asked for, what's too dear isn't sold, and what comes out of a chest
    /// is what its two seeds say, the house's the one whose fingerprint was shown before.
    #[test]
    fn whats_bought_is_paid_for_once_and_checks_out() {
        let hub = hub();
        hub.db.insert_user("blue", "Blue", Role::Owner).unwrap();
        assert!(ask(&hub, "gonz", ToServer::Store).is_err() && ask(&hub, "gonz", ToServer::StoreBuy { what: "lux0".into(), once: 1, seed: [0; 32] }).is_err());
        let first = ask(&hub, "blue", ToServer::Store).unwrap();
        assert_eq!((first.purse.lux, first.prices.len()), (0, Good::all().count()));
        // The first chest's on the house, and it's the first alone.
        assert_eq!(first.prices.iter().find(|p| p.0 == "chest0").unwrap().1, Price::Lux(0));
        let gift = buy(&hub, "chest0", 10).unwrap();
        let o = gift.opened.as_ref().unwrap();
        o.check(&first.commit).unwrap();
        // (And there's a look in it, for sure.)
        assert!(o.first && gift.purse.first && o.things.iter().any(|t| matches!(t, Thing::Look { .. }) && t.rarity() >= Rarity::Rare));
        assert_eq!(gift.prices.iter().find(|p| p.0 == "chest0").unwrap().1, Price::Lux(100));
        assert!(buy(&hub, "chest0", 1).unwrap_err().contains("100 Lux"));
        // (What was in it's put aside: what follows counts from here.)
        let start = hub.db.poker_record("blue").0.chips;
        assert!(buy(&hub, "chest7", 2).is_err());
        // Lux, for nothing; the same click again, for nothing more.
        assert_eq!(buy(&hub, "lux1", 3).unwrap().purse.lux, LUX[1].1);
        assert_eq!(buy(&hub, "lux1", 3).unwrap().purse.lux, LUX[1].1);
        // A chest: what's in it is what it says, and mine.
        let before = buy(&hub, "lux2", 4).unwrap();
        let after = buy(&hub, "chest1", 5).unwrap();
        let o = after.opened.clone().unwrap();
        assert_eq!((o.nth, o.things.len(), o.mine), (1, CHESTS[1].things(), seed_from(5)));
        o.check(&before.commit).unwrap();
        assert!(o.check(&after.commit).is_err() && after.commit != before.commit);
        // (A look that was in the first one too comes back as Lux.)
        let back: u64 = o.things.iter().map(|t| if let Thing::Look { back, .. } = t { *back } else { 0 }).sum();
        assert_eq!(after.purse.lux, before.purse.lux - CHESTS[1].lux + back);
        let (rec, _) = hub.db.poker_record("blue");
        let chips: u64 = o.things.iter().map(|t| if let Thing::Chips(n) = t { *n } else { 0 }).sum();
        assert_eq!(rec.chips, start + chips);
        for t in &o.things {
            match t {
                Thing::Card { who, finish } => assert!(rec.store.cards_of(who)[*finish as usize] > 0),
                Thing::Look { id, .. } => assert!(rec.gifts.contains(id)),
                Thing::Chips(_) => {}
            }
        }
        // Sent twice: nothing's opened again.
        let again = buy(&hub, "chest1", 5).unwrap();
        assert!(again.opened.is_none() && again.purse == after.purse);
        // A look by itself, once.
        let look = store::WARES.iter().find(|w| !rec.gifts.contains(w.id) && w.rarity.price() < after.purse.lux).unwrap();
        assert_eq!(buy(&hub, look.id, 6).unwrap().purse.lux, after.purse.lux - look.rarity.price());
        assert!(buy(&hub, look.id, 7).unwrap_err().contains("already"));
        hub.poker.handle(&hub, "blue", false, ToServer::Equip { id: look.id.into() }).unwrap();
        // And a heap of chips.
        let had = hub.db.poker_record("blue").0.chips;
        buy(&hub, "chips0", 8).unwrap();
        assert_eq!(hub.db.poker_record("blue").0.chips, had + CHIPS[0].1);
    }

    /// Four of a kind are one finer one; and new cards are new till they've been looked at.
    #[test]
    fn cards_are_kept_and_made_finer() {
        let hub = hub();
        hub.db.insert_user("blue", "Blue", Role::Owner).unwrap();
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
