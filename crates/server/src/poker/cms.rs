//! Pyr Casino's control room (0.13.5), as 0.13.28 has it: the casino at a glance, every player
//! (look them up, give or take chips: always in the log, with the balance before and after),
//! the whole log, a word to everyone in the casino, and who else may open it. It's the Owner of
//! the Game's, and whoever they let in (`cms_access`, kept as 0.13.28 keeps it). Who can be played
//! as is said here too (0.18.1).

use std::sync::Arc;

use pyr_poker::casino::show;
use pyr_poker::roster::{self, Own, Roster};
use pyr_poker::{avatars, levels};
use pyr_poker::net::{CmsOverview, CmsPlayer, CmsReq, CmsRes, PeriodStats, StaffLog, ToApp};
use pyr_proto::control::FileKind;
use tracing::info;

use super::{Poker, STAFF_LOG, State, casino, progress_chips};
use crate::hub::Hub;

/// Who else may open the control room (their ids, in the order they were let in).
const ACCESS: &str = "cms_access";
/// Who has the front seat in the lobby, by their key (0.16.31).
const FACE: &str = "casino_face";
/// Who can be played as (0.18.1; a `roster::Cast`).
const CAST: &str = "casino_cast";
/// What the overview shows of the biggest wins and of the log, and the most players a look-up
/// lists (most chips first).
const BIG_WINS: usize = 8;
const RECENT: usize = 12;
const PLAYERS: usize = 100;
/// The longest note for the log, and the longest word to everyone.
const NOTE_MAX: usize = 140;
const TEXT_MAX: usize = 280;

/// A note as the log quotes it: ` (“note”)`, or nothing.
pub(super) fn quoted(note: &str) -> String {
    if note.is_empty() { String::new() } else { format!(" (\u{201c}{note}\u{201d})") }
}

impl Poker {
    /// Who else may open the control room.
    pub(super) fn cms_people(hub: &Hub) -> Vec<String> {
        hub.db.meta_json(ACCESS).unwrap_or_default()
    }

    /// Whether `uid` may open the control room: the Owner of the Game, or someone they let in.
    pub(super) fn can_cms(hub: &Hub, uid: &str) -> bool {
        Self::is_game_owner(hub, uid) || Self::cms_people(hub).iter().any(|p| p == uid)
    }

    /// Who can be played as here, and who's been taken out. (Looked up once: from then on it's changed here alone, [`CmsReq::Cast`].)
    pub(super) fn roster(hub: &Hub) -> Arc<Roster> {
        let mut known = hub.poker.roster.lock();
        if let Some(r) = &*known {
            return r.clone();
        }
        let misread = hub.db.misread();
        let r = Arc::new(Roster::of(&hub.db.meta_json(CAST).unwrap_or_default()));
        // (If it can't be read just now, it's looked up again the next time.)
        if hub.db.misread() == misread {
            *known = Some(r.clone());
        }
        r
    }

    /// Whether a slot's closed here: whoever hosts it has been taken out of the cast.
    pub(super) fn slot_closed(hub: &Hub, machine: u8) -> bool {
        show::machine(machine).is_some_and(|m| Self::roster(hub).closed(m.id))
    }

    /// Who has the front seat in the lobby (empty: the casino's own). (Whoever's been picked, while they're in the cast; an older Pyr shows anybody it's told, so it's told of somebody who is.)
    pub(super) fn face(hub: &Hub) -> String {
        let who = Self::roster(hub).front_seat(&Self::face_picked(hub)).key;
        if who == avatars::FACE { String::new() } else { who.into() }
    }

    fn face_picked(hub: &Hub) -> String {
        hub.db.meta_json(FACE).unwrap_or_default()
    }

