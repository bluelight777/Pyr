//! Pyr Casino on the server: it takes bets from people's play chips, plays the rounds (see
//! `pyr_poker::casino`), pays out, and keeps each person's next seed, their blackjack hand and
//! their craps bets between requests.
//!
//! Chips in a hand of blackjack or on the craps table are written down, so if the server stops
//! they're given back when it starts again.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pyr_poker::casino::{self, Bet, Game, Outcome, blackjack, craps, dragon, reelrow, show, slots};
use pyr_poker::net::{BigWin, CHEER_DRINK_CHIPS, CasinoReq, CasinoRes, CasinoView, DragonView, GameStats, PeriodStats, Pots, RoundView, ToApp};
use pyr_poker::progress::{self, Record};
use pyr_poker::room::Random;
use pyr_poker::tourney;
use pyr_proto::control::Event;
use tracing::info;

use super::{Poker, State, SysRandom};
use crate::hub::Hub;

/// The database's notes: the jackpot's pool, the big wins, and chips at stake in unfinished
/// blackjack hands and on craps tables (by person).
const JACKPOT: &str = "casino_jackpot";
const WINS: &str = "casino_wins";
const AT_RISK: &str = "casino_at_risk";
const WINS_KEEP: usize = 30;
/// Each game's statistics (by its statistics key): its rounds by the hour (the last 24) and by
/// the day (the last 28), all time, and its biggest and luckiest wins.
const HOURS: &str = "casino_hours:";
pub(super) const DAYS: &str = "casino_days:";
/// How many jackpots were won, by the day (the last 28): the casino's props about itself ask
/// whether one falls (`props::own`).
pub(super) const JACKPOT_DAYS: &str = "casino_jackpot_days";
pub(crate) const ALL_TIME: &str = "casino_all:";
const BIG: &str = "casino_big:";
const LUCKY: &str = "casino_lucky:";
const LIST_KEEP: usize = 10;
/// Ember Dragon: each person's dragons (growth by bet), and the jackpots' pools.
const DRAGON: &str = "casino_dragon:";
const DRAGON_POOLS: &str = "casino_dragon_pools";
/// The new slots (0.18): each person's rounds that are waiting for them to say how they go on, whatever becomes of the server meanwhile; and what each machine keeps for
/// them, by bet.
const SHOWS: &str = "casino_shows:";
const KEPT: &str = "casino_kept:";
/// Fortune of Asgard's three jackpots (0.18): at each bet, how many spins have been made there since each was last taken.
const POTS: &str = "casino_pots";
/// Someone "is playing" a game for this long after their last round of it.
const PLAYING_MS: u64 = 5 * 60_000;
/// The jackpot's pool is told to everyone in the casino at most this often.
const JACKPOT_TELL_MS: u64 = 3_000;
/// A big big win's moment (0.13.7): everyone else may say Congrats! to the winner, or buy them a
/// drink, for three minutes after it (0.13.28's: a congrats at 175 s went, at 180 s the moment
/// had passed, however many came after it).
const MOMENT_MS: u64 = 180_000;

#[derive(Default)]
pub struct CasinoState {
    players: HashMap<String, Player>,
    /// Who has the casino open (they hear big wins and the jackpot).
    pub watchers: BTreeSet<String>,
    refunded: bool,
    jackpot_told: u64,
    pots_told: u64,
    /// Who played each game (by statistics key) and when they last did.
    playing: HashMap<String, HashMap<String, u64>>,
    /// Big big wins' moments (0.13.7), by their cheer, while they last; and the last cheer given.
    moments: BTreeMap<u64, Moment>,
    last_cheer: u64,
}

/// A big win's moment: whose it is, when, and who has said Congrats! or bought a drink for it.
struct Moment {
    winner: String,
    at_ms: u64,
    congrats: BTreeSet<String>,
    drinks: BTreeSet<String>,
}

/// A big win has a moment (0.13.7) if it's a jackpot, 100 times the bet or more for 10,000 chips
/// or more, or a million chips up. (0.13.28's: 114 times for 9,918 had none, 100 times for
/// 10,000 and 110 times for 10,010 had one; 216 times for 10,152 on a bet of 47 had one, for
/// 9,936 none; 110 times for 1,100 or 5,500 none, 90 times for 18,000 none.)
fn has_moment(jackpot: bool, wagered: u64, paid: u64, lot: u64) -> bool {
    jackpot || (paid >= 10_000 && paid >= wagered.saturating_mul(100)) || paid.saturating_sub(wagered) >= lot.saturating_mul(10)
}

/// How much more than was put in is a big win, whatever it's times over: a hundred thousand; and on the slots that take ten million a spin (0.18.1), as much as a spin costs, where that's more.
/// (There a hundred thousand is next to nothing: every other spin would've been news to everybody.)
fn a_lot(o: &Outcome) -> u64 {
    if let Outcome::Show(s) = o { s.bet.bet.max(100_000) } else { 100_000 }
}

struct Player {
    /// The house's seed for this person's next round, and its number.
    seed: [u8; 32],
    nonce: u64,
    bj: Option<Hand>,
    craps: craps::Table,
    /// Rounds on the new slots, waiting for a word: by machine.
    shows: BTreeMap<u8, Show>,
    /// Those that can't be gone on with ([`Show::goes_on`]), till they've been paid back.
    gone: Vec<Show>,
    /// The last round of theirs that was over on each of the new slots, for whoever asks what's become of it (`CasinoReq::Stands`).
    over: BTreeMap<u8, RoundView>,
    /// The rounds that wait have been looked up.
    known: bool,
    /// What they had riding when the server stopped, and couldn't be given back since: it stays written down for them ([`Poker::note_at_risk`]).
    owed: u64,
}

/// What a round changes besides somebody's record, kept back till it's written along with that ([`crate::db::Db::set_poker_record_and`]): whenever the server stops, all of a round is in the
/// books, or none of it.
#[derive(Default)]
struct Books {
    all: BTreeMap<String, String>,
    /// How often something couldn't be read by the time it was begun ([`Self::anew`]).
    misread: Option<u64>,
}

impl Books {
    /// For a round that's looked up from here on: if anything of it can't be read, nothing's written that follows from it. (It'd be as if it had never been there: a round that waits, what's kept, a
    /// jackpot.)
    fn anew(hub: &Hub) -> Books {
        Books { all: BTreeMap::new(), misread: Some(hub.db.misread()) }
    }

    /// Writes all of it, with somebody's record.
    fn put(&self, hub: &Hub, uid: &str, rec: &Record, held: u64) -> Result<(), String> {
        if self.misread.is_some_and(|n| n != hub.db.misread()) {
            return Err("the house is having trouble with its books: try again in a moment".into());
        }
        hub.db.set_poker_record_and(uid, rec, held, &self.all).map_err(|e| e.to_string())
    }

    /// What's kept there: as it's changed here, or else as it was.
    fn read<T: serde::de::DeserializeOwned>(&self, hub: &Hub, key: &str) -> Option<T> {
        match self.all.get(key) {
            Some(j) => serde_json::from_str(j).ok(),
            None => hub.db.meta_json(key),
        }
    }

    fn write<T: serde::Serialize>(&mut self, key: &str, v: &T) {
        if let Ok(j) = serde_json::to_string(v) {
            self.all.insert(key.to_string(), j);
        }
    }

    /// What the Phoenix Jackpot stands at.
    fn phoenix(&self, hub: &Hub) -> u64 {
        self.read(hub, JACKPOT).unwrap_or(slots::JACKPOT_SEED)
    }

    /// Somebody's rounds that wait for a word: these.
    fn waits<'a>(&mut self, uid: &str, all: impl Iterator<Item = &'a Show>) {
        self.write(&format!("{SHOWS}{uid}"), &all.collect::<Vec<_>>());
    }
}

/// A round on one of the new slots that isn't over: all of it follows from its seeds and what's been said.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Show {
    #[serde(flatten)]
    bet: show::Bet,
    nonce: u64,
    #[serde(with = "pyr_poker::net::hex32")]
    seed: [u8; 32],
    #[serde(with = "pyr_poker::net::hex32")]
    client: [u8; 32],
    said: Vec<u8>,
    /// What the jackpots stood at when they set out for them ([`show::Open::since`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    since: Option<show::Since>,
    /// Which numbers the machine was played by when it was begun ([`show::numbers`]), what was paid for it, and what it's won so far, all that's in hand with it.
    numbers: u16,
    cost: u64,
    #[serde(default)]
    won: u64,
}

impl Show {
    /// Whether it can be gone on with: the machine's still there and played by the same numbers, and it does wait for a word. (By others it'd come out otherwise than what's been seen of it.)
    fn goes_on(&self) -> bool {
        show::numbers(self.bet.machine) == self.numbers && show::round(&self.bet, &self.round_seed(), &self.said).is_ok_and(|s| s.asks > 0)
    }

    fn round_seed(&self) -> [u8; 32] {
        casino::round_seed(&self.seed, &self.client, Game::Reels, self.nonce)
    }

    /// As much of it as may be told: the seeds of the parts that have been played.
    fn open(&self) -> show::Open {
        let all = self.round_seed();
        show::Open {
            bet: self.bet,
            nonce: self.nonce,
            commit: casino::commit(&self.seed),
            client_seed: self.client,
            seeds: (0..=self.said.len() as u32).map(|n| show::to_hex(&show::part_seed(&all, n))).collect(),
            said: self.said.clone(),
            since: self.since,
        }
    }
}

/// A blackjack hand being played, and the round's seeds (shown when it's over).
struct Hand {
    round: blackjack::Round,
    seed: [u8; 32],
    client: [u8; 32],
    nonce: u64,
}

/// Somebody at the casino, as they were when they were last here.
fn player<'a>(hub: &Hub, casino: &'a mut CasinoState, uid: &str) -> &'a mut Player {
    let p = casino.players.entry(uid.to_string()).or_insert_with(|| Player {
        seed: SysRandom.seed(),
        nonce: 1,
        bj: None,
        craps: craps::Table::default(),
        shows: BTreeMap::new(),
        gone: Vec::new(),
        over: BTreeMap::new(),
        known: false,
        owed: 0,
    });
    if !p.known {
        let misread = hub.db.misread();
        let waiting: Vec<Show> = hub.db.meta_json(&format!("{SHOWS}{uid}")).unwrap_or_default();
        // (If they can't be read just now, they're looked up again the next time. Nothing's written of theirs meanwhile: `Books::anew`.)
        p.known = hub.db.misread() == misread;
        let (goes, gone): (Vec<Show>, Vec<Show>) = waiting.into_iter().partition(Show::goes_on);
        p.shows = goes.into_iter().map(|s| (s.bet.machine, s)).collect();
        p.gone = gone;
    }
    p
}

/// A share of every bet goes to the Friday Night pool: half the house's edge, 1% at most (so
/// the house still keeps something of every game).
pub(super) fn friday_share(game: Game, wagered: u64) -> u64 {
    let bp = (game.house_edge_bp() as u64 / 2).min(100);
    (wagered * bp).div_ceil(10_000)
}

fn wall() -> u64 {
    pyr_proto::now_ms().max(0) as u64
}

impl Poker {
    pub(crate) fn jackpot(hub: &Hub) -> u64 {
        hub.db.get_meta(JACKPOT).and_then(|v| v.parse().ok()).unwrap_or(slots::JACKPOT_SEED)
    }

    fn set_jackpot(hub: &Hub, pool: u64) {
        let _ = hub.db.amend_meta(JACKPOT, &pool.to_string());
    }

    /// A progressive Reel Row machine's jackpot pool (its seed until it's grown).
    fn row_pool(hub: &Hub, machine: u8) -> u64 {
        hub.db.get_meta(&format!("row_pool:{machine}")).and_then(|v| v.parse().ok()).unwrap_or(reelrow::POOL_SEED)
    }

    fn set_row_pool(hub: &Hub, machine: u8, pool: u64) {
        let _ = hub.db.amend_meta(&format!("row_pool:{machine}"), &pool.to_string());
    }

    fn row_pools(hub: &Hub) -> Vec<(u8, u64)> {
        (0..reelrow::TOPS.len() as u8).filter(|m| reelrow::progressive(*m)).map(|m| (m, Self::row_pool(hub, m))).collect()
    }

    pub(crate) fn big_wins(hub: &Hub) -> Vec<BigWin> {
        hub.db.meta_json(WINS).unwrap_or_default()
    }

    /// (Tests of the whole of Pyr: as if everybody had heard of these.)
    #[doc(hidden)]
    pub fn big_wins_for_tests(hub: &Hub, wins: &[BigWin]) {
        Self::set_meta_json(hub, WINS, &wins);
    }

    fn meta_json<T: serde::de::DeserializeOwned + Default>(hub: &Hub, key: &str) -> T {
        hub.db.meta_json(key).unwrap_or_default()
    }

    fn set_meta_json<T: serde::Serialize>(hub: &Hub, key: &str, v: &T) {
        if let Ok(j) = serde_json::to_string(v) {
            let _ = hub.db.amend_meta(key, &j);
        }
    }

    /// Fortune of Asgard's jackpots, at every bet somebody's played at.
    fn pots(hub: &Hub, books: &Books) -> Vec<Pots> {
        books.read(hub, POTS).unwrap_or_default()
    }

    /// And those at this one, if it's a machine that has them.
    fn pots_at(hub: &Hub, books: &Books, bet: &show::Bet) -> Option<Pots> {
        let since = || Self::pots(hub, books).into_iter().find(|p| (p.0, p.1) == (bet.machine, bet.bet)).map_or([0; 3], |p| p.2);
        (bet.machine == show::ASGARD).then(|| (bet.machine, bet.bet, since()))
    }

    fn set_pots(hub: &Hub, books: &mut Books, pots: Pots) {
        let mut all = Self::pots(hub, books);
        all.retain(|p| (p.0, p.1) != (pots.0, pots.1));
        all.push(pots);
        all.sort();
        books.write(POTS, &all);
    }

    /// Everybody who has the casino open is told what they stand at: at once when one's been won, and every few seconds as they grow.
    fn tell_pots(hub: &Hub, st: &mut State, won: bool) {
        if won || wall().saturating_sub(st.casino.pots_told) >= JACKPOT_TELL_MS {
            st.casino.pots_told = wall();
            Self::tell_casino(hub, st, CasinoRes::Jackpot { pool: Self::jackpot(hub), pots: Self::pots(hub, &Books::default()) });
        }
    }

    /// A jackpot was won (the Phoenix, a Reel Row progressive, one of Ember Dragon's): counted for its day. (Those are the ones the casino's own prop asks about, and says so in its rules
    /// (`props::own`): Asgard's aren't counted.)
    fn note_jackpot(hub: &Hub, books: &mut Books) {
        let day = wall() / 86_400_000;
        let mut by: BTreeMap<u64, u32> = books.read(hub, JACKPOT_DAYS).unwrap_or_default();
        *by.entry(day).or_default() += 1;
        by.retain(|d, _| d + 28 > day);
        books.write(JACKPOT_DAYS, &by);
    }