    /// The cast as it is from here on: written down, and known.
    fn cast_is(hub: &Hub, cast: &roster::Cast) -> Result<(), String> {
        hub.db.amend_meta(CAST, &serde_json::to_string(cast).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        *hub.poker.roster.lock() = Some(Arc::new(Roster::of(cast)));
        Ok(())
    }

    /// What somebody new is kept by.
    fn own_key() -> String {
        std::iter::once("own".to_string()).chain(pyr_proto::crypto::random_bytes::<4>().iter().map(|b| format!("{b:02x}"))).collect()
    }

    /// `key` was taken out of the cast, or put back, or added to it, or changed. Whoever plays as them looks like themselves at every table, or like them again; a pack in the store has other people in it, so it's shown
    /// anew before anybody opens one; and everybody's Pyr hears at once who's here.
    fn cast_changed(&self, hub: &Hub, st: &mut State, key: &str) {
        let now = self.now();
        for (them, rec, _) in hub.db.poker_records().into_iter().filter(|(_, rec, _)| rec.avatar == key) {
            self.relook(hub, st, &them, &Self::look(hub, &rec), now);
        }
        st.store.shown_anew();
        let st = &*st;
        hub.send_poker_each(&|them| self.lobby(hub, st, them));
    }

    fn the_log(hub: &Hub) -> Vec<StaffLog> {
        hub.db.meta_json(STAFF_LOG).unwrap_or_default()
    }

    /// The whole log, newest first: the Owner of the Game's (and the control room's).
    pub(super) fn staff_log_all(hub: &Hub, uid: &str) -> Result<Vec<StaffLog>, String> {
        if !Self::can_cms(hub, uid) {
            return Err("only the Owner of the Game (and the control room) reads the staff log".into());
        }
        Ok(Self::the_log(hub))
    }

    pub(super) fn cms(&self, hub: &Hub, st: &mut State, uid: &str, req: CmsReq) -> Result<CmsRes, String> {
        if !Self::can_cms(hub, uid) {
            return Err("the control room is the Owner of the Game's (and whoever they let in)".into());
        }
        match req {
            CmsReq::Overview => Ok(CmsRes::Overview(Self::cms_overview(hub, st))),
            CmsReq::Players { query } => {
                let query = query.trim().to_lowercase();
                let mut rows: Vec<CmsPlayer> = hub
                    .db
                    .poker_records()
                    .into_iter()
                    .filter_map(|(them, rec, _)| {
                        let name = hub.db.get_user(&them)?.name;
                        if !query.is_empty() && !name.to_lowercase().contains(&query) {
                            return None;
                        }
                        let (rounds, wagered, paid) = rec.casino.values().fold((0, 0, 0), |(r, w, p), c| (r + c.rounds, w + c.wagered, p + c.paid));
                        Some(CmsPlayer {
                            at_tables: st.held(&them),
                            role: Self::role(hub, &them),
                            uid: them,
                            name,
                            chips: rec.chips,
                            level: rec.level(),
                            hands: rec.hands,
                            rounds,
                            wagered,
                            paid,
                            ember_claimed: rec.ember_claimed,
                        })
                    })
                    .collect();
                rows.sort_by(|a, b| b.chips.cmp(&a.chips).then_with(|| a.name.cmp(&b.name)));
                rows.truncate(PLAYERS);
                Ok(CmsRes::Players { rows })
            }
            CmsReq::Adjust { uid: them, delta, note } => {
                if delta == 0 {
                    return Err("give or take some chips".into());
                }
                if hub.db.get_user(&them).is_none() {
                    return Err("there's nobody by that id here".into());
                }
                let note: String = note.trim().chars().take(NOTE_MAX).collect();
                let (mut rec, _) = hub.db.poker_record(&them);
                let before = rec.chips;
                // (Taken: as many as they have, at most.)
                let n = if delta > 0 { delta.unsigned_abs() } else { delta.unsigned_abs().min(rec.chips) };
                rec.chips = if delta > 0 { rec.chips.saturating_add(n) } else { rec.chips - n };
                let held = st.held(&them);
                hub.db.set_poker_record(&them, &rec, held).map_err(|e| e.to_string())?;
                hub.send_poker(&them, ToApp::Record { me: Self::view(hub, &them, &rec, held), gains: None });
                let name = Self::name_of(hub, &them);
                let what = format!(
                    "{} {} chips {} {name} (control room){} · {} → {}",
                    if delta > 0 { "gave" } else { "took" },
                    progress_chips(n),
                    if delta > 0 { "to" } else { "from" },
                    quoted(&note),
                    progress_chips(before),
                    progress_chips(rec.chips)
                );
                self.log_staff(hub, uid, what.clone());
                Ok(CmsRes::Done { what })
            }
            CmsReq::Announce { text } => {
                let text: String = text.trim().chars().take(TEXT_MAX).collect();
                if text.is_empty() {
                    return Err("say something".into());
                }
                info!("poker control room: announced");
                self.log_staff(hub, uid, format!("announced: \u{201c}{text}\u{201d}"));
                hub.broadcast_poker_from(pyr_poker::net::CASINO_013, ToApp::Announcement { from: Self::name_of(hub, uid), text });
                Ok(CmsRes::Done { what: "Said to everyone in the casino".into() })
            }
            // (Everybody's lobby asks how it stands every few seconds: there's nobody to tell.)
            CmsReq::Face { key } => {
                let here = Self::roster(hub);
                let who = if key.is_empty() { Some(here.front_seat("")) } else { here.playable(&key) }.ok_or("there's nobody called that on this server's Pyr")?;
                // (The casino's own is nobody's pick: who that is may change with a new version.)
                let key = if key == avatars::FACE { String::new() } else { key };
                if key != Self::face_picked(hub) {
                    hub.db.set_meta(FACE, &serde_json::to_string(&key).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                    // (After whoever did it, as everything in the log is.)
                    self.log_staff(hub, uid, format!("put {} in the lobby's front seat", who.name));
                }
                Ok(CmsRes::Done { what: format!("{} has the front seat in the lobby", who.name) })
            }
            // (Blue, Dec 30: "allow me to delete characters that can be played with deleted from added in the the CMS menu". They're kept: put back, it's all as it was.)
            CmsReq::Cast { key, on } => {
                let here = Self::roster(hub);
                let who = here.ever().iter().copied().find(|a| a.key == key).ok_or("there's nobody called that on this server's Pyr")?;
                let mut cast = here.cast().clone();
                if !cast.puts(&key, on)? {
                    return Ok(CmsRes::Done { what: format!("{} is {} already", who.name, if on { "in the casino" } else { "out of the casino" }) });
                }
                Self::cast_is(hub, &cast)?;
                // (Their slot closes with them, and opens again.)
                let slot = roster::hosts(&key).and_then(|id| show::MACHINES.iter().find(|m| m.id == id)).map(|m| m.name);
                let and = slot.map(|s| format!(", and {s} is {}", if on { "open again" } else { "closed" })).unwrap_or_default();
                self.log_staff(hub, uid, if on { format!("put {} back in the casino{and}", who.name) } else { format!("took {} out of the casino{and}", who.name) });
                self.cast_changed(hub, st, &key);
                Ok(CmsRes::Done { what: format!("{} is {}{and}", who.name, if on { "back in the casino" } else { "out of the casino" }) })
            }
            // (And "added": somebody with a picture, a name and a story of their own. They're kept as well: taken out, they wait in the control room, to be put back, or made into somebody else.)
            CmsReq::Own { who } => {
                let mut cast = Self::roster(hub).cast().clone();
                let was = cast.own.iter().find(|o| o.key == who.key).cloned();
                if was.is_none() && !who.key.is_empty() {
                    return Err("there's nobody called that on this server's Pyr".into());
                }
                let who = Own { key: if was.is_some() { who.key.clone() } else { Self::own_key() }, ..who }.tidied();
                who.check()?;
                if was.as_ref() == Some(&who) {
                    return Ok(CmsRes::Done { what: format!("{} is just as they were", who.name) });
                }
                // (Their picture's one that whoever asks has just sent up, or the one they have.)
                let here = was.as_ref().is_some_and(|w| w.pic == who.pic) || hub.db.file(&who.pic).is_some_and(|f| f.owner == uid && f.kind == FileKind::Character);
                if !here {
                    return Err("their picture isn't here: choose it once more".into());
                }
                cast.adds(who.clone())?;
                Self::cast_is(hub, &cast)?;
                if let Some(old) = was.as_ref().map(|w| w.pic.clone()).filter(|p| *p != who.pic && hub.db.release_character(p)) {
                    hub.wipe_files(&[old]);
                }
                let (what, log) = match &was {
                    None => (format!("{} is in the casino", who.name), format!("added {} to the casino", who.name)),
                    Some(w) if w.name != who.name => (format!("{} is {} now", w.name, who.name), format!("changed {} into {}", w.name, who.name)),
                    Some(_) => (format!("{} is as you made them", who.name), format!("changed {}, a character", who.name)),
                };
                self.log_staff(hub, uid, log);
                self.cast_changed(hub, st, &who.key);
                Ok(CmsRes::Done { what })
            }
            CmsReq::Access => Ok(Self::cms_access_view(hub, uid)),
            CmsReq::SetAccess { uid: them, on } => {
                if !Self::is_game_owner(hub, uid) {
                    return Err("only the Owner of the Game lets people into the control room".into());
                }
                // (Let in: someone here. Taken out: anyone let in, someone who's left the server
                // since too. Blue, Nov 20: "Take out" on "Someone" said "there's nobody by that id
                // here", and they stayed.)
                let here = hub.db.get_user(&them).is_some_and(|u| !u.banned);
                if on && !here {
                    return Err("there's nobody by that id here".into());
                }
                let mut people = Self::cms_people(hub);
                let had = people.iter().any(|p| *p == them);
                if on != had {
                    if on {
                        people.push(them.clone());
                    } else {
                        people.retain(|p| *p != them);
                    }
                    hub.db.set_meta(ACCESS, &serde_json::to_string(&people).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                    let name = if here { Self::name_of(hub, &them) } else { Self::gone_name(hub, &them, "someone who's left the server") };
                    self.log_staff(hub, uid, if on { format!("let {name} into the control room") } else { format!("took {name} out of the control room") });
                    // (Their Pyr learns it at once: the control room shows, or goes.)
                    hub.send_poker(&them, ToApp::Staff { view: Self::staff_view(hub, &them, false) });
                }
                Ok(Self::cms_access_view(hub, uid))
            }
        }
    }

    fn cms_access_view(hub: &Hub, uid: &str) -> CmsRes {
        let name = |p: &str| match hub.db.get_user(p) {
            Some(u) if !u.banned => u.name,
            _ => Self::gone_name(hub, p, "Someone who's left the server"),
        };
        CmsRes::Access { owner: Self::is_game_owner(hub, uid), people: Self::cms_people(hub).into_iter().map(|p| (name(&p), p)).collect() }
    }

    /// Someone let in who's no longer on the server (left, removed or banned): their name if it's
    /// still known (a ban keeps it) and that they're gone, or `someone`.
    fn gone_name(hub: &Hub, uid: &str, someone: &str) -> String {
        match hub.db.get_user(uid).map(|u| u.name).filter(|n| !n.is_empty()) {
            Some(n) => format!("{n} (no longer on the server)"),
            None => someone.into(),
        }
    }

    fn cms_overview(hub: &Hub, st: &State) -> CmsOverview {
        let records = hub.db.poker_records();
        let mut by_tier = vec![0u64; levels::TIERS.len()];
        let mut tier_players = vec![0u64; levels::TIERS.len()];
        let (mut chips, mut at_tables) = (0u64, 0u64);
        for (them, rec, _) in &records {
            chips += rec.chips;
            at_tables += st.held(them);
            let t = rec.tier().min(by_tier.len() - 1);
            by_tier[t] += rec.chips;
            tier_players[t] += 1;
        }
        // Every game's all-time numbers (the Reel Row machines each their own).
        let (mut wagered, mut paid, mut rounds) = (0u64, 0u64, 0u64);
        for (_, v) in hub.db.meta_with_prefix(casino::ALL_TIME) {
            if let Ok(p) = serde_json::from_str::<PeriodStats>(&v) {
                wagered += p.wagered;
                paid += p.paid;
                rounds += p.rounds;
            }
        }
        let log = Self::the_log(hub);
        CmsOverview {
            players: records.len() as u64,
            chips,
            at_tables,
            wagered,
            paid,
            rounds,
            rake_week: Self::rake_week(hub),
            friday_pool: Self::friday_pool(hub),
            jackpot: Self::jackpot(hub),
            tables: st.rooms.len() as u64,
            tourneys: st.tourneys.len() as u64,
            staff: Self::roles(hub).len() as u64,
            log: log.len() as u64,
            by_tier,
            tier_players,
            big_wins: Self::big_wins(hub).into_iter().take(BIG_WINS).collect(),
            recent: log.into_iter().take(RECENT).collect(),
        }
    }
}