    /// A round, counted in its game's statistics; and its win on the game's lists of biggest and
    /// luckiest, if it's one of them.
    fn count_round(hub: &Hub, st: &mut State, uid: &str, key: &str, win: &BigWin, now: u64) {
        let add = |p: &mut PeriodStats| {
            p.rounds += 1;
            p.wagered += win.wagered;
            p.paid += win.paid;
        };
        let (hour, day) = (now / 3_600_000, now / 86_400_000);
        let mut hours: BTreeMap<u64, PeriodStats> = Self::meta_json(hub, &format!("{HOURS}{key}"));
        add(hours.entry(hour).or_default());
        hours.retain(|h, _| h + 24 > hour);
        Self::set_meta_json(hub, &format!("{HOURS}{key}"), &hours);
        let mut days: BTreeMap<u64, PeriodStats> = Self::meta_json(hub, &format!("{DAYS}{key}"));
        add(days.entry(day).or_default());
        days.retain(|d, _| d + 28 > day);
        Self::set_meta_json(hub, &format!("{DAYS}{key}"), &days);
        let mut all: PeriodStats = Self::meta_json(hub, &format!("{ALL_TIME}{key}"));
        add(&mut all);
        Self::set_meta_json(hub, &format!("{ALL_TIME}{key}"), &all);
        st.casino.playing.entry(key.to_string()).or_default().insert(uid.to_string(), now);
        if win.paid == 0 {
            return;
        }
        // The biggest (chips back) and the luckiest (times the bet, winners only).
        let mult = |w: &BigWin| casino::multiple_x100(w.paid, w.wagered);
        for (list, better) in [(BIG, &(|a: &BigWin, b: &BigWin| a.paid > b.paid) as &dyn Fn(&BigWin, &BigWin) -> bool), (LUCKY, &|a: &BigWin, b: &BigWin| mult(a) > mult(b))] {
            if list == LUCKY && win.paid <= win.wagered {
                continue;
            }
            let k = format!("{list}{key}");
            let mut wins: Vec<BigWin> = Self::meta_json(hub, &k);
            if wins.len() >= LIST_KEEP && !wins.iter().any(|w| better(win, w)) {
                continue;
            }
            let at = wins.iter().position(|w| better(win, w)).unwrap_or(wins.len());
            wins.insert(at, win.clone());
            wins.truncate(LIST_KEEP);
            Self::set_meta_json(hub, &k, &wins);
        }
    }

    /// A game's statistics, for its Info panel.
    fn game_stats(hub: &Hub, st: &mut State, key: &str, now: u64) -> GameStats {
        let (hour, day) = (now / 3_600_000, now / 86_400_000);
        let sum = |m: &BTreeMap<u64, PeriodStats>, keep: &dyn Fn(u64) -> bool| {
            m.iter().filter(|(k, _)| keep(**k)).fold(PeriodStats::default(), |mut a, (_, p)| {
                a.rounds += p.rounds;
                a.wagered += p.wagered;
                a.paid += p.paid;
                a
            })
        };
        let hours: BTreeMap<u64, PeriodStats> = Self::meta_json(hub, &format!("{HOURS}{key}"));
        let days: BTreeMap<u64, PeriodStats> = Self::meta_json(hub, &format!("{DAYS}{key}"));
        let periods = vec![
            sum(&hours, &|h| h + 24 > hour),
            sum(&days, &|d| d + 7 > day),
            sum(&days, &|d| d + 28 > day),
            Self::meta_json(hub, &format!("{ALL_TIME}{key}")),
        ];
        let who = st.casino.playing.entry(key.to_string()).or_default();
        who.retain(|_, at| now.saturating_sub(*at) < PLAYING_MS);
        GameStats {
            key: key.to_string(),
            periods,
            playing: who.len() as u32,
            big: Self::meta_json(hub, &format!("{BIG}{key}")),
            lucky: Self::meta_json(hub, &format!("{LUCKY}{key}")),
        }
    }

    fn at_risk(hub: &Hub) -> BTreeMap<String, u64> {
        hub.db.meta_json(AT_RISK).unwrap_or_default()
    }

    /// Writes down what someone has riding in the casino (a blackjack hand, the craps table).
    fn note_at_risk(hub: &Hub, uid: &str, p: &Player) {
        let chips = p.owed + p.bj.as_ref().map(|h| h.round.wagered()).unwrap_or(0) + p.craps.bets.total();
        let mut all = Self::at_risk(hub);
        if chips == 0 {
            if all.remove(uid).is_none() {
                return;
            }
        } else {
            all.insert(uid.to_string(), chips);
        }
        if let Ok(j) = serde_json::to_string(&all) {
            let _ = hub.db.amend_meta(AT_RISK, &j);
        }
    }

    /// Once, after the server starts: chips left riding when it stopped go back to their owners. (If the list can't be read just now, that's done as soon as it can, and nobody plays before it is
    /// ([`Self::casino`]): what's riding by then would be given back as well. And whoever can't be paid stays on it, for the next time.)
    pub(super) fn casino_after_restart(hub: &Hub, st: &mut State) {
        if st.casino.refunded {
            return;
        }
        let misread = hub.db.misread();
        let mut all = Self::at_risk(hub);
        if hub.db.misread() != misread {
            return;
        }
        st.casino.refunded = true;
        for (uid, chips) in all.clone() {
            let (mut rec, _) = hub.db.poker_record(&uid);
            rec.chips += chips;
            all.remove(&uid);
            // (Paid and off the list at once: whenever the server stops, they've been paid once.)
            let also = BTreeMap::from([(AT_RISK.to_string(), serde_json::to_string(&all).expect("names and numbers"))]);
            match hub.db.set_poker_record_and(&uid, &rec, st.held(&uid), &also) {
                Ok(()) => info!(chips, "casino: chips riding when the server stopped were given back"),
                Err(e) => {
                    tracing::error!(chips, "casino: {uid}'s chips that were riding when the server stopped couldn't be given back ({e}): they stay written down");
                    all.insert(uid.clone(), chips);
                    player(hub, &mut st.casino, &uid).owed = chips;
                }
            }
        }
    }

    fn tell_casino(hub: &Hub, st: &State, res: CasinoRes) {
        // (A big win at a game apps before 0.12.0 don't know: only to the apps that do.)
        let new = matches!(&res, CasinoRes::BigWin { win } if win.game.is_new());
        for uid in &st.casino.watchers {
            let ev = Event::Poker { msg: ToApp::Casino { res: res.clone() } };
            if new { hub.send_to_user_casino_next(uid, ev) } else { hub.send_to_user(uid, ev) }
        }
    }

    fn casino_view(hub: &Hub, st: &mut State, uid: &str, next: bool) -> CasinoView {
        let (rec, _) = hub.db.poker_record(uid);
        let p = player(hub, &mut st.casino, uid);
        let commit = casino::commit(&p.seed);
        let (nonce, blackjack, craps_table) = (p.nonce, p.bj.as_ref().map(|h| h.round.view()), p.craps.clone());
        let shows = p.shows.values().map(Show::open).collect();
        let friday = st.tourneys.values().find(|t| t.host == tourney::FRIDAY_HOST && t.phase == pyr_poker::net::TourneyPhase::Registering);
        let (friday_ms, friday_prize) = match friday {
            Some(t) => (t.rules.start_ms, t.prize_pool()),
            None => (tourney::next_friday_night(wall()), tourney::FRIDAY_FLOOR + Self::friday_pool(hub)),
        };
        CasinoView {
            chips: rec.chips,
            commit,
            nonce,
            jackpot: Self::jackpot(hub),
            friday_ms,
            friday_prize,
            big_wins: Self::big_wins(hub).into_iter().filter(|w| next || !w.game.is_new()).collect(),
            blackjack,
            craps: craps_table,
            stats: rec.casino.clone(),
            dragon: next.then(|| DragonView { growth: Self::dragon_growth(hub, uid), pools: Self::dragon_pools(hub) }),
            row_pools: Self::row_pools(hub),
            playing: Self::playing(st, wall()),
            here: Self::here(&st.casino.playing, |uid| hub.member(uid).is_some_and(|m| m.online)),
            shows,
            kept: Self::kept(hub, uid),
            pots: Self::pots(hub, &Books::default()),
            numbers: show::changed(),
        }
    }

    /// How many have played a round of each game in the last five minutes (the games someone
    /// has), for the floor's tiles.
    fn playing(st: &mut State, now: u64) -> Vec<(String, u32)> {
        st.casino.playing.retain(|_, who| {
            who.retain(|_, at| now.saturating_sub(*at) < PLAYING_MS);
            !who.is_empty()
        });
        let mut all: Vec<(String, u32)> = st.casino.playing.iter().map(|(key, who)| (key.clone(), who.len() as u32)).collect();
        all.sort();
        all
    }

    /// Who they are, whoever played last first (after `playing`, which leaves out those who've stopped). `shown`: whether everybody sees somebody as
    /// here. (Somebody invisible looks offline, and isn't named; and nor is anybody who's gone since.)
    fn here(playing: &HashMap<String, HashMap<String, u64>>, shown: impl Fn(&str) -> bool) -> Vec<(String, Vec<String>)> {
        let mut all: Vec<(String, Vec<String>)> = playing
            .iter()
            .map(|(key, who)| {
                let mut who: Vec<(&String, u64)> = who.iter().map(|(uid, at)| (uid, *at)).collect();
                who.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
                (key.clone(), who.into_iter().map(|(uid, _)| uid).filter(|uid| shown(uid.as_str())).take(pyr_poker::net::HERE).cloned().collect::<Vec<String>>())
            })
            .filter(|(_, who)| !who.is_empty())
            .collect();
        all.sort();
        all
    }

    fn dragon_growth(hub: &Hub, uid: &str) -> BTreeMap<u64, u32> {
        Self::meta_json(hub, &format!("{DRAGON}{uid}"))
    }

    fn dragon_pools(hub: &Hub) -> dragon::Pools {
        hub.db.meta_json(DRAGON_POOLS).unwrap_or_else(dragon::seed_pools)
    }

    /// A spin of Ember Dragon: from the dragon's growth at its bet (as the app was last told),
    /// the jackpots' pools with this spin's shares in; then the dragon's new growth kept, and a
    /// pool won started again from its seed (the house puts that in).
    #[allow(clippy::too_many_arguments)]
    fn casino_dragon(&self, hub: &Hub, st: &mut State, uid: &str, commit: [u8; 32], seed: [u8; 32], bet: u64, growth: u32, feature: pyr_poker::casino::feature::Feature) -> Result<CasinoRes, String> {
        dragon::check(bet, growth)?;
        let cost = Bet::DragonPlus { bet, growth, feature }.total();
        let (mut rec, _) = hub.db.poker_record(uid);
        let mut grown = Self::dragon_growth(hub, uid);
        if grown.get(&bet).copied().unwrap_or(0) != growth {
            return Err("out of step with the house: your dragon's grown since; try again".into());
        }
        let p = player(hub, &mut st.casino, uid);
        if casino::commit(&p.seed) != commit {
            return Err("out of step with the house: the casino is catching up, try again".into());
        }
        if cost > rec.chips {
            return Err(format!("that's {} chips, and you have {}", super::progress_chips(cost), super::progress_chips(rec.chips)));
        }
        rec.chips -= cost;
        let (server, nonce) = (p.seed, p.nonce);
        p.seed = SysRandom.seed();
        p.nonce += 1;
        let mut s = casino::stream(&server, &seed, Game::Dragon, nonce);
        Self::add_rake(hub, friday_share(Game::Dragon, cost));
        let mut pools = Self::dragon_pools(hub);
        for (pool, add) in pools.iter_mut().zip(dragon::pool_shares(cost)) {
            *pool += add;
        }
        let o = dragon::play_feature(bet, growth, pools, feature, &mut s);
        let mut books = Books::default();
        if let Some(r) = &o.respins {
            for j in dragon::Jackpot::ALL {
                let won = r.pooled[j.index()];
                if won > 0 {
                    pools[j.index()] = pools[j.index()].saturating_sub(won).max(j.seed());
                    info!(chips = won, jackpot = j.name(), "casino: an Ember Dragon jackpot was won");
                    Self::note_jackpot(hub, &mut books);
                }
            }
        }
        if let Ok(j) = serde_json::to_string(&pools) {
            let _ = hub.db.amend_meta(DRAGON_POOLS, &j);
        }
        grown.insert(bet, o.growth_after);
        Self::set_meta_json(hub, &format!("{DRAGON}{uid}"), &grown);
        let r = self.finish_round(hub, st, uid, rec, Outcome::Dragon(o), server, seed, nonce, None, books)?;
        Ok(CasinoRes::Round { round: Box::new(r) })
    }

    pub(super) fn casino(&self, hub: &Hub, st: &mut State, uid: &str, req: CasinoReq, casino: u8) -> Result<Option<ToApp>, String> {
        let next = casino >= pyr_poker::net::CASINO_012;
        Self::casino_after_restart(hub, st);
        if !st.casino.refunded {
            return Err("the house is having trouble with its books: try again in a moment".into());
        }
        Self::pay_back(hub, st, uid);
        self.play_out(hub, st, uid);
        let res = match req {
            CasinoReq::Open => {
                st.casino.watchers.insert(uid.to_string());
                CasinoRes::State { view: Self::casino_view(hub, st, uid, next) }
            }
            CasinoReq::Close => {
                st.casino.watchers.remove(uid);
                return Ok(None);
            }
            CasinoReq::Stats { key } => {
                let known = key.len() <= 40 && (Game::from_id(&key).is_some() || casino::slot_rtp_bp(&key).is_some());
                if !known {
                    return Err("there's no such game".into());
                }
                CasinoRes::Stats { view: Self::game_stats(hub, st, &key, wall()) }
            }
            CasinoReq::Play { commit, seed, bet } => {
                if (bet.game().is_new() && !next) || (bet.is_013() && casino < pyr_poker::net::CASINO_013) || (matches!(bet, Bet::Show(_)) && casino < pyr_poker::net::CASINO_SHOW) {
                    return Err("this game needs a newer Pyr".into());
                }
                match bet {
                    Bet::Dragon { bet, growth } => self.casino_dragon(hub, st, uid, commit, seed, bet, growth, pyr_poker::casino::feature::Feature::Spin)?,
                    Bet::DragonPlus { bet, growth, feature } => {
                        Bet::DragonPlus { bet, growth, feature }.check()?;
                        self.casino_dragon(hub, st, uid, commit, seed, bet, growth, feature)?
                    }
                    Bet::Show(bet) => self.casino_show(hub, st, uid, commit, seed, bet)?,
                    bet => self.casino_play(hub, st, uid, commit, seed, bet)?,
                }
            }
            CasinoReq::Blackjack { action } => self.casino_blackjack(hub, st, uid, action)?,
            CasinoReq::CrapsBets { bets } => {
                let (mut rec, _) = hub.db.poker_record(uid);
                let p = player(hub, &mut st.casino, uid);
                craps::check_change(&p.craps, &bets)?;
                let (old, new) = (p.craps.bets.total(), bets.total());
                if new > old {
                    let more = new - old;
                    if more > rec.chips {
                        return Err("you don't have the chips for that".into());
                    }
                    rec.chips -= more;
                } else {
                    rec.chips += old - new;
                }
                p.craps.bets = bets;
                let table = p.craps.clone();
                Self::note_at_risk(hub, uid, p);
                let held = st.held(uid);
                hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
                CasinoRes::Craps { table, chips: rec.chips }
            }
            CasinoReq::Cheer { cheer, drink } => Self::cheer(hub, st, uid, cheer, drink)?,
            CasinoReq::Say { machine, round, after, way } => self.casino_say(hub, st, uid, machine, round, after, way, next)?,
            CasinoReq::Stands { machine, round } => Self::stands(hub, st, uid, machine, round, next),
            CasinoReq::CrapsRoll { commit, seed } => {
                let p = player(hub, &mut st.casino, uid);
                if casino::commit(&p.seed) != commit {
                    return Err("out of step with the house: the casino is catching up, try again".into());
                }
                if p.craps.bets.is_empty() {
                    return Err("put a bet down first".into());
                }
                let (server, nonce) = (p.seed, p.nonce);
                let mut s = casino::stream(&server, &seed, Game::Craps, nonce);
                let (table, o) = craps::play(&p.craps, &mut s);
                p.craps = table.clone();
                p.seed = SysRandom.seed();
                p.nonce += 1;
                Self::note_at_risk(hub, uid, p);
                Self::add_rake(hub, friday_share(Game::Craps, o.wagered));
                let (rec, _) = hub.db.poker_record(uid);
                let round = self.finish_round(hub, st, uid, rec, Outcome::Craps(o), server, seed, nonce, Some(table), Books::default())?;
                CasinoRes::Round { round: Box::new(round) }
            }
        };
        Ok(Some(ToApp::Casino { res }))
    }

    fn kept(hub: &Hub, uid: &str) -> Vec<(u8, u64, u8, u64)> {
        Self::meta_json(hub, &format!("{KEPT}{uid}"))
    }

    /// Rounds of theirs that can't be gone on with any more (the machine's played by other numbers since, or isn't there): what each cost goes back to them, or what it had won so far, if that's
    /// more. (First of all, whatever they've asked for: what's read of their record after this has it.)
    fn pay_back(hub: &Hub, st: &mut State, uid: &str) {
        let mut books = Books::anew(hub);
        let p = player(hub, &mut st.casino, uid);
        if p.gone.is_empty() {
            return;
        }
        let back: u64 = p.gone.iter().map(|s| s.cost.max(s.won)).sum();
        books.waits(uid, p.shows.values());
        let (mut rec, _) = hub.db.poker_record(uid);
        rec.chips += back;
        let held = st.held(uid);
        match books.put(hub, uid, &rec, held) {
            Ok(()) => {
                info!(chips = back, "casino: rounds on a machine that's played by other numbers now were paid back");
                player(hub, &mut st.casino, uid).gone.clear();
            }
            Err(e) => tracing::error!("casino: rounds that can't be gone on with couldn't be paid back: {e}"),
        }
    }

    /// Rounds of theirs that wait on a slot that's closed: they're played to their end for them, the first way there is each time (where there's something to be lost, that's to keep it), and paid as
    /// ever. (As soon as they're back in the casino, not the moment it closes: if it's open again by then, it's theirs to play.)
    fn play_out(&self, hub: &Hub, st: &mut State, uid: &str) {
        let closed: Vec<u8> = player(hub, &mut st.casino, uid).shows.keys().copied().filter(|m| Self::slot_closed(hub, *m)).collect();
        for machine in closed {
            while let Some(mut round) = player(hub, &mut st.casino, uid).shows.get(&machine).cloned() {
                round.said.push(0);
                let books = Books::anew(hub);
                let (rec, _) = hub.db.poker_record(uid);
                if let Err(e) = self.shown(hub, st, uid, rec, round, books) {
                    // (It waits, then, for the next time.)
                    tracing::error!("casino: a round on a slot that's closed couldn't be played out: {e}");
                    break;
                }
            }
        }
    }

    /// A round on one of the new slots: its first part; and the rest of it, where there's nothing to be said in between.
    fn casino_show(&self, hub: &Hub, st: &mut State, uid: &str, commit: [u8; 32], seed: [u8; 32], bet: show::Bet) -> Result<CasinoRes, String> {
        bet.check()?;
        // (Not which: its host is out of the casino, and nothing there tells of them any more. An older Pyr still shows the slot, and says this as it is.)
        if Self::slot_closed(hub, bet.machine) {
            return Err("That slot is closed for now: the others are open".into());
        }
        let total = bet.total();
        let mut books = Books::anew(hub);
        let (mut rec, _) = hub.db.poker_record(uid);
        if Self::kept(hub, uid).iter().find(|k| (k.0, k.1, k.2) == bet.keeps_at()).map_or(0, |k| k.3) != bet.kept {
            return Err("out of step with the house: what the machine keeps for you has changed since; try again".into());
        }
        let p = player(hub, &mut st.casino, uid);
        // (First of all: another Pyr of theirs may have begun a round there that this one knows nothing of. It's told how everything stands then, and that's in it.)
        if casino::commit(&p.seed) != commit {
            return Err("out of step with the house: the casino is catching up, try again".into());
        }
        if p.shows.contains_key(&bet.machine) {
            return Err("there's a bonus of yours waiting on this machine: play that first".into());
        }
        if total > rec.chips {
            return Err(format!("that's {} chips, and you have {}", super::progress_chips(total), super::progress_chips(rec.chips)));
        }
        bet.is_for(rec.chips, rec.top_bet)?;
        // (What's opened to them is theirs from before this one goes: a spin that's lost doesn't close it again.)
        if let Some(stake) = rec.tops() {
            let held = st.held(uid);
            let gains = progress::Gains { stake: Some(stake), ..Default::default() }.view(0);
            hub.send_poker(uid, ToApp::Record { me: Self::view(hub, uid, &rec, held), gains: Some(gains) });
        }
        let p = player(hub, &mut st.casino, uid);
        rec.chips -= total;
        let round = Show { bet, nonce: p.nonce, seed: p.seed, client: seed, said: Vec::new(), since: None, numbers: show::numbers(bet.machine), cost: total, won: 0 };
        let mine = (p.seed, p.nonce);
        p.seed = SysRandom.seed();
        p.nonce += 1;
        // (Its jackpots grow with every spin before that's made: this one's in them. What's bought has nothing to do with them.)
        if let Some(mut pots) = Self::pots_at(hub, &books, &bet).filter(|_| bet.bought() == 0) {
            pots.2.iter_mut().for_each(|n| *n += 1);
            Self::set_pots(hub, &mut books, pots);
        }
        // (And every spin of Pyr Sevens is in the Phoenix Jackpot.)
        if bet.machine == show::BLUFF && bet.bought() == 0 {
            let fed = books.phoenix(hub) + show::bluff::feeds(bet.bet);
            books.write(JACKPOT, &fed);
        }
        let res = self.shown(hub, st, uid, rec, round, books);
        if res.is_err() {
            // (It hasn't happened, then: the house's word for it is as good as it was.)
            let p = player(hub, &mut st.casino, uid);
            (p.seed, p.nonce) = mine;
        } else {
            Self::add_rake(hub, friday_share(Game::Reels, bet.shares()));
        }
        res
    }

    /// What I said a round goes on with. (A word for another round than the one that waits there, or one that's been heard already: it changes nothing, and I'm told how that round of mine stands.)
    #[allow(clippy::too_many_arguments)]
    fn casino_say(&self, hub: &Hub, st: &mut State, uid: &str, machine: u8, commit: [u8; 32], after: u32, way: u8, next: bool) -> Result<CasinoRes, String> {
        let books = Books::anew(hub);
        let p = player(hub, &mut st.casino, uid);
        let Some(mut round) = p.shows.get(&machine).filter(|s| casino::commit(&s.seed) == commit && s.said.len() == after as usize).cloned() else {
            return Ok(Self::stands(hub, st, uid, machine, commit, next));
        };
        round.said.push(way);
        // (One that isn't a way to go on changes nothing.)
        show::round(&round.bet, &round.round_seed(), &round.said)?;
        let (rec, _) = hub.db.poker_record(uid);
        self.shown(hub, st, uid, rec, round, books)
    }

    /// What's become of a round of mine there: as far as it's gone, if it waits for a word; the end of it once more, if it's the last one that was over there; or, if there's nothing known of it any
    /// more, the casino as it is. Nothing's changed by it.
    fn stands(hub: &Hub, st: &mut State, uid: &str, machine: u8, commit: [u8; 32], next: bool) -> CasinoRes {
        let (chips, books) = (hub.db.poker_record(uid).0.chips, Books::default());
        let p = player(hub, &mut st.casino, uid);
        let (next_commit, next_nonce) = (casino::commit(&p.seed), p.nonce);
        if let Some(s) = p.shows.get(&machine).filter(|s| casino::commit(&s.seed) == commit) {
            return CasinoRes::Show { open: Box::new(s.open()), chips, next_commit, next_nonce, pots: Self::pots_at(hub, &books, &s.bet) };
        }
        if let Some(r) = p.over.get(&machine).filter(|r| r.commit == commit) {
            let pots = if let Outcome::Show(o) = &r.outcome { Self::pots_at(hub, &books, &o.bet) } else { None };
            return CasinoRes::Round { round: Box::new(RoundView { again: true, next_commit, next_nonce, chips, jackpot: Self::jackpot(hub), pots, ..r.clone() }) };
        }
        CasinoRes::State { view: Self::casino_view(hub, st, uid, next) }
    }

    /// A round as far as it's gone: paid out and over, or kept till I say how it goes on. (Nothing's as it says here till all of it's been written, at once.)
    fn shown(&self, hub: &Hub, st: &mut State, uid: &str, rec: Record, mut round: Show, mut books: Books) -> Result<CasinoRes, String> {
        let machine = round.bet.machine;
        match show::Outcome::of(&round.bet, &round.round_seed(), &round.said)? {
            Ok(mut o) => {
                let (won, phoenix) = (o.jackpot(), o.phoenix());
                if let Some(mut pots) = won.and_then(|_| Self::pots_at(hub, &books, &o.bet)) {
                    o = o.takes(round.since, &mut pots.2);
                    Self::set_pots(hub, &mut books, pots);
                }
                if phoenix {
                    let pool = books.phoenix(hub);
                    o = o.with(show::chips(round.bet.bet, show::bluff::phoenix_wins(pool)));
                    // (The house puts the seed back in once it's won.)
                    books.write(JACKPOT, &pool.saturating_sub(o.pot).max(slots::JACKPOT_SEED));
                    Self::note_jackpot(hub, &mut books);
                }
                let p = player(hub, &mut st.casino, uid);
                if p.shows.contains_key(&machine) {
                    books.waits(uid, p.shows.values().filter(|s| s.bet.machine != machine).chain(&p.gone));
                }
                if o.keeps != round.bet.kept {
                    let (mut kept, at) = (Self::kept(hub, uid), round.bet.keeps_at());
                    kept.retain(|k| (k.0, k.1, k.2) != at);
                    if o.keeps > 0 {
                        kept.push((at.0, at.1, at.2, o.keeps));
                    }
                    books.write(&format!("{KEPT}{uid}"), &kept);
                }
                let (paid, pot) = (o.paid, o.pot);
                let r = self.finish_round(hub, st, uid, rec, Outcome::Show(o), round.seed, round.client, round.nonce, None, books)?;
                let p = player(hub, &mut st.casino, uid);
                p.shows.remove(&machine);
                p.over.insert(machine, r.clone());
                if won > Some(0) {
                    info!(chips = paid, jackpot = show::asgard::TALES[won.unwrap_or(0)], "casino: a jackpot on Fortune of Asgard was won");
                }
                if phoenix {
                    info!(chips = pot, "casino: the Phoenix Jackpot was won");
                }
                if machine == show::ASGARD {
                    Self::tell_pots(hub, st, won.is_some());
                }
                Ok(CasinoRes::Round { round: Box::new(r) })
            }
            Err(stand) => {
                let pots = Self::pots_at(hub, &books, &round.bet);
                if round.since.is_none() && show::asgard::on_the_bridge(&stand).is_some() {
                    round.since = pots.map(|p| p.2);
                }
                round.won = show::chips(round.bet.bet, stand.paid + stand.aboard);
                let p = player(hub, &mut st.casino, uid);
                books.waits(uid, p.shows.values().filter(|s| s.bet.machine != machine).chain([&round]).chain(&p.gone));
                let held = st.held(uid);
                books.put(hub, uid, &rec, held)?;
                let p = player(hub, &mut st.casino, uid);
                let (open, next_commit, next_nonce) = (Box::new(round.open()), casino::commit(&p.seed), p.nonce);
                p.shows.insert(machine, round);
                Ok(CasinoRes::Show { open, chips: rec.chips, next_commit, next_nonce, pots })
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn casino_play(&self, hub: &Hub, st: &mut State, uid: &str, commit: [u8; 32], seed: [u8; 32], bet: Bet) -> Result<CasinoRes, String> {
        bet.check()?;
        let total = bet.total();
        let (mut rec, _) = hub.db.poker_record(uid);
        let p = player(hub, &mut st.casino, uid);
        if casino::commit(&p.seed) != commit {
            return Err("out of step with the house: the casino is catching up, try again".into());
        }
        if matches!(bet, Bet::Blackjack { .. }) && p.bj.is_some() {
            return Err("finish your blackjack hand first".into());
        }
        if total > rec.chips {
            return Err(format!("that's {} chips, and you have {}", super::progress_chips(total), super::progress_chips(rec.chips)));
        }
        rec.chips -= total;
        let game = bet.game();
        let (server, nonce) = (p.seed, p.nonce);
        p.seed = SysRandom.seed();
        p.nonce += 1;
        let mut s = casino::stream(&server, &seed, game, nonce);
        Self::add_rake(hub, friday_share(game, total));
        if let Bet::Blackjack { chips } = bet {
            let round = blackjack::Round::deal(chips, s);
            if round.phase == blackjack::Phase::Over {
                // A blackjack (the player's or the dealer's) is over as it's dealt.
                let o = Outcome::Blackjack(round.outcome());
                let r = self.finish_round(hub, st, uid, rec, o, server, seed, nonce, None, Books::default())?;
                return Ok(CasinoRes::Round { round: Box::new(r) });
            }
            let view = round.view();
            p.bj = Some(Hand { round, seed: server, client: seed, nonce });
            let next_commit = casino::commit(&p.seed);
            let next_nonce = p.nonce;
            Self::note_at_risk(hub, uid, p);
            let held = st.held(uid);
            hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
            return Ok(CasinoRes::Blackjack { view, chips: rec.chips, next_commit, next_nonce });
        }
        // The jackpot grows by its share of every spin (before the spin, so it's in this one).
        let mut pool = Self::jackpot(hub);
        // (A feature that spins the reels feeds it as a spin does; a bought bonus doesn't.)
        match bet {
            Bet::Slots { line_bet } => pool += slots::jackpot_share(line_bet),
            Bet::SlotsPlus { line_bet, feature } if feature.spins() => pool += slots::jackpot_share(line_bet),
            _ => {}
        }
        // A progressive Reel Row machine's pool grows by its share of every round there (in
        // this one already), and is what the round plays with.
        let row = match &bet {
            Bet::Row { machine, .. } | Bet::Remaster { machine, .. } if reelrow::progressive(*machine) => Some((*machine, Self::row_pool(hub, *machine) + reelrow::pool_share(*machine, bet.total()))),
            _ => None,
        };
        let o = casino::play(&bet, &mut s, row.map(|r| r.1).unwrap_or(pool))?;
        let pool_won = match &o {
            Outcome::Row(ro) => Some(ro.bonus.as_ref().map(|b| b.top).unwrap_or(0)),
            Outcome::Remaster(ro) => Some(ro.pool_won()),
            _ => None,
        };
        let mut books = Books::default();
        if let (Some((machine, mut rp)), Some(won)) = (row, pool_won) {
            rp = rp.saturating_sub(won).max(reelrow::POOL_SEED);
            Self::set_row_pool(hub, machine, rp);
            if won > 0 {
                info!(chips = won, machine, "casino: a Reel Row progressive jackpot was won");
                Self::note_jackpot(hub, &mut books);
            }
        }
        if let Outcome::Slots(so) = &o {
            pool = pool.saturating_sub(so.jackpot_won);
            if pool < slots::JACKPOT_SEED {
                // (The house puts the seed back in once it's won.)
                pool = slots::JACKPOT_SEED;
            }
            Self::set_jackpot(hub, pool);
            if so.jackpot_won > 0 {
                info!(chips = so.jackpot_won, "casino: the Phoenix Jackpot was won");
                Self::note_jackpot(hub, &mut books);
            }
        }
        let r = self.finish_round(hub, st, uid, rec, o, server, seed, nonce, None, books)?;
        Ok(CasinoRes::Round { round: Box::new(r) })
    }

    fn casino_blackjack(&self, hub: &Hub, st: &mut State, uid: &str, action: blackjack::Action) -> Result<CasinoRes, String> {
        let (mut rec, _) = hub.db.poker_record(uid);
        let p = player(hub, &mut st.casino, uid);
        let Some(hand) = p.bj.as_mut() else {
            return Err("there's no blackjack hand to play: deal one first".into());
        };
        let cost = hand.round.cost(action);
        if cost > rec.chips {
            return Err(format!("{} takes {} more chips, and you have {}", action.name(), super::progress_chips(cost), super::progress_chips(rec.chips)));
        }
        hand.round.act(action)?;
        rec.chips -= cost;
        Self::add_rake(hub, friday_share(Game::Blackjack, cost));
        if hand.round.phase == blackjack::Phase::Over {
            let Hand { round, seed, client, nonce } = p.bj.take().unwrap();
            Self::note_at_risk(hub, uid, p);
            let r = self.finish_round(hub, st, uid, rec, Outcome::Blackjack(round.outcome()), seed, client, nonce, None, Books::default())?;
            return Ok(CasinoRes::Round { round: Box::new(r) });
        }
        let view = hand.round.view();
        let (next_commit, next_nonce) = (casino::commit(&p.seed), p.nonce);
        Self::note_at_risk(hub, uid, p);
        let held = st.held(uid);
        hub.db.set_poker_record(uid, &rec, held).map_err(|e| e.to_string())?;
        Ok(CasinoRes::Blackjack { view, chips: rec.chips, next_commit, next_nonce })
    }

    /// A big win's moment begins (its cheer: the time, or just after the last one given).
    fn new_moment(st: &mut State, uid: &str, now: u64) -> u64 {
        st.casino.moments.retain(|_, m| now.saturating_sub(m.at_ms) < MOMENT_MS);
        let cheer = now.max(st.casino.last_cheer + 1);
        st.casino.last_cheer = cheer;
        st.casino.moments.insert(cheer, Moment { winner: uid.to_string(), at_ms: now, congrats: BTreeSet::new(), drinks: BTreeSet::new() });
        cheer
    }

    /// Congrats! for someone's big win, or a drink (my chips to them), while its moment lasts:
    /// each once, and never for my own.
    fn cheer(hub: &Hub, st: &mut State, uid: &str, cheer: u64, drink: bool) -> Result<CasinoRes, String> {
        let now = wall();
        st.casino.moments.retain(|_, m| now.saturating_sub(m.at_ms) < MOMENT_MS);
        let Some(m) = st.casino.moments.get_mut(&cheer) else {
            return Err("That win's moment has passed.".into());
        };
        if m.winner == uid {
            return Err("That's your own win.".into());
        }
        let winner = m.winner.clone();
        if !drink {
            if !m.congrats.insert(uid.to_string()) {
                return Err("You congratulated them already.".into());
            }
        } else {
            if m.drinks.contains(uid) {
                return Err("You bought them a drink already.".into());
            }
            let (mut mine, _) = hub.db.poker_record(uid);
            if mine.chips < CHEER_DRINK_CHIPS {
                return Err("You don't have the chips for a drink.".into());
            }
            m.drinks.insert(uid.to_string());
            mine.chips -= CHEER_DRINK_CHIPS;
            let held = st.held(uid);
            hub.db.set_poker_record(uid, &mine, held).map_err(|e| e.to_string())?;
            let (mut theirs, _) = hub.db.poker_record(&winner);
            theirs.chips += CHEER_DRINK_CHIPS;
            let their_held = st.held(&winner);
            hub.db.set_poker_record(&winner, &theirs, their_held).map_err(|e| e.to_string())?;
            // (Each sees their chips as they are now, as 0.13.28 tells them: before the words.)
            hub.send_poker(&winner, ToApp::Record { me: Self::view(hub, &winner, &theirs, their_held), gains: None });
            hub.send_poker(uid, ToApp::Record { me: Self::view(hub, uid, &mine, held), gains: None });
        }
        let chips = if drink { CHEER_DRINK_CHIPS } else { 0 };
        hub.send_poker(&winner, ToApp::Casino { res: CasinoRes::Cheered { from: Self::name_of(hub, uid), drink, chips, cheer } });
        Ok(CasinoRes::CheerSent { cheer, drink })
    }

    /// A round, counted in its game's statistics; a big win goes on the floor's ticker, for
    /// everyone in the casino.
    pub(super) fn round_counted(hub: &Hub, st: &mut State, uid: &str, o: &Outcome) {
        let (wagered, paid) = (o.wagered(), match o {
            Outcome::Craps(c) => c.paid + c.kept,
            _ => o.paid(),
        });
        // (Asgard's Mini is one for every day; its Major and its Grand are what everybody hears of.)
        let jackpot = matches!(o, Outcome::Slots(s) if s.jackpot_won > 0) || matches!(o, Outcome::Dragon(d) if !d.jackpots().is_empty()) || matches!(o, Outcome::Show(s) if s.jackpot() > Some(0) || s.phoenix());
        let key = o.stats_key();
        // Embers on the Bonfire, and its cut of the bet. (Of a slot's spin for millions, what one for 100,000 has.)
        let shares = if let Outcome::Show(s) = o { s.bet.shares() } else { wagered };
        Self::bonfire_add(hub, st, uid, shares, &mut SysRandom);
        let mut win = BigWin { name: Self::name_of(hub, uid), game: o.game(), wagered, paid, what: o.headline(), at_ms: wall(), key: key.clone(), cheer: 0, extra: Default::default() };
        let big = jackpot || (paid >= 1_000 && paid >= wagered.saturating_mul(20)) || paid.saturating_sub(wagered) >= a_lot(o);
        if big && has_moment(jackpot, wagered, paid, a_lot(o)) {
            win.cheer = Self::new_moment(st, uid, win.at_ms);
        }
        Self::count_round(hub, st, uid, &key, &win, wall());
        if big {
            let mut wins = Self::big_wins(hub);
            wins.insert(0, win.clone());
            wins.truncate(WINS_KEEP);
            if let Ok(j) = serde_json::to_string(&wins) {
                let _ = hub.db.amend_meta(WINS, &j);
            }
            Self::tell_casino(hub, st, CasinoRes::BigWin { win });
        }
    }

    /// Pays a round out, keeps the record, tells the casino of a big win, and shows the house's
    /// seed.
    #[allow(clippy::too_many_arguments)]
    fn finish_round(&self, hub: &Hub, st: &mut State, uid: &str, mut rec: Record, o: Outcome, server: [u8; 32], client: [u8; 32], nonce: u64, craps_after: Option<craps::Table>, books: Books) -> Result<RoundView, String> {
        rec.chips += o.paid();
        let g = progress::apply_casino(&mut rec, &o, super::today());
        let held = st.held(uid);
        books.put(hub, uid, &rec, held)?;
        // (Every round: experience, Ember Back and the missions move with each, as 0.13.28 told
        // them; what there is to celebrate comes with it.)
        let gains = g.any().then(|| g.view(o.paid() as i64 - o.wagered() as i64));
        hub.send_poker(uid, ToApp::Record { me: Self::view(hub, uid, &rec, held), gains });
        Self::round_counted(hub, st, uid, &o);
        let jackpot_pool = Self::jackpot(hub);
        // (The pool's fed on Pyr Sevens, the old one and the new; it's told at once when it's been won.)
        let (feeds, won) = match &o {
            Outcome::Slots(s) => (true, s.jackpot_won > 0),
            Outcome::Show(s) => (s.bet.machine == show::BLUFF, s.phoenix()),
            _ => (false, false),
        };
        if feeds && (won || wall().saturating_sub(st.casino.jackpot_told) >= JACKPOT_TELL_MS) {
            st.casino.jackpot_told = wall();
            Self::tell_casino(hub, st, CasinoRes::Jackpot { pool: jackpot_pool, pots: Vec::new() });
        }
        let pots = if let Outcome::Show(s) = &o { Self::pots_at(hub, &Books::default(), &s.bet) } else { None };
        let p = player(hub, &mut st.casino, uid);
        Ok(RoundView {
            nonce,
            commit: casino::commit(&server),
            server_seed: server,
            client_seed: client,
            outcome: o,
            next_commit: casino::commit(&p.seed),
            next_nonce: p.nonce,
            chips: rec.chips,
            jackpot: jackpot_pool,
            craps: craps_after,
            pots,
            again: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use pyr_poker::casino::{baccarat, roulette};
    use pyr_poker::net::{CasinoView, ToServer};
    use pyr_poker::progress::STARTING_CHIPS;

    use super::*;
    use crate::db::Db;

    fn hub() -> std::sync::Arc<Hub> {
        let dir = std::env::temp_dir().join(format!("pyr-casino-test-{}", std::process::id()));
        Hub::new(Db::open_in_memory().unwrap(), [0; 32], "127.0.0.1".into(), 1, dir)
    }

    fn ask(hub: &Hub, uid: &str, req: CasinoReq) -> Result<CasinoRes, String> {
        match hub.poker.handle(hub, uid, false, ToServer::Casino { req })? {
            Some(ToApp::Casino { res }) => Ok(res),
            other => Err(format!("unexpected {other:?}")),
        }
    }

    fn open(hub: &Hub, uid: &str) -> CasinoView {
        match ask(hub, uid, CasinoReq::Open).unwrap() {
            CasinoRes::State { view } => view,
            other => panic!("{other:?}"),
        }
    }

    /// Someone who's played before (well into level 50, today's missions done): a round pays
    /// only what it pays, no level's chips or mission's on top, for the sums below.
    fn seasoned(hub: &Hub, uid: &str) {
        use pyr_poker::{levels, progress::Missions};
        let mut rec = pyr_poker::progress::Record::new();
        rec.xp = levels::xp_for(50) + 10;
        rec.achievements.insert("casino_first".into());
        let today = super::super::today();
        let ids = levels::missions_for(today);
        rec.missions = Missions { day: today, ids: ids.to_vec(), progress: ids.iter().map(|i| levels::MISSIONS[*i as usize].goal).collect(), done: vec![true; 3], all_paid: true, ..Default::default() };
        hub.db.set_poker_record(uid, &rec, 0).unwrap();
    }

    /// A word for whatever round of theirs waits for one there (for none at all, if there isn't any).
    fn say(hub: &Hub, uid: &str, machine: u8, way: u8) -> CasinoReq {
        let st = hub.poker.state.lock();
        let (round, after) = st.casino.players.get(uid).and_then(|p| p.shows.get(&machine)).map_or(([0; 32], 0), |s| (casino::commit(&s.seed), s.said.len() as u32));
        CasinoReq::Say { machine, round, after, way }
    }

    /// The same as an app asks that knows the new slots.
    fn ask_new(hub: &Hub, uid: &str, req: CasinoReq) -> Result<CasinoRes, String> {
        match hub.poker.handle_from(hub, uid, false, pyr_poker::net::CASINO_SHOW, ToServer::Casino { req })? {
            Some(ToApp::Casino { res }) => Ok(res),
            other => Err(format!("unexpected {other:?}")),
        }
    }

    fn with_chips(hub: &Hub, uid: &str, chips: u64) {
        seasoned(hub, uid);
        let mut rec = hub.db.poker_record(uid).0;
        rec.chips = chips;
        hub.db.set_poker_record(uid, &rec, 0).unwrap();
    }

    /// A round begun there, with whatever the machine keeps for them.
    fn begins(hub: &Hub, uid: &str, machine: u8, play: u8) -> CasinoReq {
        let (v, at) = (open(hub, uid), show::Bet { machine, bet: 100, play, kept: 0 });
        let kept = v.kept.iter().find(|k| (k.0, k.1, k.2) == at.keeps_at()).map_or(0, |k| k.3);
        CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(show::Bet { kept, ..at }) }
    }

    /// (Dec 29) My connection goes just as I say something, or I've got it open on two of my Pyrs: a word's for one round, after so many others, so it's heard once however often it comes; and whoever
    /// asks what's become of a round is told all there is of it. Neither changes anything. On every machine, whatever's bought there, to the end of it.
    #[test]
    fn a_word_is_heard_once() {
        let hub = hub();
        with_chips(&hub, "alice", 100_000_000);
        // (So far along that nothing they do in all of it is a level's worth: those pay chips too.)
        let mut rec = hub.db.poker_record("alice").0;
        rec.xp = pyr_poker::levels::xp_for(100) + 10;
        hub.db.set_poker_record("alice", &rec, 0).unwrap();
        let ask = |req: CasinoReq| ask_new(&hub, "alice", req);
        // (Everything that's kept of theirs, and of the house's.)
        let books = || (hub.db.poker_record("alice"), Poker::kept(&hub, "alice"), hub.db.get_meta(&format!("{SHOWS}alice")), Poker::jackpot(&hub), hub.db.get_meta(POTS), Poker::big_wins(&hub));
        // One that's bought, to its end, with the first way there is to say all the way, or with the last: after how many words.
        let goes = |m: u8, play: u8, last: bool| -> u32 {
            let req = begins(&hub, "alice", m, play);
            let CasinoReq::Play { bet, .. } = &req else { panic!("a round's begun") };
            let bought = hub.db.poker_record("alice").0.chips - bet.total();
            let mut res = ask(req.clone()).unwrap();
            let was = books();
            assert!(ask(req).is_err(), "it's been played");
            assert_eq!(books(), was);
            let mut words = 0;
            while let CasinoRes::Show { open: told, .. } = &res {
                let now = books();
                let CasinoRes::Show { open: same, chips, .. } = ask(CasinoReq::Stands { machine: m, round: told.commit }).unwrap() else { panic!("{m} {play}: it waits") };
                assert_eq!((&same, chips), (told, was.0.0.chips));
                // For another round, or after more than what's been said: it isn't heard.
                for (round, after) in [([9; 32], words), (told.commit, words + 1)] {
                    let other = ask(CasinoReq::Say { machine: m, round, after, way: 0 }).unwrap();
                    assert!(if round == told.commit { matches!(&other, CasinoRes::Show { open, .. } if open == told) } else { matches!(other, CasinoRes::State { .. }) });
                    assert_eq!(books(), now, "{m} {play}: it isn't heard");
                }
                let word = CasinoReq::Say { machine: m, round: told.commit, after: words, way: if last { told.told().unwrap().1.asks - 1 } else { 0 } };
                let next = ask(word.clone()).unwrap();
                let then = books();
                match (&next, ask(word).unwrap()) {
                    (CasinoRes::Show { open: a, .. }, CasinoRes::Show { open: b, .. }) => assert_eq!(*a, b),
                    (CasinoRes::Round { round: a }, CasinoRes::Round { round: b }) => assert_eq!((a.again, b.again, &**a), (false, true, &RoundView { again: false, ..(*b).clone() })),
                    other => panic!("{m} {play}: {other:?}"),
                }
                assert_eq!(books(), then, "{m} {play}: once");
                (res, words) = (next, words + 1);
                if let CasinoRes::Show { chips, .. } = &res {
                    assert_eq!((*chips, then.0.0.chips), (was.0.0.chips, was.0.0.chips), "it's paid when it's over");
                }
            }
            let CasinoRes::Round { round } = res else { panic!("{res:?}") };
            // (Some of what's bought asks for no word at all, and is over at once.)
            assert_eq!(books().0.0.chips, bought + round.outcome.paid(), "{m} {play}");
            let CasinoRes::Round { round: told } = ask(CasinoReq::Stands { machine: m, round: round.commit }).unwrap() else { panic!("{m} {play}: the end of it once more") };
            assert_eq!((told.again, told.outcome), (true, round.outcome));
            // The server's stopped and started again: it knows nothing of it any more, and says how things are.
            hub.poker.state.lock().casino.players.clear();
            assert!(matches!(ask(CasinoReq::Stands { machine: m, round: round.commit }).unwrap(), CasinoRes::State { view } if view.shows.is_empty()));
            words
        };
        for (m, n) in show::MACHINES.iter().zip(show::FIRST..) {
            for (_, play) in m.plays.iter().zip(0u8..).filter(|p| !p.0.spins) {
                goes(n, play, false);
                goes(n, play, true);
            }
        }
        // (On To the Moon's flight the last way is to fly on, and it's asked again at the next stop if it gets there: with the seeds the house picks, one of so many does.)
        assert!((0..100).any(|_| goes(show::FIRST + 9, 2, true) > 1), "one of them's asked more than once");
    }

    /// (Dec 29) The server can't write it down (its disk is full, say): then it hasn't happened. The round waits as it did, and nothing's taken from anybody or put in a jackpot.
    #[test]
    fn a_round_is_written_whole_or_not_at_all() {
        let hub = hub();
        with_chips(&hub, "alice", 1_000_000);
        let ask = |req: CasinoReq| ask_new(&hub, "alice", req);
        let CasinoRes::Show { open: told, .. } = ask(begins(&hub, "alice", show::FIRST, 2)).unwrap() else { panic!("it's bought: it asks") };
        let books = || (hub.db.poker_record("alice"), Poker::kept(&hub, "alice"), hub.db.get_meta(&format!("{SHOWS}alice")), Poker::jackpot(&hub), hub.db.get_meta(POTS));
        let was = books();
        hub.db.run("CREATE TRIGGER full BEFORE UPDATE ON poker_records BEGIN SELECT RAISE(ABORT, 'no room'); END;");
        let word = say(&hub, "alice", show::FIRST, 1);
        assert!(ask(word.clone()).is_err());
        let spins = [show::BLUFF, show::ASGARD].map(|machine| begins(&hub, "alice", machine, 0));
        for spin in spins.iter().chain(&spins) {
            // (And I'm in step with the house as I was: the second time it isn't that that's wrong.)
            assert!(ask(spin.clone()).unwrap_err().contains("no room"));
        }
        assert_eq!(books(), was);
        assert_eq!(open(&hub, "alice").shows, [(*told).clone()], "it waits as it did");
        hub.db.run("DROP TRIGGER full;");
        let CasinoRes::Round { round } = ask(word).unwrap() else { panic!("it's over") };
        assert_eq!((round.commit, round.again, round.chips), (told.commit, false, was.0.0.chips + round.outcome.paid()));
        // And what was asked for then is as good now.
        assert!(ask(spins[0].clone()).is_ok());
    }

    /// (Dec 29) Something's there and can't be read just now: a player's record, their rounds that wait, what a machine keeps for them. It isn't as if it had never been: nothing's written that
    /// follows from that, and it's all there again when it can be read.
    #[test]
    fn what_cant_be_read_is_never_written_over() {
        let hub = hub();
        with_chips(&hub, "alice", 1_000_000);
        let ask = |req: CasinoReq| ask_new(&hub, "alice", req);
        let CasinoRes::Show { open: told, .. } = ask(begins(&hub, "alice", show::FIRST, 2)).unwrap() else { panic!("it's bought: it asks") };
        // (Something's kept, too.)
        Poker::set_meta_json(&hub, &format!("{KEPT}alice"), &vec![(show::FIRST + 1, 100u64, 0u8, 7u64)]);
        let (rec, waits) = (hub.db.poker_record("alice"), hub.db.get_meta(&format!("{SHOWS}alice")));
        let turns = |table: &str, column: &str, key: &str, id: &str, kind: &str| hub.db.run(&format!("UPDATE {table} SET {column} = CAST({column} AS {kind}) WHERE {key} = '{id}'"));
        for lost in [SHOWS, KEPT, POTS] {
            let id = if lost == POTS { POTS.to_string() } else { format!("{lost}alice") };
            if lost == POTS {
                Poker::set_meta_json(&hub, POTS, &vec![(show::ASGARD, 100u64, [5u64, 6, 7])]);
            }
            let (was, v) = (hub.db.get_meta(&id), open(&hub, "alice"));
            assert!(was.is_some());
            // (The server's just been started: it has all of it to look up. My Pyr was in step with it.)
            let seed = hub.poker.state.lock().casino.players["alice"].seed;
            turns("meta", "value", "key", &id, "BLOB");
            {
                let mut st = hub.poker.state.lock();
                st.casino.players.clear();
                player(&hub, &mut st.casino, "alice").seed = seed;
            }
            // On a machine that has nothing of mine: Fortune of Asgard, with a bonus that's bought (which asks) and a spin.
            for play in [0, 3] {
                let e = ask(CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(show::Bet { machine: show::ASGARD, bet: 100, play, kept: 0 }) }).unwrap_err();
                assert!(e.contains("trouble with its books"), "{lost}, {play}: {e}");
            }
            turns("meta", "value", "key", &id, "TEXT");
            assert_eq!(hub.db.get_meta(&id), was, "{lost}");
            assert_eq!((hub.db.poker_record("alice"), hub.db.get_meta(&format!("{SHOWS}alice"))), (rec.clone(), waits.clone()), "{lost}");
            assert_eq!(open(&hub, "alice").shows, [(*told).clone()], "{lost}: it's there again");
        }
        // The record: whoever's looked up as somebody new isn't written down as that.
        turns("poker_records", "record", "uid", "alice", "BLOB");
        let (nobody, held) = hub.db.poker_record("alice");
        assert_ne!(nobody.chips, rec.0.chips);
        turns("poker_records", "record", "uid", "alice", "TEXT");
        assert!(hub.db.set_poker_record("alice", &nobody, held).is_err());
        assert_eq!(hub.db.poker_record("alice"), rec);
        assert!(hub.db.set_poker_record("alice", &rec.0, rec.1).is_ok(), "it's been read since");
    }

    /// (Dec 29) And so it is with what stands beside a round: the jackpots' pools, the week's prize money, the statistics, whose chips were riding when the server stopped. One failed look at them, and
    /// the next spin's share began them again from nothing.
    #[test]
    fn no_pool_begins_again_because_it_couldnt_be_read() {
        let hub = hub();
        with_chips(&hub, "alice", 1_000_000_000);
        let plays = |bet: Bet| ask_new(&hub, "alice", CasinoReq::Play { commit: open(&hub, "alice").commit, seed: [9; 32], bet });
        let turns = |id: &str, kind: &str| hub.db.run(&format!("UPDATE meta SET value = CAST(value AS {kind}) WHERE key = '{id}'"));
        let row = (0..reelrow::TOPS.len() as u8).find(|m| reelrow::progressive(*m)).unwrap();
        // (One of each that feeds them.)
        let slots = Bet::Slots { line_bet: 100 };
        let reel = Bet::Row { machine: row, bet: 100, feature: Default::default() };
        let notes = [(JACKPOT.to_string(), "987654321".to_string(), slots.clone()), ("poker_friday_pool".to_string(), "555555".to_string(), slots.clone()), (format!("row_pool:{row}"), "77777777".to_string(), reel)];
        for (key, was, bet) in notes {
            hub.db.set_meta(&key, &was).unwrap();
            turns(&key, "BLOB");
            _ = plays(bet.clone());
            turns(&key, "TEXT");
            assert_eq!(hub.db.get_meta(&key).as_deref(), Some(was.as_str()), "{key}");
            // And it grows from there again.
            plays(bet).unwrap();
            assert!(hub.db.get_meta(&key).unwrap().parse::<u64>().unwrap() > was.parse().unwrap(), "{key}");
        }
        for key in [HOURS, DAYS, ALL_TIME].map(|k| format!("{k}{}", slots.game().id())) {
            let was = hub.db.get_meta(&key).expect("it's counted");
            turns(&key, "BLOB");
            _ = plays(slots.clone());
            turns(&key, "TEXT");
            assert_eq!(hub.db.get_meta(&key), Some(was), "{key}");
        }
        // The chips that were riding: nobody plays before it's known whose they are; and who can't be paid stays on the list, whatever else they've riding since.
        with_chips(&hub, "bob", 5_000);
        Poker::set_meta_json(&hub, AT_RISK, &BTreeMap::from([("alice".to_string(), 700u64), ("bob".to_string(), 300)]));
        let (alice, bob) = (hub.db.poker_record("alice").0.chips, hub.db.poker_record("bob").0.chips);
        hub.poker.state.lock().casino = CasinoState::default();
        turns(AT_RISK, "BLOB");
        assert!(ask_new(&hub, "alice", CasinoReq::Open).unwrap_err().contains("trouble with its books"));
        turns(AT_RISK, "TEXT");
        hub.db.run("UPDATE poker_records SET record = CAST(record AS BLOB) WHERE uid = 'bob'");
        open(&hub, "alice");
        assert_eq!(hub.db.poker_record("alice").0.chips, alice + 700);
        assert_eq!(Poker::at_risk(&hub), BTreeMap::from([("bob".to_string(), 300)]));
        hub.db.run("UPDATE poker_records SET record = CAST(record AS TEXT) WHERE uid = 'bob'");
        assert_eq!(hub.db.poker_record("bob").0.chips, bob);
        ask_new(&hub, "bob", CasinoReq::CrapsBets { bets: craps::Bets { field: 20, ..Default::default() } }).unwrap();
        assert_eq!(Poker::at_risk(&hub), BTreeMap::from([("bob".to_string(), 320)]));
        ask_new(&hub, "bob", CasinoReq::CrapsBets { bets: craps::Bets::default() }).unwrap();
        assert_eq!(Poker::at_risk(&hub), BTreeMap::from([("bob".to_string(), 300)]));
        Poker::casino_after_restart(&hub, &mut State::default());
        assert_eq!((hub.db.poker_record("bob").0.chips, Poker::at_risk(&hub).len()), (bob + 300, 0));
    }

    /// (Dec 29) The same slot's open on two Pyrs of mine: a bonus that waits on the one is on the other too, as soon as that asks for a spin. (It was told to play that first, each time, and knew of
    /// nothing to play.)
    #[test]
    fn my_other_pyr_catches_up() {
        let hub = hub();
        with_chips(&hub, "alice", 1_000_000);
        // (Both are in step with the house.)
        let other = begins(&hub, "alice", show::FIRST, 0);
        let CasinoRes::Show { open: told, .. } = ask_new(&hub, "alice", begins(&hub, "alice", show::FIRST, 2)).unwrap() else { panic!("it's bought: it asks") };
        let chips = hub.db.poker_record("alice").0.chips;
        let e = ask_new(&hub, "alice", other).unwrap_err();
        assert!(e.contains("out of step with the house"), "that's what a Pyr asks anew on: {e}");
        assert_eq!(open(&hub, "alice").shows, [(*told).clone()]);
        let e = ask_new(&hub, "alice", begins(&hub, "alice", show::FIRST, 0)).unwrap_err();
        assert!(e.contains("waiting on this machine"), "{e}");
        assert_eq!(hub.db.poker_record("alice").0.chips, chips);
    }

    /// (Dec 29) A machine's numbers change with an update while rounds wait: the ones on it can't be gone on with (they'd come out otherwise than what's been seen of them), and what each cost goes back,
    /// once, or what it had won by then, if that's more; the others wait on.
    #[test]
    fn a_round_by_other_numbers_is_paid_back() {
        let hub = hub();
        with_chips(&hub, "alice", 1_000_000);
        let key = format!("{SHOWS}alice");
        for machine in [show::FIRST, show::FIRST + 1] {
            let CasinoRes::Show { .. } = ask_new(&hub, "alice", begins(&hub, "alice", machine, 2)).unwrap() else { panic!("it's bought: it asks") };
        }
        let mut all: Vec<Show> = hub.db.meta_json(&key).unwrap();
        let (chips, cost) = (hub.db.poker_record("alice").0.chips, all[0].cost);
        assert_eq!((all.len(), all[0].bet.machine, cost), (2, show::FIRST, all[0].bet.total()));
        all[0].numbers += 1;
        Poker::set_meta_json(&hub, &key, &all);
        hub.poker.state.lock().casino.players.clear();
        for _ in 0..2 {
            let v = open(&hub, "alice");
            assert_eq!((v.chips, v.shows.iter().map(|o| o.bet.machine).collect::<Vec<_>>()), (chips + cost, vec![show::FIRST + 1]));
            assert_eq!(hub.db.meta_json::<Vec<Show>>(&key).unwrap().len(), 1);
            hub.poker.state.lock().casino.players.clear();
        }
        // And there's room for the next one there.
        assert!(matches!(ask_new(&hub, "alice", begins(&hub, "alice", show::FIRST, 2)), Ok(CasinoRes::Show { .. })));
        // One that has more in hand than it cost, and could still be lost: a flight of To the Moon's that's got somewhere. That's what's theirs. (They had 46,332 in hand on Asgard's bridge, and got the
        // 100 of the spin.)
        let moon = show::FIRST + 9;
        let hand = (0..2_000).find_map(|_| {
            let mut res = ask_new(&hub, "alice", begins(&hub, "alice", moon, 2)).unwrap();
            while let CasinoRes::Show { open, .. } = &res {
                let (stand, cost) = (open.told().unwrap().1, open.bet.total());
                let hand = show::chips(open.bet.bet, stand.paid + stand.aboard);
                if hand > cost {
                    return Some(hand);
                }
                // (The last way there is flies on; the first lands.)
                res = ask_new(&hub, "alice", say(&hub, "alice", moon, stand.asks - 1)).unwrap();
            }
            None
        });
        let hand = hand.expect("one of them gets somewhere");
        let mut all: Vec<Show> = hub.db.meta_json(&key).unwrap();
        let at = all.iter().position(|s| s.bet.machine == moon).unwrap();
        assert_eq!(all[at].won, hand);
        all[at].numbers += 1;
        Poker::set_meta_json(&hub, &key, &all);
        hub.poker.state.lock().casino.players.clear();
        let chips = hub.db.poker_record("alice").0.chips;
        assert_eq!((open(&hub, "alice").chips, open(&hub, "alice").chips), (chips + hand, chips + hand), "all that was in hand, once");
    }

    /// (0.18.1) Whoever hosts a slot is taken out of the cast: it's closed. A bonus of mine that waits there is played to its end for me and paid, once, as soon as I'm back in the casino; what the
    /// machine keeps for me is kept; and all the others are open. Put back before I look in again, it's still mine to play.
    #[test]
    fn a_slot_closes_with_its_host() {
        use pyr_poker::net::CmsReq;
        use pyr_poker::roster::HOSTS;
        let hub = hub();
        let _ = hub.poker.home_for_tests.set(hub.fingerprint);
        hub.db.insert_user("blue", "Olive", pyr_proto::control::Role::Owner).unwrap();
        with_chips(&hub, "alice", 100_000_000);
        // (So far along that nothing of this is a level's worth.)
        let mut rec = hub.db.poker_record("alice").0;
        rec.xp = pyr_poker::levels::xp_for(100) + 10;
        hub.db.set_poker_record("alice", &rec, 0).unwrap();
        let cast = |key: &str, on: bool| hub.poker.handle(&hub, "blue", false, ToServer::Cms { req: CmsReq::Cast { key: key.into(), on } }).unwrap();
        let chips = || hub.db.poker_record("alice").0.chips;
        let waits = || open(&hub, "alice").shows.iter().map(|o| o.bet.machine).collect::<Vec<_>>();
        let of = |id: &str| show::FIRST + show::MACHINES.iter().position(|m| m.id == id).unwrap() as u8;
        let zeus = of("zeus");
        let mut dear = 0;
        for (id, host) in HOSTS {
            let m = of(id);
            // One that's bought and asks for a word, there and on Zeus on Tilt.
            for n in [m, zeus] {
                let play = (0..show::MACHINES[(n - show::FIRST) as usize].plays.len() as u8).filter(|p| !show::MACHINES[(n - show::FIRST) as usize].plays[*p as usize].spins);
                let begun = play.into_iter().any(|p| waits().contains(&n) || matches!(ask_new(&hub, "alice", begins(&hub, "alice", n, p)), Ok(CasinoRes::Show { .. })));
                assert!(begun, "{id}: one of them asks for a word");
            }
            let mut all = waits();
            all.sort();
            let mut both = vec![m, zeus];
            both.sort();
            assert_eq!(all, both, "{id}");
            // Out and in again, before I've looked: it's still there.
            cast(host, false);
            assert!(Poker::slot_closed(&hub, m) && show::MACHINES.iter().zip(show::FIRST..).filter(|(_, n)| Poker::slot_closed(&hub, *n)).count() == 1, "{id} alone");
            cast(host, true);
            assert_eq!((waits(), Poker::slot_closed(&hub, m)), (all, false), "{id}");
            // Out: what it comes to, the first way there is each time.
            let mut round = hub.poker.state.lock().casino.players["alice"].shows[&m].clone();
            let (had, kept) = (chips(), Poker::kept(&hub, "alice").into_iter().filter(|k| k.0 == m).collect::<Vec<_>>());
            let said = begins(&hub, "alice", m, 0);
            let word = say(&hub, "alice", m, 1);
            let o = loop {
                round.said.push(0);
                if let Ok(o) = show::Outcome::of(&round.bet, &round.round_seed(), &round.said).unwrap() {
                    break o;
                }
            };
            cast(host, false);
            assert_eq!((waits(), chips()), (vec![zeus], had + o.paid), "{id}: paid");
            assert_eq!((waits(), chips()), (vec![zeus], had + o.paid), "{id}: once");
            dear += o.paid;
            // (A Pyr of mine that knows nothing of it yet, and says how it goes on: it's told how it ended.)
            assert!(matches!(ask_new(&hub, "alice", word).unwrap(), CasinoRes::Round { round } if round.again && round.outcome.paid() == o.paid), "{id}");
            // Nobody plays there, and nothing's paid for it; elsewhere they do.
            for req in [said, begins(&hub, "alice", m, 0)] {
                assert_eq!(ask_new(&hub, "alice", req).unwrap_err(), "That slot is closed for now: the others are open");
            }
            assert_eq!(chips(), had + o.paid);
            assert!(matches!(ask_new(&hub, "alice", begins(&hub, "alice", of("candy"), 0)), Ok(_)), "{id}");
            // Whatever it had kept is there when it's open again.
            cast(host, true);
            assert!(kept.is_empty() || Poker::kept(&hub, "alice").into_iter().filter(|k| k.0 == m).eq(kept), "{id}");
            assert!(ask_new(&hub, "alice", begins(&hub, "alice", m, 0)).is_ok(), "{id}");
            hub.poker.state.lock().casino.players.clear();
            hub.db.set_meta(&format!("{SHOWS}alice"), "[]").unwrap();
        }
        assert!(dear > 0, "one of thirteen's worth something");
    }

    /// A round on Zeus on Tilt from the bet to its end: the bonus waits for a word whatever happens meanwhile, the server stopping too; nothing of what's to come is told; it's
    /// paid once; and what he remembers is kept by bet, and by how it's spun.
    #[test]
    fn a_round_that_waits_for_a_word() {
        use pyr_poker::casino::show;
        let hub = hub();
        let ask = |hub: &Hub, uid: &str, req: CasinoReq| match hub.poker.handle_from(hub, uid, false, pyr_poker::net::CASINO_SHOW, ToServer::Casino { req })? {
            Some(ToApp::Casino { res }) => Ok(res),
            other => Err(format!("unexpected {other:?}")),
        };
        seasoned(&hub, "alice");
        let v = open(&hub, "alice");
        let mut rec = hub.db.poker_record("alice").0;
        rec.chips = 1_000_000;
        hub.db.set_poker_record("alice", &rec, 0).unwrap();
        let bet = show::Bet { machine: show::FIRST, bet: 100, play: 2, kept: 0 };
        let play = |v: &CasinoView, bet| CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(bet) };
        // (An app that doesn't know them is turned away: it's asked as an older one here.)
        let old = hub.poker.casino(&hub, &mut hub.poker.state.lock(), "alice", play(&v, bet), pyr_poker::net::CASINO_STORE);
        assert!(old.unwrap_err().contains("newer Pyr"));
        let CasinoRes::Show { open: told, chips, .. } = ask(&hub, "alice", play(&v, bet)).unwrap() else { panic!("it's bought: it asks") };
        assert_eq!((chips, told.seeds.len(), told.said.len()), (1_000_000 - bet.total(), 1, 0));
        assert_eq!(told.told().unwrap().1.asks, 3);
        // Nothing else on that machine till it's said; anything else as ever; and no way that isn't one.
        let v = open(&hub, "alice");
        assert_eq!(v.shows, [(*told).clone()]);
        assert!(ask(&hub, "alice", play(&v, show::Bet { play: 0, ..bet })).unwrap_err().contains("waiting"));
        assert!(ask(&hub, "alice", say(&hub, "alice", show::FIRST, 3)).is_err());
        assert!(matches!(ask(&hub, "alice", say(&hub, "alice", show::FIRST + 1, 0)).unwrap(), CasinoRes::State { .. }), "there's nothing waiting there");
        // The server stops, and starts again.
        hub.poker.state.lock().casino.players.clear();
        assert_eq!(open(&hub, "alice").shows, [(*told).clone()], "it's still there, the same");
        let word = say(&hub, "alice", show::FIRST, 1);
        let CasinoRes::Round { round } = ask(&hub, "alice", word.clone()).unwrap() else { panic!("it's over") };
        casino::verify(&told.commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
        assert_eq!(told.seeds[0], show::to_hex(&show::part_seed(&casino::round_seed(&round.server_seed, &round.client_seed, Game::Reels, round.nonce), 0)));
        assert_eq!((round.nonce, round.chips), (told.nonce, chips + round.outcome.paid()));
        assert!(round.outcome.paid() > 0, "the last spin always wins");
        assert!(matches!(ask(&hub, "alice", word).unwrap(), CasinoRes::Round { round: r } if r.again && r.outcome == round.outcome), "it's over");
        assert!(open(&hub, "alice").shows.is_empty());
        // Spins till he remembers something, one way and the other in turn: at this bet and no other, and each way for itself.
        let mut bet = show::Bet { play: 0, ..bet };
        let kept_at = |v: &CasinoView, at: show::KeptAt| v.kept.iter().find(|k| (k.0, k.1, k.2) == at).map_or(0, |k| k.3);
        for n in 0..200 {
            bet.play = n % 2;
            let v = open(&hub, "alice");
            let kept = kept_at(&v, bet.keeps_at());
            assert!(ask(&hub, "alice", play(&v, show::Bet { kept: kept + 1, ..bet })).unwrap_err().contains("out of step"));
            bet.kept = kept;
            match ask(&hub, "alice", play(&v, bet)).unwrap() {
                CasinoRes::Round { round } => {
                    let Outcome::Show(o) = &round.outcome else { panic!() };
                    let (now, other) = (open(&hub, "alice"), show::Bet { play: 1 - bet.play, ..bet });
                    assert_eq!(kept_at(&now, bet.keeps_at()), o.keeps, "{n}");
                    assert_eq!(kept_at(&now, other.keeps_at()), kept_at(&v, other.keeps_at()), "{n}: the other way's is as it was");
                }
                CasinoRes::Show { .. } => {
                    ask(&hub, "alice", say(&hub, "alice", show::FIRST, 0)).unwrap();
                }
                other => panic!("{other:?}"),
            }
        }
        let v = open(&hub, "alice");
        assert!([0, 1].iter().all(|w| v.kept.iter().any(|k| k.2 == *w && k.3 > 0)) && v.kept.iter().all(|k| k.1 == 100), "{:?}", v.kept);
        // What's bought goes by the plain way's, and leaves it alone.
        let seat = show::Bet { play: 2, ..bet };
        assert_eq!(seat.keeps_at(), show::Bet { play: 0, ..bet }.keeps_at());
        ask(&hub, "alice", play(&v, show::Bet { kept: kept_at(&v, seat.keeps_at()), ..seat })).unwrap();
        ask(&hub, "alice", say(&hub, "alice", show::FIRST, 0)).unwrap();
        assert_eq!(open(&hub, "alice").kept, v.kept);
        assert!(v.stats.get("reel_row:12").is_some_and(|s| s.rounds >= 200), "{:?}", v.stats);
    }

    /// The Phoenix Jackpot on Pyr Sevens: every spin's in it, whoever makes it, and nothing that's bought; three phoenixes win what it's worth at that bet, and the house puts its seed back in.
    #[test]
    fn the_phoenix_is_taken() {
        use pyr_poker::casino::show::{self, bluff};
        let hub = hub();
        let ask = |uid: &str, req: CasinoReq| match hub.poker.handle_from(&hub, uid, false, pyr_poker::net::CASINO_SHOW, ToServer::Casino { req })? {
            Some(ToApp::Casino { res }) => Ok(res),
            other => Err(format!("unexpected {other:?}")),
        };
        for uid in ["alice", "bob"] {
            seasoned(&hub, uid);
            let mut rec = hub.db.poker_record(uid).0;
            rec.chips = 100_000_000;
            hub.db.set_poker_record(uid, &rec, 0).unwrap();
        }
        // A round of somebody's, with that seed of theirs, to its end.
        let plays = |uid: &str, bet: u64, play: u8, seed: [u8; 32]| {
            let v = open(&hub, uid);
            let at = show::Bet { machine: show::BLUFF, bet, play, kept: 0 };
            let kept = v.kept.iter().find(|k| (k.0, k.1, k.2) == at.keeps_at()).map_or(0, |k| k.3);
            let mut res = ask(uid, CasinoReq::Play { commit: v.commit, seed, bet: Bet::Show(show::Bet { kept, ..at }) }).unwrap();
            while let CasinoRes::Show { .. } = res {
                res = ask(uid, say(&hub, uid, show::BLUFF, 0)).unwrap();
            }
            let CasinoRes::Round { round } = res else { panic!("{res:?}") };
            casino::verify(&v.commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
            round
        };
        // The seed of theirs with which the phoenixes come, or don't (the test sees the house's).
        let finds = |uid: &str, bet: u64, comes: bool| {
            open(&hub, uid);
            let (house, nonce) = { let st = hub.poker.state.lock(); let p = &st.casino.players[uid]; (p.seed, p.nonce) };
            let kept = open(&hub, uid).kept.iter().find(|k| (k.0, k.1, k.2) == (show::BLUFF, bet, 0)).map_or(0, |k| k.3);
            let b = show::Bet { machine: show::BLUFF, bet, play: 0, kept };
            (0u64..1_000_000)
                .map(|n| { let mut s = [0; 32]; s[..8].copy_from_slice(&n.to_le_bytes()); s })
                .find(|s| show::round(&b, &casino::round_seed(&house, s, Game::Reels, nonce), &[]).is_ok_and(|r| (r.asks == 0 && r.tale == 1) == comes))
                .expect("three phoenixes, sooner or later")
        };
        let seed = slots::JACKPOT_SEED;
        assert_eq!(Poker::jackpot(&hub), seed);
        for (uid, bet, play, fed) in [("alice", 100, 0, 1), ("bob", 5_000, 0, 51), ("alice", 100, 1, 52), ("bob", 100, 2, 52), ("bob", 100, 3, 52)] {
            let s = finds(uid, bet, false);
            // (What's kept goes by the bet and the way; with that seed there's no phoenix either way.)
            let r = plays(uid, bet, play, s);
            let Outcome::Show(o) = &r.outcome else { panic!() };
            assert!(!o.phoenix() && o.pot == 0);
            assert_eq!((Poker::jackpot(&hub), r.jackpot), (seed + fed, seed + fed), "{uid} {bet} {play}");
        }
        // It's won at a thousandth of the top bet: a thousandth of what there is, with the spin's own chip in it.
        Poker::set_jackpot(&hub, 34_567_890);
        let s = finds("alice", 100, true);
        let r = plays("alice", 100, 0, s);
        let Outcome::Show(o) = &r.outcome else { panic!() };
        assert_eq!((o.phoenix(), o.pot, o.paid), (true, 34_567, 34_567 + show::chips(100, bluff::RULES.phoenix.into())));
        assert_eq!((Poker::jackpot(&hub), r.jackpot), (34_567_891 - 34_567, 34_567_891 - 34_567));
        let win = Poker::big_wins(&hub).into_iter().find(|w| w.what == "the Phoenix Jackpot on Pyr Sevens").expect("everybody hears of it");
        assert!(win.paid == o.paid && win.cheer > 0);
        // At a hundred thousand it's all of it (but for the odd chips under a thousand), and the seed's put back in.
        let s = finds("bob", 100_000, true);
        let r = plays("bob", 100_000, 0, s);
        let Outcome::Show(top) = &r.outcome else { panic!() };
        assert_eq!((top.pot, Poker::jackpot(&hub)), (34_534_000, seed));
        // (Dec 30) At ten million a spin it's a hundred times that, out of the house's own; a spin puts in what one for a hundred thousand does, and there's as much for the next one as ever.
        Poker::set_jackpot(&hub, 34_567_890);
        let s = finds("bob", 10_000_000, true);
        let r = plays("bob", 10_000_000, 0, s);
        let Outcome::Show(ten) = &r.outcome else { panic!() };
        assert_eq!((ten.pot, Poker::jackpot(&hub)), (3_456_800_000, seed));
        assert_eq!(Poker::meta_json::<BTreeMap<u64, u32>>(&hub, JACKPOT_DAYS).values().sum::<u32>(), 3, "each is counted for its day, once");
        // Nobody can say it came when it didn't, nor that there was something in it on another machine.
        let no = Outcome::Show(show::Outcome { pot: 5, paid: o.paid + 5, tale: 0, ..o.clone() });
        assert!(casino::verify(&r.commit, &r.server_seed, &r.client_seed, r.nonce, &no).is_err());
    }

    /// Fortune of Asgard's jackpots: everybody's spins at a bet are in them, and nobody's at another; what's mine is what there was as I set out over the bridge, however long I stand there;
    /// whoever takes one takes the smaller ones with it and leaves what's come since; it's paid once, checks out as every round does, and an older Pyr is told what it knows.
    #[test]
    fn asgards_jackpots() {
        use pyr_poker::casino::show::{self, asgard};
        let hub = hub();
        let ask = |uid: &str, req: CasinoReq| match hub.poker.handle_from(&hub, uid, false, pyr_poker::net::CASINO_SHOW, ToServer::Casino { req })? {
            Some(ToApp::Casino { res }) => Ok(res),
            other => Err(format!("unexpected {other:?}")),
        };
        for uid in ["alice", "bob"] {
            seasoned(&hub, uid);
            let mut rec = hub.db.poker_record(uid).0;
            rec.chips = 10_000_000;
            hub.db.set_poker_record(uid, &rec, 0).unwrap();
        }
        // The first way, whenever something's asked: at the feast it's Thor's, and on the bridge the Mini's taken.
        let spin = |uid: &str, bet: u64, play: u8| {
            let v = open(&hub, uid);
            let at = show::Bet { machine: show::ASGARD, bet, play, kept: 0 };
            let kept = v.kept.iter().find(|k| (k.0, k.1, k.2) == at.keeps_at()).map_or(0, |k| k.3);
            let mut res = ask(uid, CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(show::Bet { kept, ..at }) }).unwrap();
            while let CasinoRes::Show { .. } = res {
                res = ask(uid, say(&hub, uid, show::ASGARD, 0)).unwrap();
            }
            res
        };
        let pots = |bet: u64| open(&hub, "alice").pots.iter().find(|p| (p.0, p.1) == (show::ASGARD, bet)).map(|p| p.2);
        assert_eq!(pots(100), None);
        // (So few spins that no bridge is anywhere near.)
        for n in 1..=9u64 {
            let CasinoRes::Round { round } = spin(if n % 2 == 0 { "alice" } else { "bob" }, 100, (n % 3) as u8) else { panic!() };
            assert_eq!(round.pots, Some((show::ASGARD, 100, [n; 3])), "whichever god it is, and whoever plays");
        }
        spin("bob", 500, 0);
        assert_eq!((pots(100), pots(500), pots(1_000)), (Some([9; 3]), Some([1; 3]), None));
        // Fourteen stones, and spins till the last one's found.
        let stones = |uid: &str, bet: u64| Poker::set_meta_json(&hub, &format!("{KEPT}{uid}"), &vec![(show::ASGARD, bet, 0u8, asgard::pack([4, 5, 5]))]);
        let bridge = |uid: &str| {
            for _ in 0..2_000 {
                stones(uid, 100);
                let v = open(&hub, uid);
                let bet = show::Bet { machine: show::ASGARD, bet: 100, play: 0, kept: asgard::pack([4, 5, 5]) };
                let CasinoRes::Show { open, pots, .. } = ask(uid, CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(bet) }).unwrap() else { continue };
                if asgard::on_the_bridge(&open.told().unwrap().1).is_some() {
                    assert_eq!(open.since, pots.map(|p| p.2), "what there is as they set out");
                    return open;
                }
                assert!(open.since.is_none());
                ask(uid, say(&hub, uid, show::ASGARD, 0)).unwrap();
            }
            panic!("no bridge")
        };
        let told = bridge("alice");
        let there = told.since.unwrap();
        // Bob spins on meanwhile, and the server stops and starts again: hers is as it was.
        for _ in 0..5 {
            spin("bob", 100, 0);
        }
        hub.poker.state.lock().casino.players.clear();
        assert_eq!(open(&hub, "alice").shows, [(*told).clone()]);
        assert_eq!(pots(100), Some(there.map(|n| n + 5)));
        let chips = hub.db.poker_record("alice").0.chips;
        let CasinoRes::Round { round } = ask("alice", say(&hub, "alice", show::ASGARD, 0)).unwrap() else { panic!() };
        let Outcome::Show(o) = &round.outcome else { panic!() };
        casino::verify(&told.commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
        assert_eq!((o.jackpot(), o.pot, o.keeps), (Some(0), show::chips(100, asgard::grown(there)[0]), 0));
        let plain = show::Outcome::of(&o.bet, &casino::round_seed(&round.server_seed, &round.client_seed, Game::Reels, round.nonce), &o.said).unwrap().unwrap();
        assert!(o.pot > 0 && o.paid == plain.paid + o.pot && round.chips == chips + o.paid);
        assert_eq!(round.pots, Some((show::ASGARD, 100, [5, there[1] + 5, there[2] + 5])), "the Mini's gone, but for Bob's five");
        // To the far end, by the shields that hold (the test sees the house's seed): the Grand, with what all three have grown by.
        let told = bridge("bob");
        let there = told.since.unwrap();
        let seed = hub.poker.state.lock().casino.players["bob"].shows[&show::ASGARD].round_seed();
        let mut said = Vec::new();
        let grand = loop {
            let stand = show::round(&told.bet, &seed, &said).unwrap();
            let step = asgard::on_the_bridge(&stand).unwrap();
            let way = (1..=asgard::SHIELDS).find(|w| show::round(&told.bet, &seed, &[&said[..], &[*w]].concat()).unwrap().tale != 4).unwrap();
            said.push(way);
            match ask("bob", say(&hub, "bob", show::ASGARD, way)).unwrap() {
                CasinoRes::Show { open, .. } => assert_eq!((open.since, asgard::on_the_bridge(&open.told().unwrap().1)), (Some(there), Some(step + 1))),
                CasinoRes::Round { round } => break round,
                other => panic!("{other:?}"),
            }
        };
        let Outcome::Show(o) = &grand.outcome else { panic!() };
        casino::verify(&told.commit, &grand.server_seed, &grand.client_seed, grand.nonce, &grand.outcome).unwrap();
        assert_eq!((o.said.len(), o.jackpot(), o.pot), (asgard::STEPS, Some(2), show::chips(100, asgard::grown(there)[2])));
        assert_eq!(grand.pots, Some((show::ASGARD, 100, [0; 3])));
        let win = Poker::big_wins(&hub).into_iter().find(|w| w.what == "the Grand on Fortune of Asgard").expect("everybody hears of it");
        assert!(win.paid == o.paid && win.cheer > 0);
        // (The casino's own prop asks about the jackpots that were there before these, and its rules say which.)
        assert_eq!(hub.db.get_meta(JACKPOT_DAYS), None);
        // A round that won none can't say it did; one that did has what the house says it had grown by.
        let more = Outcome::Show(show::Outcome { pot: 5, paid: plain.paid + 5, tale: 0, ..plain.clone() });
        assert!(casino::verify(&round.commit, &round.server_seed, &round.client_seed, round.nonce, &more).is_err());
        // An older Pyr reads what it's told of the jackpots as it always has.
        let j = serde_json::to_value(CasinoRes::Jackpot { pool: 7, pots: Poker::pots(&hub, &Books::default()) }).unwrap();
        assert_eq!((j["is"].as_str(), j["pool"].as_u64(), j["pots"][0][1].as_u64()), (Some("jackpot"), Some(7), Some(100)));
        assert_eq!(serde_json::from_str::<CasinoRes>(r#"{"is":"jackpot","pool":7}"#).unwrap(), CasinoRes::Jackpot { pool: 7, pots: vec![] });
    }

    /// Which big wins have a moment, as 0.13.28's had them (and a million up, and jackpots).
    #[test]
    fn which_big_wins_have_a_moment() {
        let has_moment = |jackpot, wagered, paid| has_moment(jackpot, wagered, paid, 100_000);
        assert!(!has_moment(false, 87, 9_918));
        assert!(has_moment(false, 47, 10_152));
        assert!(!has_moment(false, 46, 9_936));
        assert!(has_moment(false, 100, 10_000));
        assert!(has_moment(false, 91, 10_010));
        assert!(has_moment(false, 100, 11_400));
        assert!(!has_moment(false, 10, 1_100));
        assert!(!has_moment(false, 50, 5_500));
        assert!(!has_moment(false, 200, 18_000));
        assert!(has_moment(false, 500_000, 1_500_000));
        assert!(!has_moment(false, 500_000, 1_499_999));
        assert!(has_moment(true, 100, 3_000));
    }

    /// (Dec 30) On a slot that takes ten million a spin, a lot goes with what's bet: at a hundred thousand and below it's as it always was, and above that it's never more news than there.
    #[test]
    fn a_lot_goes_with_the_stake() {
        use pyr_poker::casino::show;
        let hub = hub();
        for u in ["alice", "bob"] {
            seasoned(&hub, u);
            open(&hub, u);
        }
        let told = |bet: u64, paid: u64| {
            let o = Outcome::Show(show::Outcome { bet: show::Bet { machine: show::FIRST, bet, play: 0, kept: 0 }, said: vec![], paid, keeps: 0, tale: 0, pot: 0, feat: false });
            hub.db.set_meta(WINS, "[]").unwrap();
            Poker::round_counted(&hub, &mut hub.poker.state.lock(), "alice", &o);
            Poker::big_wins(&hub).first().map(|w| w.cheer > 0)
        };
        const M: u64 = 1_000_000;
        for (bet, paid, is) in [
            // (As before: a hundred thousand more than was bet, or twenty times it; and a million more for the moment.)
            (100_000, 199_999, None),
            (100_000, 200_000, Some(false)),
            (100_000, 1_100_000, Some(true)),
            (100, 2_000, Some(false)),
            (100, 10_000, Some(true)),
            // (At ten million a spin, one that brings back a little more than it cost is nobody's news.)
            (10 * M, 10 * M + 100_000, None),
            (10 * M, 20 * M - 1, None),
            (10 * M, 20 * M, Some(false)),
            (10 * M, 110 * M, Some(true)),
            (100 * M, 1_100 * M, Some(true)),
        ] {
            assert_eq!(told(bet, paid), is, "{bet} -> {paid}");
        }
    }

    /// (Dec 30; Blue: "make the stakes go higher in Pyr Casino slots all the way up to 10 million spins", and his "A": 10 million for everybody, and 20, 50 and 100 million for whoever has ten spins' worth.)
    /// Every machine takes ten million a spin, and what's bought at that; the bigger ones open to a stack, are told of, and stay till there are fewer than five spins' worth left.
    #[test]
    fn they_take_ten_million_a_spin() {
        use pyr_poker::casino::show;
        const M: u64 = 1_000_000;
        let hub = hub();
        // (So far along that nothing they do in all of it is a level's worth: those pay chips too.)
        seasoned(&hub, "alice");
        let mut far = hub.db.poker_record("alice").0;
        far.xp = pyr_poker::levels::xp_for(100) + 10;
        hub.db.set_poker_record("alice", &far, 0).unwrap();
        let has = |n: u64| {
            let (mut rec, held) = hub.db.poker_record("alice");
            rec.chips = n;
            hub.db.set_poker_record("alice", &rec, held).unwrap();
        };
        let rec = || hub.db.poker_record("alice").0;
        let spins = |machine: u8, bet: u64, play: u8| {
            let v = open(&hub, "alice");
            let at = show::Bet { machine, bet, play, kept: 0 };
            let kept = v.kept.iter().find(|k| (k.0, k.1, k.2) == at.keeps_at()).map_or(0, |k| k.3);
            let mut res = ask_new(&hub, "alice", CasinoReq::Play { commit: v.commit, seed: [7; 32], bet: Bet::Show(show::Bet { kept, ..at }) })?;
            while let CasinoRes::Show { .. } = res {
                res = ask_new(&hub, "alice", say(&hub, "alice", machine, 0)).unwrap();
            }
            let CasinoRes::Round { round } = res else { panic!("{res:?}") };
            casino::verify(&v.commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
            Ok::<_, String>(round)
        };
        for (i, m) in show::MACHINES.iter().enumerate() {
            for play in 0..m.plays.len() as u8 {
                has(10_000_000 * M);
                let cost = show::Bet { machine: show::FIRST + i as u8, bet: 10 * M, play, kept: 0 }.total();
                let r = spins(show::FIRST + i as u8, 10 * M, play).unwrap_or_else(|e| panic!("{} ({play}): {e}", m.name));
                assert!(cost >= 10 * M && r.chips == 10_000_000 * M - cost + r.outcome.paid(), "{} ({play}): {} {}", m.name, r.chips, r.outcome.paid());
            }
        }
        // What isn't one of its bets isn't taken, nor what there aren't the chips for.
        assert_eq!(spins(show::FIRST, 15 * M, 0).unwrap_err(), "a spin is 20 to 100,000,000 chips");
        has(9 * M);
        assert_eq!(spins(show::FIRST, 10 * M, 0).unwrap_err(), "that's 10,000,000 chips, and you have 9,000,000");
        // Twenty million a spin: not with 199 of them, and with 200.
        hub.db.set_poker_record("alice", &Record { top_bet: 0, ..rec() }, 0).unwrap();
        has(199 * M);
        assert_eq!(spins(show::FIRST, 20 * M, 0).unwrap_err(), "20,000,000 a spin opens at 200,000,000 chips");
        assert_eq!((rec().chips, rec().top_bet), (199 * M, 0), "it hasn't happened");
        has(200 * M);
        spins(show::FIRST, 20 * M, 0).unwrap();
        assert!(rec().top_bet >= 20 * M, "it's theirs, whatever that spin came to");
        // Down to a hundred it's still there. Under that it isn't, and it takes two hundred again.
        has(100 * M);
        spins(show::FIRST, 20 * M, 0).unwrap();
        has(100 * M - 1);
        assert_eq!(spins(show::FIRST, 20 * M, 0).unwrap_err(), "20,000,000 a spin opens at 200,000,000 chips");
        spins(show::FIRST, 100, 0).unwrap();
        assert_eq!(rec().top_bet, 0);
        has(199 * M);
        assert!(spins(show::FIRST, 20 * M, 0).is_err());
        // A hundred million a spin at a billion.
        has(1_000 * M - 1);
        assert_eq!(spins(show::FIRST, 100 * M, 0).unwrap_err(), "100,000,000 a spin opens at 1,000,000,000 chips");
        has(1_000 * M);
        spins(show::FIRST, 100 * M, 0).unwrap();
        assert_eq!(rec().top_bet, 100 * M);
        // And what everybody shares grows as it always did: a spin for more puts into the Bonfire (and throws on it), and into Friday Night's pool, what one for 100,000 does; and so does what's bought.
        let shared = || {
            let Some(ToApp::Bonfire { view }) = hub.poker.handle(&hub, "alice", false, ToServer::Bonfire).unwrap() else { panic!("no fire") };
            [view.pool, view.my_embers, Poker::friday_pool(&hub)]
        };
        let puts = |bet: u64, play: u8| -> [u64; 3] {
            has(10_000_000 * M);
            let was = shared();
            spins(show::FIRST, bet, play).unwrap();
            let is = shared();
            std::array::from_fn(|i| is[i] - was[i])
        };
        assert_eq!(puts(20_000, 0), [200, 201, friday_share(Game::Reels, 20_000)]);
        for bet in [100_000, 200_000, 10 * M, 100 * M] {
            assert_eq!(puts(bet, 0), [1_000, 1_001, friday_share(Game::Reels, 100_000)], "{bet} a spin");
        }
        let bought = show::MACHINES[0].plays.iter().position(|p| !p.spins).unwrap() as u8;
        let usual = puts(100_000, bought);
        assert!(usual[0] > 10_000 && puts(10 * M, bought) == usual, "{usual:?}");
        has(1_000 * M);
        spins(show::FIRST, 100 * M, 0).unwrap();
        // It's told: the app has it with the rest of the record, and an older one's record is as it was.
        assert_eq!(Poker::view(&hub, "alice", &rec(), 0).top_bet, 100 * M);
        assert!(!serde_json::to_string(&Record { top_bet: 0, ..rec() }).unwrap().contains("top_bet"));
    }

    /// A big big win's moment: its cheer on the floor's big win; Congrats! and a drink once each
    /// from everyone else (the drink's chips go from one to the other), never for my own win,
    /// and nothing once three minutes have passed; as 0.13.28 answers.
    #[test]
    fn a_big_wins_moment_takes_congrats_and_a_drink_once_each() {
        use pyr_poker::casino::keno;
        let hub = hub();
        for u in ["alice", "bob", "carol"] {
            open(&hub, u);
        }
        let caught = Outcome::Keno(keno::Outcome { chips: 100, picks: vec![1, 2, 3, 4], drawn: (1..=20).collect(), hits: vec![1, 2, 3, 4], paid: 11_000 });
        Poker::round_counted(&hub, &mut hub.poker.state.lock(), "alice", &caught);
        let win = Poker::big_wins(&hub).remove(0);
        assert_eq!((win.paid, win.wagered), (11_000, 100));
        let cheer = win.cheer;
        assert!(cheer > 0, "a moment: {win:?}");
        // (Not every big win has one: 90 times for 18,000.)
        let ninety = Outcome::Keno(keno::Outcome { chips: 200, picks: vec![1, 2, 3, 4, 5, 6], drawn: (1..=20).collect(), hits: vec![1, 2, 3, 4, 5], paid: 18_000 });
        Poker::round_counted(&hub, &mut hub.poker.state.lock(), "alice", &ninety);
        assert_eq!(Poker::big_wins(&hub)[0].cheer, 0);
        let chips = |u: &str| hub.db.poker_record(u).0.chips;
        let cheer_req = |drink| CasinoReq::Cheer { cheer, drink };
        assert_eq!(ask(&hub, "bob", cheer_req(false)), Ok(CasinoRes::CheerSent { cheer, drink: false }));
        assert_eq!(ask(&hub, "bob", cheer_req(false)), Err("You congratulated them already.".into()));
        let (a, b) = (chips("alice"), chips("bob"));
        assert_eq!(ask(&hub, "bob", cheer_req(true)), Ok(CasinoRes::CheerSent { cheer, drink: true }));
        assert_eq!((chips("alice"), chips("bob")), (a + CHEER_DRINK_CHIPS, b - CHEER_DRINK_CHIPS));
        assert_eq!(ask(&hub, "bob", cheer_req(true)), Err("You bought them a drink already.".into()));
        assert_eq!(ask(&hub, "alice", cheer_req(false)), Err("That's your own win.".into()));
        assert_eq!(ask(&hub, "carol", CasinoReq::Cheer { cheer: cheer + 7, drink: false }), Err("That win's moment has passed.".into()));
        let mut poor = hub.db.poker_record("carol").0;
        poor.chips = CHEER_DRINK_CHIPS - 1;
        hub.db.set_poker_record("carol", &poor, 0).unwrap();
        assert_eq!(ask(&hub, "carol", cheer_req(true)), Err("You don't have the chips for a drink.".into()));
        assert_eq!(chips("carol"), CHEER_DRINK_CHIPS - 1);
        // (Three minutes on, it's passed.)
        hub.poker.state.lock().casino.moments.get_mut(&cheer).unwrap().at_ms -= MOMENT_MS;
        assert_eq!(ask(&hub, "carol", cheer_req(false)), Err("That win's moment has passed.".into()));
    }

    #[test]
    fn rounds_take_and_pay_chips_and_check_out() {
        let hub = hub();
        seasoned(&hub, "alice");
        let v = open(&hub, "alice");
        assert_eq!(v.chips, STARTING_CHIPS);
        assert_eq!(v.jackpot, slots::JACKPOT_SEED);
        // A fingerprint that isn't the one shown is refused (and nothing is taken).
        assert!(ask(&hub, "alice", CasinoReq::Play { commit: [0; 32], seed: [1; 32], bet: Bet::Slots { line_bet: 1 } }).is_err());
        // More than I have, or outside the limits: refused.
        assert!(ask(&hub, "alice", CasinoReq::Play { commit: v.commit, seed: [1; 32], bet: Bet::Dice { chips: STARTING_CHIPS + 1, chance: 5_000, over: false } }).is_err());
        assert!(ask(&hub, "alice", CasinoReq::Play { commit: v.commit, seed: [1; 32], bet: Bet::Slots { line_bet: slots::MAX_LINE_BET + 1 } }).is_err());
        let (mut chips, mut commit, mut nonce) = (v.chips, v.commit, v.nonce);
        let bets = [
            Bet::Slots { line_bet: 5 },
            Bet::Roulette { chips: vec![roulette::Chip { spot: roulette::Spot::Red, chips: 100 }, roulette::Chip { spot: roulette::Spot::Straight { n: 17 }, chips: 10 }] },
            Bet::Baccarat(baccarat::Bets { banker: 200, tie: 20, ..Default::default() }),
            Bet::Dice { chips: 50, chance: 2_500, over: true },
            Bet::Keno { chips: 10, picks: vec![4, 8, 15, 16, 23, 42] },
        ];
        for round_no in 0..3u8 {
            for (i, bet) in bets.iter().enumerate() {
                let CasinoRes::Round { round } = ask(&hub, "alice", CasinoReq::Play { commit, seed: [round_no * 10 + i as u8; 32], bet: bet.clone() }).unwrap() else { panic!() };
                assert_eq!(round.nonce, nonce);
                casino::verify(&commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
                assert_eq!(round.chips, chips - bet.total() + round.outcome.paid(), "{bet:?}");
                assert_ne!(round.next_commit, commit, "a new seed every round");
                chips = round.chips;
                commit = round.next_commit;
                nonce = round.next_nonce;
            }
        }
        assert_eq!(hub.db.poker_record("alice").0.chips, chips);
        // The jackpot grew by its share of each spin (unless it was won).
        assert!(Poker::jackpot(&hub) >= slots::JACKPOT_SEED);
        // The casino's share went to the Friday Night pool.
        assert!(Poker::friday_pool(&hub) > 0);
        // Someone else's rounds come from their own seeds.
        let b = open(&hub, "bob");
        assert_ne!(b.commit, commit);
    }

    #[test]
    fn blackjack_and_craps_go_a_step_at_a_time() {
        let hub = hub();
        seasoned(&hub, "carol");
        let v = open(&hub, "carol");
        let (mut chips, mut commit) = (v.chips, v.commit);
        // Blackjack: dealt (unless it's over at once), then stood on until it's over.
        let mut hands = 0;
        while hands < 6 {
            let start = chips;
            match ask(&hub, "carol", CasinoReq::Play { commit, seed: [hands as u8; 32], bet: Bet::Blackjack { chips: 100 } }).unwrap() {
                CasinoRes::Round { round } => {
                    chips = round.chips;
                    commit = round.next_commit;
                }
                CasinoRes::Blackjack { view, chips: c, next_commit, .. } => {
                    assert_eq!(c, start - 100);
                    assert!(view.hole_hidden, "the hole card stays hidden");
                    // Another hand can't start meanwhile; other games can.
                    assert!(ask(&hub, "carol", CasinoReq::Play { commit: next_commit, seed: [9; 32], bet: Bet::Blackjack { chips: 100 } }).is_err());
                    let deal_commit = commit;
                    let mut view = view;
                    loop {
                        let a = if view.phase == blackjack::Phase::Insurance { blackjack::Action::NoInsurance } else { blackjack::Action::Stand };
                        match ask(&hub, "carol", CasinoReq::Blackjack { action: a }).unwrap() {
                            CasinoRes::Blackjack { view: v2, .. } => view = v2,
                            CasinoRes::Round { round } => {
                                casino::verify(&deal_commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
                                assert_eq!(round.chips, start - 100 + round.outcome.paid());
                                chips = round.chips;
                                commit = round.next_commit;
                                break;
                            }
                            other => panic!("{other:?}"),
                        }
                    }
                }
                other => panic!("{other:?}"),
            }
            hands += 1;
        }
        assert_eq!(hub.db.poker_record("carol").0.chips, chips);
        // Craps: bets onto the table, then rolls.
        let bets = craps::Bets { pass: 100, field: 20, ..Default::default() };
        let CasinoRes::Craps { table, chips: c } = ask(&hub, "carol", CasinoReq::CrapsBets { bets: bets.clone() }).unwrap() else { panic!() };
        assert_eq!((table.bets.clone(), c), (bets, chips - 120));
        chips = c;
        for k in 0..20 {
            let before = open(&hub, "carol");
            if before.craps.bets.is_empty() {
                let CasinoRes::Craps { chips: c, .. } = ask(&hub, "carol", CasinoReq::CrapsBets { bets: craps::Bets { field: 10, ..Default::default() } }).unwrap() else { panic!() };
                chips = c;
            }
            let commit = open(&hub, "carol").commit;
            let CasinoRes::Round { round } = ask(&hub, "carol", CasinoReq::CrapsRoll { commit, seed: [k; 32] }).unwrap() else { panic!() };
            casino::verify(&commit, &round.server_seed, &round.client_seed, round.nonce, &round.outcome).unwrap();
            assert_eq!(round.chips, chips + round.outcome.paid());
            chips = round.chips;
        }
        // Chips riding (a hand of blackjack, craps bets) when the server stops come back when it
        // starts again.
        let riding = open(&hub, "carol").craps.bets.total();
        let mut extra = 0;
        if let CasinoRes::Blackjack { .. } = ask(&hub, "carol", CasinoReq::Play { commit: open(&hub, "carol").commit, seed: [77; 32], bet: Bet::Blackjack { chips: 50 } }).unwrap() {
            extra = 50;
        }
        let have = hub.db.poker_record("carol").0.chips;
        Poker::casino_after_restart(&hub, &mut State::default());
        assert_eq!(hub.db.poker_record("carol").0.chips, have + riding + extra);
        assert!(Poker::at_risk(&hub).is_empty());
    }

    /// (0.16.29) The lobby names who's playing: whoever played last first, no more than it shows, and nobody who looks offline to everybody (invisible,
    /// or gone). A game with nobody left to name isn't there.
    #[test]
    fn the_lobby_names_only_whom_everybody_sees() {
        let playing = HashMap::from([("slots".to_string(), (0..9u64).map(|i| (format!("p{i}"), i)).collect()), ("keno".to_string(), HashMap::from([("ghost".to_string(), 50)]))]);
        let here = Poker::here(&playing, |uid| !matches!(uid, "ghost" | "p8" | "p3"));
        assert_eq!(here, [("slots".to_string(), ["p7", "p6", "p5", "p4", "p2", "p1"].map(String::from).to_vec())]);
        assert_eq!(pyr_poker::net::HERE, 6);
    }
}
