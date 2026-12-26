//! Poker as this Pyr sees it on a server: the lobby, the tables it's watching or sitting at
//! (with what just happened, for the table to animate), the clock, my record, and the check of
//! every shuffle (this Pyr adds a seed to each hand it's dealt into, and checks the dealer's
//! seed against its promise when the hand is over).

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use pyr_poker::cards::Card;
use pyr_poker::fair;
use pyr_poker::game::Event;
use pyr_poker::net::{GainsView, HandHistory, LeaderRow, PlayerView, PrizeView, StaffView, RecordView, SeatView, TableId, TableSummary, TableView, ToApp, TourneyId, TourneySummary, TourneyView};

/// How a hand's shuffle checked out.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// Waiting for the hand to end.
    Pending,
    /// The dealer kept its promise, my seed was used, and every card matched.
    Fair,
    Problem(String),
}

#[derive(Clone, Debug)]
pub struct HandCheck {
    pub commit: [u8; 32],
    pub my_seed: Option<[u8; 32]>,
    pub seeds: Option<Vec<[u8; 32]>>,
    /// The order seats were dealt in, cards each, and my seat (to find my cards in the deck).
    pub dealt_order: Vec<usize>,
    pub per_seat: usize,
    pub my_cards: Vec<Card>,
    pub my_seat: Option<usize>,
    pub check: Check,
}

/// A table this Pyr follows.
#[derive(Clone, Debug)]
pub struct TableLive {
    pub view: TableView,
    /// This hand's events as they came (for the table to animate and show the log).
    pub events: Vec<(Instant, Event)>,
    /// Who sat where as it began: whose those events are. (Somebody may have sat down since where another got up: see [`TableLive::theirs`].)
    pub dealt: Vec<Option<SeatView>>,
    /// Whose turn and when their time runs out; their time bank.
    pub clock: Option<(usize, Instant, Duration, u64)>,
    pub emotes: Vec<(usize, String, Instant)>,
    /// What bots said at the table lately: (seat, words, when).
    pub says: Vec<(usize, String, Instant)>,
    /// Shuffle checks by hand.
    pub checks: BTreeMap<u64, HandCheck>,
    /// Every shuffle checked and found fair at this table since I opened it (the count shown:
    /// `checks` keeps only the last few, so counting those would go 29, 30, 29, 30).
    pub fair_total: u64,
    /// The player to act ran out of time and is on their time bank now.
    pub in_bank: bool,
    /// How many of the hand's events there were when the clock last started.
    pub clock_events: usize,
    /// When the last hand ended (to leave the result on the table for a moment).
    pub ended_at: Option<Instant>,
    /// A rabbit hunted (0.13.4): turned over on the table, then kept small a moment into the
    /// next hand.
    pub rabbit: Option<RabbitLive>,
}

impl TableLive {
    /// Whether what's happened at a seat this hand happened to whoever's in it now. (0.16.31: sat down where a bot had just won a hand, I had its fifty chips
    /// floating up off me, and its words in my mouth.)
    pub fn theirs(&self, seat: usize) -> bool {
        fn who(seats: &[Option<SeatView>], i: usize) -> Option<&str> {
            Some(seats.get(i)?.as_ref()?.player.as_str())
        }
        who(&self.dealt, seat).is_none_or(|was| who(&self.view.seats, seat).is_none_or(|is| is == was))
    }
}

/// A hunted rabbit: the board a hand would have had, and when it came.
#[derive(Clone, Debug)]
pub struct RabbitLive {
    pub hand: u64,
    pub by: String,
    pub board: Vec<Card>,
    /// How many of the board were really dealt.
    pub had: usize,
    pub at: Instant,
}

/// Things to be told of once, as the app shows them: it takes them a moment after it's read them, and one that comes in that moment is still told.
#[derive(Clone, Debug)]
pub struct Telling<T> {
    here: Vec<T>,
    /// How many there have been before those.
    gone: u64,
}

impl<T> Default for Telling<T> {
    fn default() -> Self {
        Telling { here: Vec::new(), gone: 0 }
    }
}

impl<T> Telling<T> {
    pub fn tell(&mut self, it: T) {
        self.here.push(it);
    }

    /// Those that haven't been told, `told` having been (it's all of them after).
    pub fn new_since(&self, told: &mut u64) -> &[T] {
        let all = self.gone + self.here.len() as u64;
        // (Another count's: the server's been connected to again, and everything here is new.)
        if *told < self.gone || *told > all {
            *told = self.gone;
        }
        let new = &self.here[(*told - self.gone) as usize..];
        *told = all;
        new
    }

    /// Lets go of what's been told.
    pub fn take(&mut self, told: u64) {
        let n = told.saturating_sub(self.gone).min(self.here.len() as u64);
        self.here.drain(..n as usize);
        self.gone += n;
    }
}

/// News for me from the casino, shown big.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Said to the whole casino by who runs it.
    Said { from: String, text: String },
    /// Something given me: what, and what they wrote with it.
    Gift { from: String, what: String, note: String },
    /// A table's prize box, and who won it.
    Box { name: String, what: String },
    /// A table I had open was closed.
    Closed { table: String },
}

/// Casino chat lines kept here.
const CHAT_KEPT: usize = 300;

/// What the control room last said (0.13.5).
#[derive(Clone, Debug, Default)]
pub struct CmsLive {
    pub overview: Option<pyr_poker::net::CmsOverview>,
    pub players: Option<Vec<pyr_poker::net::CmsPlayer>>,
    /// Whether I'm the Owner of the Game (who lets people in), and who's in: (name, id).
    pub access: Option<(bool, Vec<(String, String)>)>,
    /// What was just done, to say (the app takes them).
    pub done: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct PokerState {
    /// The casino's chat (0.13.0 servers): the lines kept, whether they've been asked for, and
    /// lines come in since I last looked.
    pub chat: Vec<pyr_poker::net::ChatLine>,
    pub chat_loaded: bool,
    pub chat_unread: u32,
    pub lobby: Option<Vec<TableSummary>>,
    /// Who has the front seat in the lobby, by their key (0.16.31; nobody: the casino's own).
    pub face: String,
    pub me: Option<RecordView>,
    pub tables: BTreeMap<TableId, TableLive>,
    pub leaderboard: Option<Vec<LeaderRow>>,
    /// The MMR ladder, as last asked for.
    pub ratings: Option<Vec<pyr_poker::net::RatingRow>>,
    pub history: Option<(TableId, HandHistory)>,
    /// Someone right-clicked at a table: how they've played, and their last hands.
    pub player: Option<(TableId, PlayerView)>,
    /// Experience, achievements and level-ups to celebrate (the app takes them).
    pub gains: Telling<GainsView>,
    /// News to show big: a Game Master's gift to me, a prize box won.
    pub notices: Telling<Notice>,
    /// Pyr Poker's staff, when asked for.
    pub staff: Option<StaffView>,
    /// The whole staff log, when asked for (0.13.4), and how many times it's come (so a
    /// download waits for the one it asked for).
    pub staff_log_all: Option<Vec<pyr_poker::net::StaffLog>>,
    pub staff_log_seq: u64,
    /// The control room (0.13.5), as it last answered.
    pub cms: CmsLive,
    /// The daily chips just taken (how many; none: already taken today).
    pub daily: Option<Option<u64>>,
    /// The last refusal, in the server's words.
    pub error: Option<String>,
    /// Tournaments here, and the ones followed in full.
    pub tourneys: Option<Vec<TourneySummary>>,
    pub tourney: BTreeMap<TourneyId, TourneyView>,
    /// Pyr Casino.
    pub casino: crate::casino::CasinoLive,
    /// Blackjack tables (0.12.0 servers): the list, and the one I'm at or watching.
    pub bj_tables: Option<Vec<pyr_poker::net::BjSummary>>,
    pub bj: Option<BjLive>,
    /// Craps and baccarat tables (0.12.0 servers): the lists, and the one I'm at or watching.
    pub craps_tables: Option<Vec<pyr_poker::net::CrapsSummary>>,
    pub craps: Option<SharedLive<pyr_poker::net::CrapsView>>,
    pub bac_tables: Option<Vec<pyr_poker::net::BacSummary>>,
    pub bac: Option<SharedLive<pyr_poker::net::BacView>>,
    /// Roulette tables (0.13.0 servers): the list, and the one I'm at or watching.
    pub rl_tables: Option<Vec<pyr_poker::net::RlSummary>>,
    pub rl: Option<SharedLive<pyr_poker::net::RlView>>,
    /// Dominó tables (0.13.11 servers): the list, and the one I'm at or watching.
    pub dom_tables: Option<Vec<pyr_poker::net::DomSummary>>,
    pub dom: Option<SharedLive<pyr_poker::net::DomView>>,
    /// The Bonfire (0.12.0 servers): how it stands and when that came; each fire's fingerprint
    /// as first seen here; and a fire just lit (to show), as it checked out here.
    pub bonfire: Option<(pyr_poker::net::BonfireView, Instant)>,
    pub bonfire_commits: BTreeMap<u64, [u8; 32]>,
    pub bonfire_lit: Option<(pyr_poker::net::BonfireDraw, Instant, Result<(), String>)>,
    /// Emotes at blackjack, craps and baccarat tables lately: (game, table, seat, emote, when).
    pub game_emotes: Vec<(pyr_poker::net::TableGame, u64, u8, String, Instant)>,
    /// What's come for a table but is held back to be shown in its turn, with when: an all-in's
    /// board a street at a time (as on television), and everything after it (the pot, the next
    /// hand, a tournament's news) behind it.
    pub held: BTreeMap<TableId, VecDeque<(Instant, ToApp)>>,
    /// Prop bets in chat (servers with `PROPS_FEATURE`): the props as last heard (by id), when
    /// each was last asked for, ones I just opened (for their message in chat), and what
    /// happened to me on them (to say: text, chips in or out).
    pub props: BTreeMap<u64, pyr_poker::props::PropView>,
    /// When each prop was last heard of (`props_version` as it was then): Pyr Prop Bets' window is
    /// told only of the ones heard of since it was last told.
    pub props_at: BTreeMap<u64, u64>,
    /// The server's best at props, and the casino's own props here (servers with
    /// `PROPS_HOUSE_FEATURE`), as last told; `props_version` goes up with them too.
    pub prop_stats: Option<pyr_poker::props::PropStats>,
    pub prop_auto: Option<pyr_poker::props::PropAuto>,
    pub props_asked: BTreeMap<u64, Instant>,
    pub props_opened: Vec<pyr_poker::props::PropView>,
    pub prop_notes: Vec<(u64, String, i64)>,
    /// Goes up whenever a prop is heard of or changes (Pyr Prop Bets' own window is told then).
    pub props_version: u64,
    /// What the server said no to on props lately (the last five), for Pyr Prop Bets' own window.
    pub prop_refusals: Vec<String>,
    /// My parlays (servers with `PARLAYS_FEATURE`): the ones riding and the latest that are
    /// over, newest first; `props_version` goes up with them too.
    pub parlays: Vec<pyr_poker::props::ParlayView>,
    /// Goes up whenever they change (Pyr Prop Bets' own window is told them again then).
    pub parlays_version: u64,
    /// Invites to a table (0.13.6): the table, who from, its name, when it came. (Not from
    /// someone I've blocked; the newest last.)
    pub table_invites: Vec<(pyr_poker::net::TableRef, String, String, Instant)>,
    /// The casino's store (servers with `STORE_FEATURE`), as last told; what I've opened there lately, the newest last (more than one page may have asked), and the
    /// clicks nothing came of.
    pub store: Option<std::sync::Arc<pyr_poker::store::StoreView>>,
    pub store_opened: Vec<StoreOpened>,
    pub store_no: Vec<u64>,
    /// Goes up with everything that happens at a table or a game, or to me (0.16.29: a page where nothing's going on is drawn less often).
    pub heard: u64,
    /// My Pyr's seeds at every table I've bet at lately.
    my_seeds: BTreeMap<(SeedAt, u64), MySeeds>,
    /// The last bet of mine that had been made when the server last told me my own numbers.
    numbers_by: u64,
}

/// As many of the store's answers as are kept, for the pages that asked.
const ANSWERS: usize = 8;

/// Something I've opened in the store, and whether it was fair: my own Pyr opened it again, from the house's seed (it had its fingerprint before) and its own.
#[derive(Clone, Debug)]
pub struct StoreOpened {
    pub it: pyr_poker::store::Opened,
    pub fair: Result<(), String>,
}

/// The seeds my Pyr sent a table with its bets, each with the round (roll, coup, spin, hand) it was for: what that round's checked by.
///
/// A bet can be changed until the round, each time with a new seed, and the house is to use the one that came with the last bet it took: a house that could
/// pick one of them could pick its round. So each is noted as it's sent, and what the house said of it as that comes; and a round's fair with the seed of my
/// last bet in it, of those the house didn't refuse. The answers are taken in by tasks of their own, though: in any order, and maybe after the round's been
/// shown. A round that's shown without that seed, or while an answer's still to come, waits for them (a few chips put down fast could say "my Pyr's seed
/// wasn't used" of a round that was fair, up to 0.16.30). And these are kept by table, whatever's on the screen: a round that's waiting isn't let off because
/// I've left.
#[derive(Clone, Debug, Default)]
struct MySeeds {
    /// In the order they were sent. (One the house refused isn't here anymore.)
    bets: Vec<SentBet>,
    /// Rounds that have been shown and still wait: which, the seeds they had (in hex), and when they were shown.
    waiting: Vec<(u64, Vec<String>, Instant)>,
    /// The last round looked at: its number, and the house's fingerprint for it (a server that's been started again counts from one again).
    seen: Option<(u64, [u8; 32])>,
}

#[derive(Clone, Debug)]
struct SentBet {
    round: u64,
    /// Which one it was of all I've sent.
    nth: u64,
    /// In hex, as a round shows it.
    seed: String,
    said: Said,
    /// Nothing was put down with it ("I'm ready", at craps): the house may have stood me up for that before the roll, my seed and all.
    empty: bool,
}

/// What the house said of a bet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Nothing,
    Taken,
    Refused,
    /// The connection went before it said, or before the round (it stands me up then): there's no knowing whether it's in it.
    Unknown,
}

/// What a round comes to, as far as my seed goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comes {
    /// My seed's in it, or it needn't be.
    Fair,
    /// It was made without.
    Without,
    /// There's no telling (see [`Said::Unknown`]).
    Unknown,
    /// There's no telling yet.
    Later,
}

/// How long a round that's shown without my seed waits for the answers to be noted, once they've all come.
const SEEDS_NOTED: Duration = Duration::from_secs(3);
/// And for one that hasn't come: as long as a line can stall and come back (a house that says nothing for longer than that is hiding something). (A chip put
/// down as the ball went, refused, and the refusal three seconds late, was a fair spin called wrong: 0.16.31.)
const ANSWERS_COME: Duration = Duration::from_secs(25);

impl MySeeds {
    /// A bet's gone to the house.
    fn sent(&mut self, round: u64, nth: u64, seed: [u8; 32], empty: bool) {
        let at = self.bets.partition_point(|b| b.nth < nth);
        self.bets.insert(at, SentBet { round, nth, seed: pyr_poker::net::hex32::to_hex(&seed), said: Said::Nothing, empty });
    }

    fn answered(&mut self, nth: u64, said: Said) {
        match said {
            Said::Refused => self.bets.retain(|b| b.nth != nth),
            // (Taken, but my seat went before the round: there's no knowing still.)
            _ => self.bets.iter_mut().filter(|b| b.nth == nth && b.said != Said::Unknown).for_each(|b| b.said = said),
        }
    }

    /// The house says I'm not sitting there anymore: my seeds for `coming` and after went with my seat. They're not forgotten for that: a round of theirs is
    /// neither right nor wrong without them. (A house that said it for a moment, between my bet and the round, had "✓" for one made without my seed.)
    fn stood_up(&mut self, coming: u64) {
        self.bets.iter_mut().filter(|b| b.round >= coming).for_each(|b| b.said = Said::Unknown);
    }

    /// `round` was made, I'm sitting there, and I wasn't in it: a bet I made for it came too late, and what the house took it for is the next. (It isn't told at
    /// blackjack or dominó which it was for.)
    fn not_in(&mut self, round: u64) {
        self.bets.iter_mut().filter(|b| b.round == round).for_each(|b| b.round += 1);
    }

    /// Whether a seed of mine for `round` is among those it was made with.
    fn in_it(&self, round: u64, seeds: &[(u8, String)]) -> bool {
        self.bets.iter().any(|b| b.round == round && seeds.iter().any(|(_, h)| *h == b.seed))
    }

    /// Whether every bet I've noted for `round` was made before the `nth`, or was that one.
    fn all_by(&self, round: u64, nth: u64) -> bool {
        self.bets.iter().filter(|b| b.round == round).all(|b| b.nth <= nth)
    }

    /// The connection's gone, and my seat with it: what became of the bets on rounds that haven't been shown, and of those that weren't answered, there's
    /// no knowing now.
    fn cut_off(&mut self) {
        let (seen, waiting) = (self.seen.map_or(0, |s| s.0), &self.waiting);
        for b in &mut self.bets {
            let shown = b.round <= seen || waiting.iter().any(|w| w.0 == b.round);
            if b.said == Said::Nothing || !shown {
                b.said = Said::Unknown;
            }
        }
    }

    /// My seat in `round`, by the seed it was shown with there.
    fn seat_in(&self, round: u64, seeds: &[(u8, String)]) -> Option<u8> {
        let mine = |h: &str| self.bets.iter().any(|b| b.round == round && b.said != Said::Unknown && b.seed == h);
        seeds.iter().find(|(_, h)| mine(h)).map(|(seat, _)| *seat)
    }

    /// What `round` comes to, shown with the seeds `used`. `last_word`: there's been time enough for every answer.
    fn comes(&self, round: u64, used: &[String], last_word: bool) -> Comes {
        let mine = || self.bets.iter().filter(move |b| b.round == round);
        // (Until they're all answered: my last bet's seed in it, and then that bet refused, is a round made with a seed that was no bet's.)
        if !last_word && mine().any(|b| b.said == Said::Nothing) {
            return Comes::Later;
        }
        match mine().last() {
            None => Comes::Fair,
            Some(b) if used.contains(&b.seed) => Comes::Fair,
            Some(b) if b.said == Said::Unknown || b.empty => Comes::Unknown,
            Some(_) if last_word => Comes::Without,
            Some(_) => Comes::Later,
        }
    }

    /// `round` has been shown, with these seeds in it. What it comes to; if there's no telling yet, `settle` says.
    fn shown(&mut self, round: u64, seeds: &[(u8, String)], now: Instant) -> Comes {
        let used: Vec<String> = seeds.iter().map(|(_, h)| h.clone()).collect();
        let comes = self.comes(round, &used, false);
        if comes == Comes::Later {
            self.waiting.push((round, used, now));
        }
        comes
    }

    /// How long `round` waits.
    fn patience(&self, round: u64) -> Duration {
        if self.bets.iter().any(|b| b.round == round && b.said == Said::Nothing) { ANSWERS_COME } else { SEEDS_NOTED }
    }

    /// When the first of those that wait has waited long enough.
    fn next_due(&self) -> Option<Instant> {
        self.waiting.iter().map(|(round, _, since)| *since + self.patience(*round)).min()
    }

    /// The rounds that waited and don't have to anymore, and what they come to.
    fn settle(&mut self, now: Instant) -> Vec<(u64, Comes)> {
        let mut told = Vec::new();
        for (round, used, since) in std::mem::take(&mut self.waiting) {
            match self.comes(round, &used, now.saturating_duration_since(since) >= self.patience(round)) {
                Comes::Later => self.waiting.push((round, used, since)),
                comes => told.push((round, comes)),
            }
        }
        told
    }

    /// Whether `round`, with the house's `commit` for it, is one that hasn't been looked at (a table opened again shows its last one again).
    fn is_new(&mut self, round: u64, commit: [u8; 32]) -> bool {
        self.seen.replace((round, commit)) != Some((round, commit))
    }

    /// Forgets the seeds of rounds that have been looked at and don't wait (and those of a server that has since begun again, whose rounds were far ahead of this
    /// one's: kept, they were looked for in its rounds of the same number, which I'd no part in).
    fn tidy(&mut self, last: u64) {
        let waiting = &self.waiting;
        self.bets.retain(|b| (b.round > last && b.round <= last + 2) || waiting.iter().any(|w| w.0 == b.round));
    }
}

/// A table my bets go to with a seed of my Pyr's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeedAt {
    Blackjack,
    Craps,
    Baccarat,
    Roulette,
    Domino,
}

impl SeedAt {
    /// What it's called where something's wrong, and what its rounds are.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            SeedAt::Blackjack => ("Blackjack table", "round"),
            SeedAt::Craps => ("Craps table", "roll"),
            SeedAt::Baccarat => ("Baccarat table", "coup"),
            SeedAt::Roulette => ("Roulette table", "spin"),
            SeedAt::Domino => ("Dominó table", "hand"),
        }
    }
}

/// The house's fingerprint for each of a table's rounds to come, as it showed it beforehand: what that round has to come out of. (Checked against what's shown
/// when it's over, as my Pyr's own seeds are: `MySeeds`.)
#[derive(Clone, Debug, Default)]
pub struct Commits {
    shown: BTreeMap<u64, [u8; 32]>,
    /// Those from before the connection last went. A house that's been started again (an update) counts its rounds from one again, and has other seeds for them:
    /// held against it, every round of an evening had "the house showed a different fingerprint". They aren't forgotten, though, or a house could cut the
    /// line, change its seed and have its "✓": a round that differs from one of these alone is neither right nor wrong.
    before: BTreeMap<u64, [u8; 32]>,
}

/// How what a round was made of goes with the fingerprint that was shown for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Print {
    /// It's that one's (or there was none shown to me).
    Same,
    Another,
    /// (See [`Commits::before`].)
    NoTelling,
}

impl Commits {
    /// The house shows this one for its round to come.
    fn show(&mut self, coming: u64, commit: [u8; 32]) {
        // (Its count's gone back: it has been started again, and the ones before were for other rounds.)
        if self.before.last_key_value().is_some_and(|(last, _)| coming < *last) {
            self.before.clear();
        }
        self.shown.entry(coming).or_insert(commit);
    }

    fn of(&self, round: u64, commit: &[u8; 32]) -> Print {
        let other = |all: &BTreeMap<u64, [u8; 32]>| all.get(&round).is_some_and(|c| c != commit);
        match (other(&self.shown), other(&self.before)) {
            (true, _) => Print::Another,
            (_, true) => Print::NoTelling,
            _ => Print::Same,
        }
    }

    /// The connection's gone.
    fn line_went(&mut self) {
        self.before.append(&mut self.shown);
    }

    /// Forgets those of long ago.
    fn tidy(&mut self, last: u64) {
        self.shown.retain(|r, _| *r + 50 > last);
        self.before.retain(|r, _| *r + 50 > last);
    }
}

/// The blackjack table I'm at or watching.
#[derive(Clone, Debug)]
pub struct BjLive {
    pub view: pyr_poker::net::BjView,
    /// When it came (its clock counts down from then).
    pub at: Instant,
    pub commits: Commits,
    /// The last round checked, and how many have checked out here.
    pub checked_round: u64,
    pub fair: u64,
}

impl BjLive {
    fn new(view: pyr_poker::net::BjView, now: Instant) -> BjLive {
        BjLive { view, at: now, commits: Commits::default(), checked_round: 0, fair: 0 }
    }
}

/// A craps or baccarat table I'm at or watching: how it is, the house's fingerprint for each
/// roll (or coup) as shown before it, and how the checks went.
#[derive(Clone, Debug)]
pub struct SharedLive<V> {
    pub view: V,
    /// When it came (its clock counts down from then).
    pub at: Instant,
    pub commits: Commits,
    /// The last roll (or coup) checked, how many have checked out, and the dice of the last few
    /// rolls (craps) seen here, newest first.
    pub checked: u64,
    pub fair: u64,
    pub rolls: Vec<(u8, u8)>,
}

impl<V> SharedLive<V> {
    fn new(view: V, now: Instant) -> SharedLive<V> {
        SharedLive { view, at: now, commits: Commits::default(), checked: 0, fair: 0, rolls: Vec::new() }
    }
}

/// What the engine does after taking a message in: send this Pyr's seed for a shuffle.
pub struct SendSeed {
    pub table: TableId,
    pub hand: u64,
    pub seed: [u8; 32],
}

/// A list, or how the Bonfire stands: what's asked for every few seconds whatever's going on.
fn how_things_stand(msg: &ToApp) -> bool {
    matches!(
        msg,
        ToApp::Lobby { .. }
            | ToApp::Leaderboard { .. }
            | ToApp::Ratings { .. }
            | ToApp::BjTables { .. }
            | ToApp::DomTables { .. }
            | ToApp::CrapsTables { .. }
            | ToApp::BacTables { .. }
            | ToApp::RlTables { .. }
            | ToApp::Tourneys { .. }
            | ToApp::Bonfire { .. }
            | ToApp::Staff { .. }
    )
}

impl PokerState {
    pub fn table(&self, id: TableId) -> Option<&TableLive> {
        self.tables.get(&id)
    }

    /// Takes in a message from the server (shown now, or held to be shown in its turn).
    pub fn apply(&mut self, msg: ToApp, now: Instant) -> Option<SendSeed> {
        self.pump(now);
        let msg = self.hold(msg, now)?;
        self.apply_now(msg, now)
    }

    /// When the next held message is due (to show it then), or a round's waited long enough for its answers.
    pub fn next_due(&self) -> Option<Instant> {
        let held = self.held.values().filter_map(|q| q.front().map(|(at, _)| *at));
        held.chain(self.my_seeds.values().filter_map(MySeeds::next_due)).min()
    }

    /// A hand I'm in is still being shown (its board coming a street at a time), though it's all been played and what came of it is known here: nothing that
    /// gives it away is to be said yet.
    pub fn playing_out(&self) -> bool {
        self.held.iter().any(|(id, q)| !q.is_empty() && self.tables.get(id).is_some_and(|t| t.view.my_seat.is_some()))
    }

    /// Shows what's held and now due.
    pub fn pump(&mut self, now: Instant) {
        self.settle_rounds(now);
        let mut due = Vec::new();
        for q in self.held.values_mut() {
            while q.front().is_some_and(|(at, _)| *at <= now) {
                due.extend(q.pop_front().map(|(_, m)| m));
            }
        }
        self.held.retain(|_, q| !q.is_empty());
        for m in due {
            let _ = self.apply_now(m, now);
        }
    }

    /// A table gone at once (whatever was still to be shown at it with it).
    pub fn forget_table(&mut self, table: TableId) {
        self.held.remove(&table);
        // (As if closed, without the words about the chips: the caller says why.)
        self.tables.remove(&table);
        if let Some(l) = &mut self.lobby {
            l.retain(|t| t.id != table);
        }
    }

    /// Holds a message back when it has to wait its turn: the board of a hand everyone's all in
    /// comes a street at a time (each card turned over a moment after the last), with the
    /// hands turned over first, and the pot pushed a moment after the river. Whatever comes
    /// for the table meanwhile waits behind it (so nothing gives away how it ends: the stacks,
    /// a bot's word, the tournament's news). The rest comes back to be shown now: emotes too
    /// (people watching the board come are seeing what everyone sees, and that's the moment
    /// for them).
    fn hold(&mut self, msg: ToApp, now: Instant) -> Option<ToApp> {
        use pyr_poker::room::{RUNOUT_FIRST_MS, RUNOUT_SHOW_MS, RUNOUT_STREET_MS, RUNOUT_WIN_MS};
        let ms = Duration::from_millis;
        let table = match &msg {
            ToApp::Event { table, .. }
            | ToApp::Clock { table, .. }
            | ToApp::Say { table, .. }
            | ToApp::PrizeWon { table, .. }
            | ToApp::Closed { table } => Some(*table),
            ToApp::Snapshot { table } => Some(table.id),
            ToApp::Tourney { view } => self.held.iter().find(|(id, q)| !q.is_empty() && self.tables.get(id).is_some_and(|t| t.view.tourney == Some(view.id))).map(|(id, _)| *id),
            _ => None,
        };
        let Some(id) = table else { return Some(msg) };
        let street = |m: &ToApp| matches!(m, ToApp::Event { event: Event::Street { .. }, .. });
        let shown = |m: &ToApp| matches!(m, ToApp::Event { event: Event::Shown { .. }, .. });
        if self.held.get(&id).is_none_or(|q| q.is_empty()) {
            // Only an all-in's street starts it: two or more still in, fewer than two able to bet.
            if !street(&msg) || !self.tables.get(&id).is_some_and(|t| runout(&t.view)) {
                return Some(msg);
            }
            self.held.entry(id).or_default().push_back((now + ms(RUNOUT_FIRST_MS), msg));
            return None;
        }
        let q = self.held.entry(id).or_default();
        let last = q.back().map(|(at, _)| *at).unwrap_or(now).max(now);
        let due = if street(&msg) {
            last + ms(RUNOUT_STREET_MS)
        } else if shown(&msg) && q.iter().all(|(_, m)| street(m) || shown(m)) {
            // Everyone's cards turn over before the board comes.
            let at = q.iter().position(|(_, m)| street(m)).unwrap_or(q.len());
            q.insert(at, (now + ms(RUNOUT_SHOW_MS), msg));
            return None;
        } else if matches!(msg, ToApp::Event { event: Event::Returned { .. } | Event::Won { .. }, .. }) && q.back().is_some_and(|(_, m)| street(m)) {
            // (Whichever's first: what nobody called goes back before the pot's pushed, and with that between them the pot was pushed in the very moment the
            // river came, and said who'd won with it face down. 0.16.32.)
            last + ms(RUNOUT_WIN_MS)
        } else {
            last
        };
        q.push_back((due, msg));
        // (Never more than a few hands' worth: with nobody looking, it's shown all at once.)
        if q.len() > 400 {
            let all: Vec<ToApp> = q.drain(..).map(|(_, m)| m).collect();
            self.held.remove(&id);
            for m in all {
                let _ = self.apply_now(m, now);
            }
        }
        None
    }

    fn apply_now(&mut self, msg: ToApp, now: Instant) -> Option<SendSeed> {
        if !how_things_stand(&msg) {
            self.heard += 1;
        }
        match msg {
            ToApp::Lobby { tables, me, face } => {
                self.lobby = Some(tables);
                self.me = Some(me);
                self.face = face;
            }
            ToApp::Snapshot { table } => {
                let id = table.id;
                match self.tables.get_mut(&id) {
                    Some(t) => {
                        // A new hand: the last one's events go.
                        if t.view.hand != table.hand && table.hand.is_some() {
                            t.events.clear();
                            t.dealt.clone_from(&table.seats);
                            t.ended_at = None;
                        }
                        let mut table = table;
                        if t.ended_at.is_some() && table.hand.is_none_or(|h| t.view.hand == Some(h)) {
                            // A hand just ended: the board and the cards shown stay on the
                            // table until the next one's dealt.
                            table.board = std::mem::take(&mut t.view.board);
                            table.hand = t.view.hand;
                            for (new, old) in table.seats.iter_mut().zip(t.view.seats.iter()) {
                                if let (Some(n), Some(o)) = (new.as_mut(), old.as_ref())
                                    && n.player == o.player
                                {
                                    n.cards = o.cards.clone();
                                    n.in_hand = o.in_hand;
                                    n.folded = o.folded;
                                }
                            }
                        }
                        // (0.16.31) What was said at a seat was said by whoever sat there: it isn't put in the mouth of whoever's taken it since.
                        let who = |v: &TableView, i: usize| v.seats.get(i).and_then(|s| s.as_ref()).map(|s| s.player.clone());
                        let same = |i: usize| who(&t.view, i) == who(&table, i);
                        t.says.retain(|w| same(w.0));
                        t.emotes.retain(|w| same(w.0));
                        t.view = table;
                    }
                    None => {
                        let dealt = table.seats.clone();
                        self.tables.insert(id, TableLive { view: table, events: Vec::new(), dealt, clock: None, emotes: Vec::new(), says: Vec::new(), checks: BTreeMap::new(), fair_total: 0, in_bank: false, clock_events: 0, ended_at: None, rabbit: None });
                    }
                }
            }
            ToApp::Event { table, hand, event } => {
                let Some(t) = self.tables.get_mut(&table) else { return None };
                if t.view.hand != Some(hand) {
                    t.events.clear();
                    t.dealt.clone_from(&t.view.seats);
                    t.view.hand = Some(hand);
                }
                apply_event(t, hand, &event);
                t.events.push((now, event));
            }
            ToApp::Shuffle { table, hand, commit, .. } => {
                let Some(t) = self.tables.get_mut(&table) else { return None };
                let seated = t.view.my_seat.is_some();
                let mut seed = [0u8; 32];
                let send = seated && getrandom::getrandom(&mut seed).is_ok();
                t.checks.insert(
                    hand,
                    HandCheck { commit, my_seed: send.then_some(seed), seeds: None, dealt_order: Vec::new(), per_seat: 0, my_cards: Vec::new(), my_seat: t.view.my_seat, check: Check::Pending },
                );
                // (Only the last few hands' checks are kept.)
                while t.checks.len() > 30 {
                    let first = *t.checks.keys().next().unwrap();
                    t.checks.remove(&first);
                }
                if send {
                    return Some(SendSeed { table, hand, seed });
                }
            }
            ToApp::Seeds { table, hand, seeds, fingerprint } => {
                let Some(c) = self.tables.get_mut(&table).and_then(|t| t.checks.get_mut(&hand)) else { return None };
                if fair::seeds_fingerprint(&seeds) != fingerprint {
                    c.check = Check::Problem("the list of seeds doesn't match its fingerprint".into());
                } else if let Some(mine) = c.my_seed
                    && !seeds.contains(&mine)
                {
                    c.check = Check::Problem("this Pyr's seed was left out of the shuffle".into());
                }
                c.seeds = Some(seeds);
            }
            ToApp::Reveal { table, hand, dealer, dealt } => {
                let Some(t) = self.tables.get_mut(&table) else { return None };
                let Some(c) = t.checks.get_mut(&hand) else { return None };
                if c.check != Check::Pending {
                    return None;
                }
                let Some(seeds) = c.seeds.clone() else {
                    c.check = Check::Problem("the hand was dealt without saying which seeds it used".into());
                    return None;
                };
                // What everyone saw, plus my own cards where they were dealt from.
                let mut seen = dealt.clone();
                if let Some(me) = c.my_seat
                    && let Some(i) = c.dealt_order.iter().position(|s| *s == me)
                {
                    let n = c.dealt_order.len();
                    for (round, card) in c.my_cards.iter().enumerate() {
                        let pos = round * n + i;
                        if seen.len() <= pos {
                            seen.resize(pos + 1, None);
                        }
                        seen[pos] = Some(*card);
                    }
                }
                c.check = match fair::verify(&c.commit, &dealer, &seeds, hand, &seen) {
                    Ok(()) => Check::Fair,
                    Err(e) => Check::Problem(e),
                };
                if c.check == Check::Fair {
                    t.fair_total += 1;
                }
            }
            ToApp::Clock { table, seat, ms, bank_ms } => {
                if let Some(t) = self.tables.get_mut(&table) {
                    // A second clock for the same turn (nothing happened since): the time bank.
                    t.in_bank = t.clock.is_some_and(|(s, ..)| s == seat) && t.view.to_act == Some(seat) && t.clock_events == t.events.len();
                    t.clock_events = t.events.len();
                    t.clock = Some((seat, now + Duration::from_millis(ms), Duration::from_millis(ms), bank_ms));
                }
            }
            ToApp::Emote { table, seat, emote } => {
                if let Some(t) = self.tables.get_mut(&table) {
                    t.emotes.retain(|e| now.duration_since(e.2) < Duration::from_secs(4));
                    t.emotes.push((seat, emote, now));
                }
            }
            ToApp::Say { table, seat, text } => {
                if let Some(t) = self.tables.get_mut(&table) {
                    t.says.retain(|e| now.duration_since(e.2) < Duration::from_secs(10));
                    t.says.push((seat, text, now));
                }
            }
            ToApp::Record { me, gains } => {
                if self.casino.open {
                    self.casino.chips = me.chips;
                }
                self.me = Some(me);
                if let Some(g) = gains {
                    self.gains.tell(g);
                }
            }
            ToApp::Leaderboard { rows } => self.leaderboard = Some(rows),
            ToApp::Ratings { rows } => self.ratings = Some(rows),
            ToApp::BjTables { tables } => self.bj_tables = Some(tables),
            ToApp::Bj { view } => self.bj_view(view, now),
            ToApp::DomTables { tables } => self.dom_tables = Some(tables),
            ToApp::Dom { view } => self.dom_view(view, now),
            ToApp::CrapsTables { tables } => self.craps_tables = Some(tables),
            ToApp::Craps { view } => self.craps_view(view, now),
            ToApp::BacTables { tables } => self.bac_tables = Some(tables),
            ToApp::Bac { view } => self.bac_view(view, now),
            ToApp::RlTables { tables } => self.rl_tables = Some(tables),
            ToApp::Rl { view } => self.rl_view(view, now),
            ToApp::Bonfire { view } => {
                self.bonfire_commits.entry(view.round).or_insert(view.commit);
                while self.bonfire_commits.len() > 20 {
                    let first = *self.bonfire_commits.keys().next().unwrap();
                    self.bonfire_commits.remove(&first);
                }
                self.bonfire = Some((view, now));
            }
            ToApp::GameEmote { game, table, seat, emote } => {
                self.game_emotes.retain(|e| now.duration_since(e.4) < Duration::from_secs(4));
                self.game_emotes.push((game, table, seat, emote, now));
            }
            ToApp::CasinoChat { lines, all } => {
                if all {
                    self.chat = lines;
                    self.chat_loaded = true;
                } else {
                    self.chat_unread = self.chat_unread.saturating_add(lines.len() as u32);
                    self.chat.extend(lines);
                }
                let over = self.chat.len().saturating_sub(CHAT_KEPT);
                self.chat.drain(..over);
            }
            ToApp::CasinoChatGone { id } => self.chat.retain(|l| l.id != id),
            // (Kept by the engine in its config, see `Engine::casino_open`.)
            ToApp::GmCert { .. } => {}
            ToApp::BonfireLit { draw } => {
                // Drawn again here: its seed against the fingerprint seen before it was lit.
                let checked = pyr_poker::casino::bonfire::check(&draw, self.bonfire_commits.get(&draw.round).copied());
                match &checked {
                    Ok(()) => self.casino.checked += 1,
                    Err(e) => self.casino.problems.push(e.clone()),
                }
                self.bonfire_lit = Some((draw, now, checked));
            }
            ToApp::History { table, hand } => self.history = Some((table, hand)),
            ToApp::Player { table, player } => self.player = Some((table, player)),
            ToApp::Staff { view } => self.staff = Some(view),
            ToApp::StaffLogAll { log } => {
                self.staff_log_all = Some(log);
                self.staff_log_seq += 1;
            }
            ToApp::Cms { res } => match res {
                pyr_poker::net::CmsRes::Overview(o) => self.cms.overview = Some(o),
                pyr_poker::net::CmsRes::Players { rows } => self.cms.players = Some(rows),
                pyr_poker::net::CmsRes::Access { owner, people } => self.cms.access = Some((owner, people)),
                pyr_poker::net::CmsRes::Done { what } => self.cms.done.push(what),
            },
            ToApp::Announcement { from, text } => self.notices.tell(Notice::Said { from, text }),
            // (Taken where who's blocked is known: see the connection's `TableInvite`.)
            ToApp::TableInvite { from, table, name } => self.table_invites.push((table, from, name, now)),
            ToApp::Casino { res } => {
                if matches!(res, pyr_poker::net::CasinoRes::State { .. }) {
                    // (My own numbers as the server has them, with every bet I've made till now in them that's been decided.)
                    self.numbers_by = self.my_seeds.values().flat_map(|m| &m.bets).map(|b| b.nth).max().unwrap_or(0).max(self.numbers_by);
                }
                self.casino.apply(res);
                if let Some(me) = self.me.as_mut()
                    && self.casino.open
                {
                    me.chips = self.casino.chips;
                }
            }
            ToApp::Gifted { from, chips, item, note } => {
                let what = prize_words(&PrizeView { chips, item, from: from.clone() });
                self.notices.tell(Notice::Gift { from, what, note });
            }
            ToApp::Rabbit { table, hand, by, board, had } => {
                if let Some(t) = self.tables.get_mut(&table) {
                    t.rabbit = Some(RabbitLive { hand, by, board, had, at: now });
                }
            }
            ToApp::PrizeWon { table, name, prize, .. } => {
                if let Some(t) = self.tables.get_mut(&table) {
                    t.view.prize = None;
                    self.notices.tell(Notice::Box { name, what: prize_words(&prize) });
                }
            }
            ToApp::Closed { table } => {
                // (Said to whoever had it open, as 0.13.28 says it. Not of a tournament's: they all close as it goes on and at its end, nobody's chips at them are
                // anybody's to have back, and it lay over the winner's moment. 0.16.32.)
                if let Some(t) = self.tables.remove(&table)
                    && t.view.tourney.is_none()
                {
                    self.notices.tell(Notice::Closed { table: t.view.name });
                }
                if let Some(l) = &mut self.lobby {
                    l.retain(|t| t.id != table);
                }
            }
            ToApp::Daily { chips, .. } => self.daily = Some(chips),
            ToApp::Tourneys { list } => self.tourneys = Some(list),
            ToApp::Tourney { view } => {
                // Its line in the list follows along.
                if let Some(l) = &mut self.tourneys
                    && let Some(row) = l.iter_mut().find(|t| t.id == view.id)
                {
                    row.phase = view.phase;
                    row.entrants = view.entrants.len();
                    row.players_left = view.entrants.iter().filter(|e| e.place.is_none()).count();
                    row.prize_pool = view.prize_pool;
                    row.level = view.level;
                }
                self.tourney.insert(view.id, view);
            }
            ToApp::Props { props } => {
                self.props_version += 1;
                for p in props {
                    self.prop_heard(p);
                }
                self.props_forget();
            }
            ToApp::PropOpened { prop } => {
                self.props_version += 1;
                self.prop_heard(prop.clone());
                self.props_opened.push(prop);
            }
            ToApp::PropNote { id, text, chips } => self.prop_notes.push((id, text, chips)),
            ToApp::PropStats { stats } => {
                self.prop_stats = Some(stats);
                self.props_version += 1;
            }
            ToApp::PropAuto { auto } => {
                self.prop_auto = Some(auto);
                self.props_version += 1;
            }
            // (What I've opened comes with the answer to my own click: `store_answered`.)
            ToApp::Store { mut view } => {
                view.opened = None;
                self.store = Some(std::sync::Arc::new(view));
            }
            ToApp::Parlays { parlays, all } => {
                if all {
                    self.parlays = parlays;
                } else {
                    for t in parlays {
                        match self.parlays.iter_mut().find(|mine| mine.id == t.id) {
                            Some(mine) => *mine = t,
                            None => self.parlays.push(t),
                        }
                    }
                }
                // (The ones riding first, then the latest over; newest first in each.)
                self.parlays.sort_by_key(|t| (t.state != pyr_poker::props::ParlayState::Open, std::cmp::Reverse(t.id)));
                self.parlays.truncate(200);
                self.parlays_version += 1;
                self.props_version += 1;
            }
        }
        None
    }

    /// A prop as the server just said it is. How its odds went comes only when one prop is
    /// looked up: what's known of that is kept through the changes that come without, and the
    /// odds as they are now are added to it.
    fn prop_heard(&mut self, mut p: pyr_poker::props::PropView) {
        use pyr_poker::props::{HISTORY, PricePoint};
        if p.history.is_empty()
            && let Some(old) = self.props.get_mut(&p.id)
        {
            p.history = std::mem::take(&mut old.history);
        }
        if !p.history.is_empty() {
            let now: Vec<f32> = p.prices().into_iter().map(|x| x as f32).collect();
            if p.history.last().is_some_and(|l| l.p.len() == now.len() && l.p.iter().zip(&now).any(|(a, b)| (a - b).abs() > 1e-6)) {
                p.history.push(PricePoint { at: pyr_proto::now_ms(), p: now });
                let n = p.history.len();
                if n > HISTORY * 2 {
                    p.history.drain(1..=n - HISTORY * 2);
                }
            }
        }
        self.props_at.insert(p.id, self.props_version);
        self.props.insert(p.id, p);
    }

    /// Props that are over and that I had nothing on are forgotten once there are thousands
    /// (a day of the casino's own is a few hundred), the oldest first.
    fn props_forget(&mut self) {
        const MANY: usize = 4000;
        if self.props.len() <= MANY {
            return;
        }
        let over: Vec<u64> = self
            .props
            .values()
            .filter(|p| matches!(p.state, pyr_poker::props::PropState::Settled | pyr_poker::props::PropState::Void) && p.mine.is_empty())
            .map(|p| p.id)
            .take(self.props.len() - MANY * 3 / 4)
            .collect();
        for id in over {
            self.props.remove(&id);
            self.props_at.remove(&id);
            self.props_asked.remove(&id);
        }
    }

    /// A blackjack table as it is now. A round just over is played again here from its seeds
    /// (the house's, shown only now, against the fingerprint it showed before the deal; and
    /// mine, which has to be among them), and counted in my statistics.
    fn bj_view(&mut self, view: pyr_poker::net::BjView, now: Instant) {
        use pyr_poker::net::BjStage;
        let mut anew = false;
        let b = match self.bj.as_mut() {
            Some(b) if b.view.id == view.id => {
                b.view = view;
                b.at = now;
                b
            }
            _ => {
                anew = true;
                self.bj.insert(BjLive::new(view, now))
            }
        };
        let mine = my_seeds(&mut self.my_seeds, SeedAt::Blackjack, b.view.id);
        // (Before the deal, the fingerprint shown is the coming round's.)
        if matches!(b.view.stage, BjStage::Waiting | BjStage::Betting) {
            b.commits.show(b.view.round_no, b.view.commit);
        }
        // (Not sitting: my seed for the coming round went with my seat. Until now a bet put
        // down, then standing up before the deal, said "my Pyr's seed wasn't used": 0.13.28 too.)
        if b.view.my_seat.is_none() && matches!(b.view.stage, BjStage::Waiting | BjStage::Betting) {
            mine.stood_up(b.view.round_no);
        }
        let Some(last) = b.view.last.clone().filter(|l| l.round != b.checked_round) else { return };
        b.checked_round = last.round;
        if !mine.is_new(last.round, last.commit) {
            return;
        }
        // (In a seat there and not in the round: my bet came too late for it.)
        if b.view.my_seat.is_some_and(|seat| !last.bets.iter().any(|x| x.0 == seat)) && !mine.in_it(last.round, &last.seeds) {
            mine.not_in(last.round);
        }
        let print = b.commits.of(last.round, &last.commit);
        let result = pyr_poker::bjroom::checked(&last).and_then(|o| match print {
            Print::Another => Err(format!("round {}: the house showed a different fingerprint before the deal", last.round)),
            _ => Ok(o),
        });
        match result {
            Ok(o) => {
                // (Back at a table I'd left with a hand going: the server's own numbers have it, if they've come since.)
                let counted = anew && mine.all_by(last.round, self.numbers_by);
                if mine.shown(last.round, &last.seeds, now) == Comes::Fair && print == Print::Same {
                    b.fair += 1;
                    self.casino.checked += 1;
                }
                // My hands, in my statistics as the server counts them (if I've stood up since, too).
                if !counted && let Some(me) = mine.seat_in(last.round, &last.seeds).and_then(|seat| o.for_seat(seat)) {
                    let o = pyr_poker::casino::Outcome::Blackjack(me);
                    pyr_poker::progress::count_casino(self.casino.stats.entry(o.stats_key()).or_default(), &o);
                }
            }
            Err(e) => self.casino.problems.push(format!("Blackjack table: {e}")),
        }
        b.commits.tidy(last.round);
        mine.tidy(last.round);
    }

    /// A craps table as it is now. A roll just made is rolled again here from its seeds (the
    /// house's, shown only now, against the fingerprint it showed before; and mine, which has to
    /// be among them).
    fn craps_view(&mut self, view: pyr_poker::net::CrapsView, now: Instant) {
        let c = match self.craps.as_mut() {
            Some(c) if c.view.id == view.id => {
                c.view = view;
                c.at = now;
                c
            }
            _ => self.craps.insert(SharedLive::new(view, now)),
        };
        let mine = my_seeds(&mut self.my_seeds, SeedAt::Craps, c.view.id);
        c.commits.show(c.view.roll_no, c.view.commit);
        // (Not sitting: my seed for the coming roll went with my seat; see the blackjack tables.)
        if c.view.my_seat.is_none() {
            mine.stood_up(c.view.roll_no);
        }
        let Some(last) = c.view.last.clone().filter(|l| l.roll != c.checked) else { return };
        c.checked = last.roll;
        c.rolls.insert(0, last.dice);
        c.rolls.truncate(24);
        if !mine.is_new(last.roll, last.commit) {
            return;
        }
        let print = c.commits.of(last.roll, &last.commit);
        let result = pyr_poker::crapsroom::check(&last).and_then(|()| match print {
            Print::Another => Err(format!("roll {}: the house showed a different fingerprint before the dice flew", last.roll)),
            _ => Ok(()),
        });
        match result {
            // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
            Ok(()) => {
                if mine.shown(last.roll, &last.seeds, now) == Comes::Fair && print == Print::Same {
                    c.fair += 1;
                    self.casino.checked += 1;
                }
            }
            Err(e) => self.casino.problems.push(format!("Craps table: {e}")),
        }
        c.commits.tidy(last.roll);
        mine.tidy(last.roll);
    }

    /// A baccarat table as it is now; a coup just dealt is dealt again here from its seeds.
    fn bac_view(&mut self, view: pyr_poker::net::BacView, now: Instant) {
        let b = match self.bac.as_mut() {
            Some(b) if b.view.id == view.id => {
                b.view = view;
                b.at = now;
                b
            }
            _ => self.bac.insert(SharedLive::new(view, now)),
        };
        let mine = my_seeds(&mut self.my_seeds, SeedAt::Baccarat, b.view.id);
        b.commits.show(b.view.coup_no, b.view.commit);
        if b.view.my_seat.is_none() {
            mine.stood_up(b.view.coup_no);
        }
        let Some(last) = b.view.last.clone().filter(|l| l.coup != b.checked) else { return };
        b.checked = last.coup;
        if !mine.is_new(last.coup, last.commit) {
            return;
        }
        let print = b.commits.of(last.coup, &last.commit);
        let result = pyr_poker::bacroom::check(&last).and_then(|()| match print {
            Print::Another => Err(format!("coup {}: the house showed a different fingerprint before the deal", last.coup)),
            _ => Ok(()),
        });
        match result {
            // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
            Ok(()) => {
                if mine.shown(last.coup, &last.seeds, now) == Comes::Fair && print == Print::Same {
                    b.fair += 1;
                    self.casino.checked += 1;
                }
            }
            Err(e) => self.casino.problems.push(format!("Baccarat table: {e}")),
        }
        b.commits.tidy(last.coup);
        mine.tidy(last.coup);
    }

    /// A roulette table as it is now; a spin just decided is spun again here from its seeds.
    fn rl_view(&mut self, view: pyr_poker::net::RlView, now: Instant) {
        let b = match self.rl.as_mut() {
            Some(b) if b.view.id == view.id => {
                b.view = view;
                b.at = now;
                b
            }
            _ => self.rl.insert(SharedLive::new(view, now)),
        };
        let mine = my_seeds(&mut self.my_seeds, SeedAt::Roulette, b.view.id);
        b.commits.show(b.view.spin_no, b.view.commit);
        if b.view.my_seat.is_none() {
            mine.stood_up(b.view.spin_no);
        }
        let Some(last) = b.view.last.clone().filter(|l| l.spin != b.checked) else { return };
        b.checked = last.spin;
        if !mine.is_new(last.spin, last.commit) {
            return;
        }
        let print = b.commits.of(last.spin, &last.commit);
        let result = pyr_poker::rlroom::check(&last).and_then(|()| match print {
            Print::Another => Err(format!("spin {}: the house showed a different fingerprint before the ball went", last.spin)),
            _ => Ok(()),
        });
        match result {
            // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
            Ok(()) => {
                if mine.shown(last.spin, &last.seeds, now) == Comes::Fair && print == Print::Same {
                    b.fair += 1;
                    self.casino.checked += 1;
                }
            }
            Err(e) => self.casino.problems.push(format!("Roulette table: {e}")),
        }
        b.commits.tidy(last.spin);
        mine.tidy(last.spin);
    }

    /// A bet of mine's gone to a table, the `nth` I've sent, for `round` there, with `seed` (and nothing put down with it: `empty`): what that round's checked by
    /// (see [`MySeeds`]). (The house isn't told at blackjack or dominó which round it's for: it's the coming one as I saw it, or, when it comes too late for
    /// that, the one after: `MySeeds::not_in`.)
    pub fn bet_sent(&mut self, at: SeedAt, table: u64, round: u64, nth: u64, seed: [u8; 32], empty: bool) {
        // (Tables left long ago, as others are bet at: as many as anybody goes between. Never one with a bet of mine on a round that hasn't been looked at.)
        if self.my_seeds.len() > 24 {
            self.my_seeds.retain(|k, m| *k == (at, table) || !m.waiting.is_empty() || !m.bets.is_empty());
        }
        my_seeds(&mut self.my_seeds, at, table).sent(round, nth, seed, empty);
    }

    /// The connection's gone. The tables stay as they were till it's back (`rewatch_poker` follows them again), but a server that comes back may have been
    /// started again: what it showed for its rounds to come is held against nobody (`Commits::before`), and there's no knowing what's become of my bets.
    pub fn line_went(&mut self) {
        self.my_seeds.values_mut().for_each(MySeeds::cut_off);
        for commits in [self.bj.as_mut().map(|t| &mut t.commits), self.craps.as_mut().map(|t| &mut t.commits), self.bac.as_mut().map(|t| &mut t.commits), self.rl.as_mut().map(|t| &mut t.commits), self.dom.as_mut().map(|t| &mut t.commits)].into_iter().flatten() {
            commits.line_went();
        }
    }

    /// What the house said of it.
    pub fn bet_answered(&mut self, at: SeedAt, table: u64, nth: u64, said: Said, now: Instant) {
        my_seeds(&mut self.my_seeds, at, table).answered(nth, said);
        self.settle_rounds(now);
    }

    /// Counts the rounds that waited for the house's answers and don't have to anymore, or says what's wrong with them.
    fn settle_rounds(&mut self, now: Instant) {
        for ((at, table), mine) in &mut self.my_seeds {
            for (round, comes) in mine.settle(now) {
                match comes {
                    Comes::Fair => {
                        self.casino.checked += 1;
                        let fair = match at {
                            SeedAt::Blackjack => self.bj.as_mut().filter(|b| b.view.id == *table).map(|b| &mut b.fair),
                            SeedAt::Craps => self.craps.as_mut().filter(|c| c.view.id == *table).map(|c| &mut c.fair),
                            SeedAt::Baccarat => self.bac.as_mut().filter(|b| b.view.id == *table).map(|b| &mut b.fair),
                            SeedAt::Roulette => self.rl.as_mut().filter(|r| r.view.id == *table).map(|r| &mut r.fair),
                            SeedAt::Domino => self.dom.as_mut().filter(|d| d.view.id == *table).map(|d| &mut d.fair),
                        };
                        if let Some(fair) = fair {
                            *fair += 1;
                        }
                    }
                    Comes::Without => {
                        let (table, what) = at.words();
                        self.casino.problems.push(format!("{table}: {what} {round}: my Pyr's seed wasn't used"));
                    }
                    Comes::Unknown | Comes::Later => {}
                }
            }
        }
    }

    /// The store's answer to what I asked for there: how it stands now, and what was opened, looked over by what was asked.
    pub fn store_answered(&mut self, mut view: pyr_poker::store::StoreView, asked: &pyr_poker::store::Asked) {
        self.error = None;
        if let Some(it) = view.opened.take() {
            let fair = it.check(asked);
            self.store_opened.push(StoreOpened { it, fair });
            let more = self.store_opened.len().saturating_sub(ANSWERS);
            self.store_opened.drain(..more);
        }
        self.store = Some(std::sync::Arc::new(view));
    }

    /// Nothing came of a click there, and why.
    pub fn store_refused(&mut self, once: u64, why: &str) {
        self.store_no.push(once);
        let more = self.store_no.len().saturating_sub(ANSWERS);
        self.store_no.drain(..more);
        if !why.is_empty() {
            self.error = Some(why.into());
        }
    }

    /// Forgets the tables (the connection dropped: the server stood us up).
    pub fn disconnected(&mut self) {
        self.line_went();
        self.tables.clear();
        self.held.clear();
        self.bj = None;
        self.craps = None;
        self.bac = None;
        self.rl = None;
        self.dom = None;
    }

    /// A dominó table as it is now. A hand just over is played again here from its seeds (the
    /// house's, shown only now, against the fingerprint it showed before the deal; and mine,
    /// which has to be among them if I was in it), and my hand counted in my statistics.
    fn dom_view(&mut self, view: pyr_poker::net::DomView, now: Instant) {
        use pyr_poker::net::DomStage;
        let mut anew = false;
        let d = match self.dom.as_mut() {
            Some(d) if d.view.id == view.id => {
                d.view = view;
                d.at = now;
                d
            }
            _ => {
                anew = true;
                self.dom.insert(SharedLive::new(view, now))
            }
        };
        let seeds = my_seeds(&mut self.my_seeds, SeedAt::Domino, d.view.id);
        // (Before the deal, the fingerprint shown is the coming hand's.)
        if !matches!(d.view.stage, DomStage::Playing) {
            d.commits.show(d.view.round_no, d.view.commit);
        }
        // (Its hand over and still on the table, the number's still that hand's: my seed's looked for in it yet.)
        if d.view.my_seat.is_none() && matches!(d.view.stage, DomStage::Waiting | DomStage::Gathering) {
            seeds.stood_up(d.view.round_no);
        }
        let Some(last) = d.view.last.clone().filter(|l| l.round != d.checked) else { return };
        d.checked = last.round;
        if !seeds.is_new(last.round, last.commit) {
            return;
        }
        let ante = d.view.ante;
        // (In a seat there and not in the hand: "Deal me in" was for the next one.)
        if d.view.my_seat.is_some_and(|seat| !last.seats.contains(&seat)) && !seeds.in_it(last.round, &last.seeds) {
            seeds.not_in(last.round);
        }
        let print = d.commits.of(last.round, &last.commit);
        let result = pyr_poker::domroom::check(&last, ante).and_then(|pay| match print {
            Print::Another => Err(format!("hand {}: the house showed a different fingerprint before the deal", last.round)),
            _ => Ok(pay),
        });
        match result {
            Ok(pay) => {
                let counted = anew && seeds.all_by(last.round, self.numbers_by);
                if seeds.shown(last.round, &last.seeds, now) == Comes::Fair && print == Print::Same {
                    d.fair += 1;
                    self.casino.checked += 1;
                }
                // My hand, in my statistics as the server counts it (if I've stood up since, too).
                if !counted
                    && let Some(seat) = seeds.seat_in(last.round, &last.seeds)
                    && last.seats.contains(&seat)
                {
                    let share = pay.paid.iter().find(|(s, _)| *s == seat).map(|(_, c)| *c).unwrap_or(0);
                    let (capicua, chiva) = match &last.over {
                        pyr_poker::casino::domino::Over::Domino { capicua, chiva, .. } => (*capicua, *chiva),
                        _ => (false, false),
                    };
                    let o = pyr_poker::casino::Outcome::Domino(pyr_poker::casino::domino::Outcome {
                        kind: last.kind,
                        ante,
                        mult: pay.mult,
                        how: pyr_poker::domroom::how(&last.over).to_string(),
                        won: share > 0,
                        wagered: ante * pay.mult as u64,
                        paid: share,
                        capicua,
                        chiva,
                        bonus_pct: pay.bonus_pct,
                    });
                    pyr_poker::progress::count_casino(self.casino.stats.entry(o.stats_key()).or_default(), &o);
                }
            }
            Err(e) => self.casino.problems.push(format!("Dominó table: {e}")),
        }
        d.commits.tidy(last.round);
        seeds.tidy(last.round);
    }
}

/// My seeds at a table. (By itself, for whoever has hold of the table already.)
fn my_seeds(all: &mut BTreeMap<(SeedAt, u64), MySeeds>, at: SeedAt, table: u64) -> &mut MySeeds {
    all.entry((at, table)).or_default()
}

/// Whether the betting's over with a hand still to finish: two or more still in it, and fewer
/// than two of them able to bet (the rest all in). The board then just comes.
fn runout(v: &TableView) -> bool {
    let live = v.seats.iter().flatten().filter(|s| s.in_hand && !s.folded);
    let (mut n, mut can) = (0, 0);
    for s in live {
        n += 1;
        if !s.all_in {
            can += 1;
        }
    }
    n >= 2 && can < 2
}

/// Keeps the table's view up to date from an event (the server's snapshots come at the start
/// and end of a hand and when people sit or stand; in between, events move it along).
fn apply_event(t: &mut TableLive, hand: u64, e: &Event) {
    let v = &mut t.view;
    match e {
        Event::HandStarted { button, seats, .. } => {
            v.button = Some(*button);
            v.board.clear();
            v.pot = 0;
            for (i, s) in v.seats.iter_mut().enumerate() {
                if let Some(s) = s {
                    s.in_hand = seats.contains(&i);
                    s.folded = false;
                    s.all_in = false;
                    s.bet = 0;
                    s.cards.clear();
                }
            }
            t.ended_at = None;
        }
        Event::Posted { seat, amount, .. } => {
            if let Some(Some(s)) = v.seats.get_mut(*seat) {
                s.bet += amount;
                s.stack = s.stack.saturating_sub(*amount);
                if s.stack == 0 {
                    s.all_in = true;
                }
            }
            v.pot += amount;
        }
        Event::Dealt { seat, cards } => {
            if let Some(Some(s)) = v.seats.get_mut(*seat) {
                s.cards = cards.clone();
            }
            if let Some(c) = t.checks.get_mut(&hand) {
                c.my_cards = cards.clone();
                c.per_seat = cards.len();
            }
        }
        Event::DealtFaceDown { seats, count } => {
            if let Some(c) = t.checks.get_mut(&hand) {
                c.dealt_order = seats.clone();
                c.per_seat = *count;
            }
        }
        Event::Acted { seat, action, amount, stack } => {
            if let Some(Some(s)) = v.seats.get_mut(*seat) {
                s.bet += amount;
                s.stack = *stack;
                if matches!(action, pyr_poker::game::Action::Fold) {
                    s.folded = true;
                }
                if *stack == 0 && *amount > 0 {
                    s.all_in = true;
                }
            }
            v.pot += amount;
            if v.to_act == Some(*seat) {
                v.to_act = None;
                v.legal = None;
            }
            t.clock = None;
        }
        Event::Returned { seat, amount } => {
            if let Some(Some(s)) = v.seats.get_mut(*seat) {
                s.stack += amount;
                s.bet = s.bet.saturating_sub(*amount);
            }
            v.pot = v.pot.saturating_sub(*amount);
        }
        Event::Street { street, board, .. } => {
            v.street = Some(*street);
            v.board = board.clone();
            for s in v.seats.iter_mut().flatten() {
                s.bet = 0;
            }
        }
        Event::Turn { seat, legal } => {
            v.to_act = Some(*seat);
            // (Nothing to choose once a Bomb Pot's gone off: everyone's all in.)
            v.legal = (v.my_seat == Some(*seat) && !v.bomb).then_some(*legal);
        }
        Event::Shown { seat, cards, .. } => {
            if let Some(Some(s)) = v.seats.get_mut(*seat) {
                s.cards = cards.clone();
            }
        }
        Event::Mucked { .. } => {}
        Event::Won { seats, amounts, .. } => {
            for (s, a) in seats.iter().zip(amounts) {
                if let Some(Some(x)) = v.seats.get_mut(*s) {
                    x.stack += a;
                }
            }
        }
        Event::HandEnded { stacks, .. } => {
            for (seat, stack) in stacks {
                if let Some(Some(s)) = v.seats.get_mut(*seat) {
                    s.stack = *stack;
                    s.bet = 0;
                }
            }
            v.to_act = None;
            v.legal = None;
            v.pot = 0;
            t.clock = None;
            t.ended_at = Some(Instant::now());
        }
    }
}

/// How the shuffles of the last hands at a table checked out: (fair, problems).
/// What's in a prize box (or a gift): "25,000 chips and the Inferno card back".
pub fn prize_words(p: &PrizeView) -> String {
    let chips = if p.chips > 0 {
        let s = p.chips.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        Some(format!("{out} chips"))
    } else {
        None
    };
    let look = p.item.as_deref().and_then(pyr_poker::progress::cosmetic).map(|c| {
        let kind = match c.kind {
            pyr_poker::progress::Kind::CardBack => "card back",
            pyr_poker::progress::Kind::Felt => "table",
            pyr_poker::progress::Kind::Chips => "chips",
            pyr_poker::progress::Kind::Frame => "picture frame",
            pyr_poker::progress::Kind::Fire => "fire",
            pyr_poker::progress::Kind::Light => "winner's light",
            pyr_poker::progress::Kind::Deck => "deck",
        };
        format!("the {} {kind}", c.name)
    });
    match (chips, look) {
        (Some(c), Some(l)) => format!("{c} and {l}"),
        (Some(c), None) => c,
        (None, Some(l)) => l,
        (None, None) => "nothing".into(),
    }
}

pub fn checks_summary(t: &TableLive) -> (usize, Vec<(u64, String)>) {
    let fair = t.fair_total as usize;
    let problems = t.checks.iter().filter_map(|(h, c)| if let Check::Problem(p) = &c.check { Some((*h, p.clone())) } else { None }).collect();
    (fair, problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::fair::Stream;
    use pyr_poker::game::Rules;
    use pyr_poker::net::BuyIn;
    use pyr_poker::room::{Look, Rcpt, Room};

    /// A room as the server runs it, and this Pyr following along as "alice": every hand's
    /// shuffle checks out, her seed included.
    /// Something happening at a table is told from the lists that are asked for all the time.
    #[test]
    fn whats_going_on_is_told_from_how_things_stand() {
        let (mut p, now) = (PokerState::default(), Instant::now());
        for list in [ToApp::BjTables { tables: vec![] }, ToApp::RlTables { tables: vec![] }, ToApp::Tourneys { list: vec![] }, ToApp::Leaderboard { rows: vec![] }] {
            p.apply(list, now);
        }
        assert_eq!(p.heard, 0);
        p.apply(ToApp::GameEmote { game: pyr_poker::net::TableGame::Blackjack, table: 1, seat: 0, emote: "gg".into() }, now);
        p.apply(ToApp::Closed { table: 1 }, now);
        assert_eq!(p.heard, 2);
    }

    /// What I open in the store is opened again here, by what I was shown when I asked for it: it's fair when it's that, and comes of the seed whose fingerprint I
    /// had and my own. Two pages' answers are both kept; and how the store stands, told by the way, is no answer to anything.
    #[test]
    fn what_i_open_is_opened_again_here() {
        use pyr_poker::store::{self, Asked, Good, Opened, Price, StoreView};
        let (house, mine) = (fair::seed_from(1), fair::seed_from(2));
        let shown = StoreView { prices: vec![("chest1".into(), Price::Lux(300))], commit: fair::commit(&house), purse: store::Purse { opened: 4, first: true, ..Default::default() }, ..Default::default() };
        let of = Good::from_id("chest1").unwrap();
        let asked = |once: u64| Asked::of(of, &shown, once, mine).unwrap();
        let it = |once: u64, nth: u64| Opened { what: "chest1".into(), once, nth, first: false, things: store::open(of.opened().unwrap(), store::seed(&house, &mine, nth)), house, mine };
        let after = |o: Opened| StoreView { commit: [9; 32], opened: Some(o), ..shown.clone() };
        let mut ps = PokerState::default();
        ps.apply(ToApp::Store { view: after(it(6, 4)) }, Instant::now());
        assert!(ps.store_opened.is_empty() && ps.store.as_ref().unwrap().opened.is_none());
        ps.store_answered(after(it(7, 4)), &asked(7));
        ps.store_answered(after(it(8, 4)), &asked(8));
        assert_eq!(ps.store_opened.iter().map(|o| (o.it.once, o.fair.clone())).collect::<Vec<_>>(), [(7, Ok(())), (8, Ok(()))]);
        // (And the next one's fingerprint is the one that's kept, what was opened not with it.)
        assert_eq!((ps.store.as_ref().unwrap().commit, ps.store.as_ref().unwrap().opened.is_none()), ([9; 32], true));
        // Another than was asked for, another place in the row, another seed than the one I was shown the fingerprint of, somebody else's.
        for (o, a) in [
            (Opened { what: "chest0".into(), ..it(9, 4) }, asked(9)),
            (it(9, 5), asked(9)),
            (it(9, 4), Asked { commit: [3; 32], ..asked(9) }),
            (it(9, 4), Asked { mine: fair::seed_from(3), ..asked(9) }),
        ] {
            ps.store_answered(after(o), &a);
            assert!(ps.store_opened.last().unwrap().fair.is_err(), "{a:?}");
        }
        for once in 0..40 {
            ps.store_answered(after(it(once, 4)), &asked(once));
            ps.store_refused(once, "the price has changed");
        }
        assert_eq!((ps.store_opened.len(), ps.store_no.len(), ps.store_no.last(), ps.error.is_some()), (ANSWERS, ANSWERS, Some(&39), true));
    }

    /// Whoever takes a bot's seat isn't who won the hand there, and didn't say what was said there: that's theirs who sat there, till the next hand's dealt.
    #[test]
    fn a_seats_past_is_whoevers_it_was() {
        let mut room = Room::new(1, "T", "alice", Rules::holdem(5, 10, 3), BuyIn::default()).unwrap();
        let mut rng = Stream::new(fair::seed_from(4));
        let mut ps = PokerState::default();
        let t0 = Instant::now();
        ps.apply(room.watch("alice"), t0);
        let deliver = |out: pyr_poker::room::Output, ps: &mut PokerState, now: u64| {
            for (_, m) in out.msgs.into_iter().filter(|(to, _)| *to == Rcpt::All || *to == Rcpt::User("alice".into())) {
                ps.apply(m, t0 + Duration::from_millis(now));
            }
        };
        for seat in 0..3 {
            let out = room.add_bot(seat, pyr_poker::bots::Level::Regular, None, 0, &mut rng).unwrap();
            deliver(out, &mut ps, 0);
        }
        // Till one of them's won a hand.
        let mut now = 0;
        let won = loop {
            let out = room.tick(now, &mut rng);
            deliver(out, &mut ps, now);
            ps.pump(t0 + Duration::from_millis(now));
            let t = ps.table(1).unwrap();
            assert!((0..3).all(|i| t.theirs(i)), "nobody's moved");
            if t.ended_at.is_some()
                && let Some(s) = t.events.iter().find_map(|(_, e)| if let Event::Won { seats, .. } = e { seats.first().copied() } else { None })
            {
                break s;
            }
            now += 250;
            assert!(now < 600_000);
        };
        let said = |seat: usize| ToApp::Say { table: 1, seat, text: "Free chips!".into() };
        let other = (won + 1) % 3;
        ps.apply(said(won), t0 + Duration::from_millis(now));
        ps.apply(said(other), t0 + Duration::from_millis(now));
        let out = room.sit("alice", "Alice", won, 1000, Look::default(), now).unwrap();
        deliver(out, &mut ps, now);
        let t = ps.table(1).unwrap();
        assert_eq!(t.view.seats[won].as_ref().unwrap().player, "alice");
        assert!(!t.theirs(won) && t.theirs(other), "the hand's the one who got up's");
        assert_eq!(t.says.iter().map(|w| w.0).collect::<Vec<_>>(), [other]);
        assert_ne!(t.dealt[won].as_ref().unwrap().player, "alice");
        // The next one's hers.
        let hand = t.view.hand;
        while ps.table(1).unwrap().view.hand == hand {
            now += 250;
            let out = room.tick(now, &mut rng);
            deliver(out, &mut ps, now);
            assert!(now < 900_000);
        }
        assert!(ps.table(1).unwrap().theirs(won));
    }

    /// Told once each, whatever comes between their being read and being let go of, and afresh when the server's been connected to again.
    #[test]
    fn everything_is_told_once() {
        let (mut q, mut told) = (Telling::default(), 0u64);
        assert!(q.new_since(&mut told).is_empty());
        q.tell(1);
        assert_eq!(q.new_since(&mut told), [1]);
        assert!(q.new_since(&mut told).is_empty(), "the next frame, before it's let go of");
        // One more comes before the first's let go of.
        let upto = told;
        q.tell(2);
        q.take(upto);
        assert_eq!(q.new_since(&mut told), [2]);
        q.take(told);
        q.take(told);
        q.tell(3);
        q.tell(4);
        assert_eq!(q.new_since(&mut told), [3, 4]);
        // A new connection: a count of its own.
        let mut q = Telling::default();
        q.tell(5);
        assert_eq!(q.new_since(&mut told), [5]);
    }

    #[test]
    fn every_shuffle_checks_out_from_the_players_side() {
        let mut room = Room::new(1, "T", "alice", Rules::holdem(5, 10, 3), BuyIn::default()).unwrap();
        let mut rng = Stream::new(fair::seed_from(1));
        let mut ps = PokerState::default();
        let t0 = Instant::now();
        let at = move |now: u64| t0 + Duration::from_millis(now);
        let snap = room.watch("alice");
        ps.apply(snap, t0);
        let deliver = |out: pyr_poker::room::Output, ps: &mut PokerState, room: &mut Room, now: u64| {
            for (to, m) in out.msgs {
                if to == Rcpt::All || to == Rcpt::User("alice".into()) {
                    if let Some(s) = ps.apply(m, at(now)) {
                        room.seed("alice", s.hand, s.seed);
                    }
                }
            }
        };
        let out = room.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
        deliver(out, &mut ps, &mut room, 0);
        let out = room.add_bot(1, pyr_poker::bots::Level::Regular, None, 0, &mut rng).unwrap();
        deliver(out, &mut ps, &mut room, 0);
        let mut now = 0;
        let mut runouts = 0;
        while now < 300_000 {
            let out = room.tick(now, &mut rng);
            deliver(out, &mut ps, &mut room, now);
            ps.pump(at(now));
            // What she sees matches the table, all the way through (stacks, bets, the pot),
            // once an all-in's board has been shown.
            if !ps.held.is_empty() {
                runouts += 1;
                now += 250;
                continue;
            }
            let mine = &ps.table(1).unwrap().view;
            let real = room.view(Some("alice"));
            let stacks = |v: &pyr_poker::net::TableView| v.seats.iter().map(|s| s.as_ref().map(|s| (s.stack, s.bet))).collect::<Vec<_>>();
            assert_eq!(stacks(mine), stacks(&real), "hand {:?} at {now}", real.hand);
            if let Some(l) = ps.table(1).and_then(|t| t.view.legal) {
                let hand = ps.table(1).unwrap().view.hand.unwrap();
                let a = if l.can_check { pyr_poker::game::Action::Check } else { pyr_poker::game::Action::Call };
                if let Ok(out) = room.act("alice", hand, a, now) {
                    deliver(out, &mut ps, &mut room, now);
                }
            }
            now += 250;
        }
        eprintln!("{runouts} steps with an all-in's board still being shown");
        let t = ps.table(1).unwrap();
        let (fair, problems) = checks_summary(t);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(fair > 10, "{fair} hands checked");
        // Her seed went into each one.
        assert!(t.checks.values().filter(|c| c.check == Check::Fair).all(|c| c.my_seed.is_some()));
        // The table's view kept up: chips at the table add up.
        let total: u64 = t.view.seats.iter().flatten().map(|s| s.stack).sum::<u64>() + t.view.pot;
        assert_eq!(total, 1000 + 2000, "{:?}", t.view);
    }

    /// A bet put down at a craps table, then standing up before the dice fly: the roll goes
    /// without my seed (it went with my seat), and that isn't a round that didn't check out
    /// (0.13.28 said "my Pyr's seed wasn't used"). Sitting through the roll, my seed has to be
    /// in it.
    #[test]
    fn a_seed_that_left_with_my_seat_is_no_problem() {
        use pyr_poker::casino::craps::Bets;
        use pyr_poker::crapsroom::CrapsRoom;
        struct Rng(pyr_poker::fair::Stream);
        impl pyr_poker::room::Random for Rng {
            fn seed(&mut self) -> [u8; 32] {
                let mut s = [0u8; 32];
                for b in &mut s {
                    *b = self.0.below(256) as u8;
                }
                s
            }
            fn below(&mut self, n: u32) -> u32 {
                self.0.below(n)
            }
        }
        let mut rng = Rng(pyr_poker::fair::Stream::new(pyr_poker::fair::seed_from(3)));
        let mut t = CrapsRoom::new(1, "Test", 10, 1_000, 0, &mut rng);
        let mut ps = PokerState::default();
        let t0 = Instant::now();
        t.sit("alice", "Alice", Default::default(), 0, 0).unwrap();
        t.sit("bob", "Bob", Default::default(), 1, 0).unwrap();
        let mut now = 0u64;
        // Roll 1: Alice bets (her seed's noted, as when the table takes her bets), then stands
        // up; Bob bets and the dice go.
        let roll = t.roll_no();
        ps.craps_view(t.view(Some("alice"), now), t0);
        t.place("alice", Bets { field: 10, ..Default::default() }, [7; 32], false, now).unwrap();
        ps.bet_sent(SeedAt::Craps, 1, roll, 1, [7; 32], false);
        ps.bet_answered(SeedAt::Craps, 1, 1, Said::Taken, t0);
        ps.craps_view(t.view(Some("alice"), now), t0);
        t.leave("alice", now);
        ps.craps_view(t.view(Some("alice"), now), t0);
        t.place("bob", Bets { field: 10, ..Default::default() }, [8; 32], true, now).unwrap();
        while t.roll_no() == roll {
            now += 250;
            t.tick(now, &mut rng);
        }
        ps.craps_view(t.view(Some("alice"), now), t0);
        assert_eq!(ps.casino.problems, Vec::<String>::new());
        assert_eq!(ps.casino.checked, 0, "neither right nor wrong: the house said she wasn't sitting there");
        // Roll 2: she sits again and bets; a roll shown without her seed is a problem.
        t.sit("alice", "Alice", Default::default(), 0, now).unwrap();
        let roll = t.roll_no();
        while !matches!(t.view(None, now).stage, pyr_poker::net::CrapsStage::Betting | pyr_poker::net::CrapsStage::Waiting) {
            now += 250;
            t.tick(now, &mut rng);
        }
        t.place("alice", Bets { field: 10, ..Default::default() }, [9; 32], true, now).unwrap();
        ps.bet_sent(SeedAt::Craps, 1, roll, 2, [9; 32], false);
        ps.bet_answered(SeedAt::Craps, 1, 2, Said::Taken, t0);
        ps.craps_view(t.view(Some("alice"), now), t0);
        t.place("bob", Bets { field: 10, ..Default::default() }, [8; 32], true, now).unwrap();
        while t.roll_no() == roll {
            now += 250;
            t.tick(now, &mut rng);
        }
        let shown = t.view(Some("alice"), now);
        ps.craps_view(shown.clone(), t0);
        assert_eq!(ps.casino.problems, Vec::<String>::new(), "her seed was in it");
        assert_eq!(ps.casino.checked, 1);
        // (The same roll, to a Pyr whose seed for it was another: it wasn't used.)
        let mut other = PokerState::default();
        other.bet_sent(SeedAt::Craps, 1, roll, 1, [5; 32], false);
        other.bet_answered(SeedAt::Craps, 1, 1, Said::Taken, t0);
        other.craps_view(shown.clone(), t0);
        assert_eq!((other.casino.problems.len(), other.casino.checked), (0, 0), "a later bet may still be on its way to being noted");
        assert_eq!(other.next_due(), Some(t0 + SEEDS_NOTED), "and it's looked at again when they've had their time");
        other.pump(t0 + SEEDS_NOTED);
        assert_eq!(other.casino.problems, [format!("Craps table: roll {roll}: my Pyr's seed wasn't used")]);
        other.craps_view(shown, t0 + SEEDS_NOTED * 2);
        other.pump(t0 + SEEDS_NOTED * 3);
        assert_eq!((other.casino.problems.len(), other.casino.checked, other.next_due()), (1, 0, None), "once");
        // ("I'm ready" with nothing down, too many times: the house stands her up before it rolls, and an older one leaves her seed out with her. That's no
        // round to doubt.)
        let mut idle = PokerState::default();
        idle.bet_sent(SeedAt::Craps, 1, roll, 1, [5; 32], true);
        idle.bet_answered(SeedAt::Craps, 1, 1, Said::Taken, t0);
        idle.craps_view(t.view(Some("alice"), now), t0);
        idle.pump(t0 + ANSWERS_COME);
        assert_eq!((idle.casino.problems.len(), idle.casino.checked), (0, 0));
    }

    /// A spin with `last` of my bets' seeds in it, at the roulette table 7: its number, as the table was before it, and as the house shows it.
    fn spun(last: u8) -> (u64, pyr_poker::net::RlView, pyr_poker::net::RlView) {
        use pyr_poker::casino::roulette::{Chip, Spot};
        struct Rng(pyr_poker::fair::Stream);
        impl pyr_poker::room::Random for Rng {
            fn seed(&mut self) -> [u8; 32] {
                let mut s = [0u8; 32];
                for b in &mut s {
                    *b = self.0.below(256) as u8;
                }
                s
            }
            fn below(&mut self, n: u32) -> u32 {
                self.0.below(n)
            }
        }
        let mut rng = Rng(pyr_poker::fair::Stream::new(pyr_poker::fair::seed_from(11)));
        let mut t = pyr_poker::rlroom::RlRoom::new(7, "Test", 10, 1_000, 0, &mut rng);
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        t.sit("bo", "Bo", Default::default(), 1, 0).unwrap();
        let spin = t.spin_no();
        let red = |n: u8| vec![Chip { spot: Spot::Red, chips: 10 * n as u64 }];
        t.place("bo", red(1), [200; 32], true, 0).unwrap();
        for n in 1..=last {
            t.place("me", red(n), [n; 32], n == last, 0).unwrap();
        }
        let before = t.view(Some("me"), 0);
        let mut now = 0;
        while t.spin_no() == spin {
            now += 250;
            t.tick(now, &mut rng);
        }
        (spin, before, t.view(Some("me"), now))
    }

    /// What's come of a Pyr's checks: how many rounds checked out, and what's wrong with the rest.
    fn comes_to(p: PokerState) -> (u64, Vec<String>) {
        (p.casino.checked, p.casino.problems)
    }

    /// Chips put down one after another at roulette, each bet with a seed of its own: the spin's fair whatever order
    /// their answers are noted in, the last of them after the spin's been shown even. (Five chips in a second said
    /// "my Pyr's seed wasn't used", Dec 25.)
    #[test]
    fn chips_put_down_fast_are_no_reason_to_doubt_a_spin() {
        let t0 = Instant::now();
        let (spin, before, shown) = spun(5);
        let at = |noted: &[u64], late: &[u64]| {
            let mut p = PokerState::default();
            p.rl_view(before.clone(), t0);
            for n in 1..=5 {
                p.bet_sent(SeedAt::Roulette, 7, spin, n, [n as u8; 32], false);
            }
            for n in noted {
                p.bet_answered(SeedAt::Roulette, 7, *n, Said::Taken, t0);
            }
            p.rl_view(shown.clone(), t0);
            for n in late {
                assert_eq!(p.casino.checked, 0, "counted with an answer still to come");
                p.bet_answered(SeedAt::Roulette, 7, *n, Said::Taken, t0);
            }
            assert_eq!(p.rl.as_ref().unwrap().fair, 1);
            comes_to(p)
        };
        for (noted, late) in [(&[1, 2, 3, 4, 5][..], &[][..]), (&[1, 2, 3, 5, 4], &[]), (&[5, 3, 1, 4, 2], &[]), (&[1, 2, 3, 4], &[5]), (&[2, 1], &[5, 4, 3]), (&[], &[1, 2, 3, 4, 5]), (&[5], &[3, 1, 4, 2])] {
            assert_eq!(at(noted, late), (1, vec![]), "{noted:?}, and then {late:?}");
        }
    }

    /// What a house does wrong is found, whatever order it says things in: it spun with an older seed than that of my last bet, or with none of mine, and says
    /// it took that bet before it shows the spin, after it, or never. (An outside reader, Dec 25: a seed was only noted with the house's answer, so
    /// the house said when I had one.)
    #[test]
    fn a_house_that_picks_its_seed_is_found_out() {
        let t0 = Instant::now();
        // (The spin has the fifth's in it. `sent`: my bets; `before` and `after`: what's said of them before it's shown, and after.)
        let at = |sent: &[u64], before: &[(u64, Said)], after: &[(u64, Said)]| {
            let (spin, was, shown) = spun(5);
            let mut p = PokerState::default();
            p.rl_view(was, t0);
            for n in sent {
                p.bet_sent(SeedAt::Roulette, 7, spin, *n, [*n as u8; 32], false);
            }
            for (n, said) in before {
                p.bet_answered(SeedAt::Roulette, 7, *n, *said, t0);
            }
            p.rl_view(shown.clone(), t0);
            for (n, said) in after {
                p.bet_answered(SeedAt::Roulette, 7, *n, *said, t0);
            }
            // (All of them answered, three seconds are enough; one that isn't is waited for as long as a line can stall.)
            let all = sent.iter().all(|n| before.iter().chain(after).any(|a| a.0 == *n));
            p.pump(t0 + SEEDS_NOTED);
            assert!(all || p.casino.problems.is_empty(), "with a word still to come: {:?}", p.casino.problems);
            assert!(!all || p.next_due().is_none());
            p.pump(t0 + ANSWERS_COME);
            assert!(p.next_due().is_none());
            // (Shown again, as the table's opened again: it's the same spin.)
            p.rl = None;
            p.rl_view(shown, t0 + ANSWERS_COME);
            let problems = p.casino.problems.iter().map(|w| w.replace(&format!("Roulette table: spin {spin}: "), "")).collect();
            (p.casino.checked, problems)
        };
        let (took, refused) = (|n: u64| (n, Said::Taken), |n: u64| (n, Said::Refused));
        let fair = (1, Vec::<String>::new());
        let wrong = (0, vec!["my Pyr's seed wasn't used".to_string()]);
        let five: Vec<_> = (1..=5).map(took).collect();
        let six: Vec<_> = (1..=6).map(took).collect();
        // A sixth it says it took, the spin made with the fifth's: all said before; the last two after; every one after; and never.
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &six, &[]), wrong);
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &six[..4], &six[4..]), wrong);
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &[], &six), wrong);
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &five, &[]), wrong);
        // (One it refused, as it's bound to when the ball's away already: the fifth is my last.)
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &five, &[refused(6)]), fair);
        assert_eq!(at(&[1, 2, 3, 4, 5, 6], &[refused(6)], &five), fair);
        // None of mine in it: my one bet, taken before, after, or not a word of it.
        assert_eq!(at(&[9], &[took(9)], &[]), wrong);
        assert_eq!(at(&[9], &[], &[took(9)]), wrong);
        assert_eq!(at(&[9], &[], &[]), wrong);
        assert_eq!(at(&[9], &[], &[refused(9)]), fair);
        // The fifth's in it, and then it says it hadn't taken that: the fourth was my last.
        assert_eq!(at(&[4, 5], &[took(4)], &[refused(5)]), wrong);
        // With my last bet's in it, a word that never comes is no matter.
        assert_eq!(at(&[4, 5], &[], &[]), fair);
        // No bet of mine: there's nothing to look for.
        assert_eq!(at(&[], &[], &[]), fair);
    }

    /// A round that's waiting isn't let off because I leave its table, or the connection goes: it's said all the same. And one whose answers went with the
    /// connection, or that came after it (the house stands me up then, and my seed goes with my seat), is neither right nor wrong.
    #[test]
    fn a_round_that_waits_is_seen_to_wherever_i_am() {
        let t0 = Instant::now();
        let (spin, before, shown) = spun(5);
        let start = |bets: &[u64], said: Said| {
            let mut p = PokerState::default();
            p.rl_view(before.clone(), t0);
            for n in bets {
                p.bet_sent(SeedAt::Roulette, 7, spin, *n, [*n as u8; 32], false);
                p.bet_answered(SeedAt::Roulette, 7, *n, said, t0);
            }
            p
        };
        let wrong = vec![format!("Roulette table: spin {spin}: my Pyr's seed wasn't used")];
        // Left, and the table opened again.
        let mut p = start(&[9], Said::Taken);
        p.rl_view(shown.clone(), t0);
        p.rl = None;
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, wrong.clone()));
        // The connection goes as it waits.
        let mut p = start(&[9], Said::Taken);
        p.rl_view(shown.clone(), t0);
        p.disconnected();
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, wrong));
        // It goes with my last bet not answered, or before the spin.
        let mut p = start(&[9], Said::Nothing);
        p.rl_view(shown.clone(), t0);
        p.disconnected();
        p.bet_answered(SeedAt::Roulette, 7, 9, Said::Unknown, t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, vec![]));
        let mut p = start(&[9], Said::Taken);
        p.disconnected();
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, vec![]));
        // (With my last bet's seed in it, it's fair whatever wasn't said.)
        let mut p = start(&[4, 5], Said::Nothing);
        p.disconnected();
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (1, vec![]));
        // Up again before the answer to my bet's been noted: the seed goes with my seat, and the answer brings nothing back. The spin's neither right nor wrong
        // (a house could say I'd stood up for a moment, and make it without my seed).
        let mut p = PokerState::default();
        p.rl_view(before.clone(), t0);
        p.bet_sent(SeedAt::Roulette, 7, spin, 9, [9; 32], false);
        p.rl_view(pyr_poker::net::RlView { my_seat: None, ..before.clone() }, t0);
        p.bet_answered(SeedAt::Roulette, 7, 9, Said::Taken, t0);
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, vec![]));
        // One I'd none in's counted once, however often its table's opened.
        let mut p = PokerState::default();
        for _ in 0..3 {
            p.rl_view(shown.clone(), t0);
            p.rl = None;
        }
        assert_eq!(comes_to(p), (1, vec![]));
    }

    /// A server that's started again (an update) counts its spins from one again, with seeds of its own for them: it isn't held to what it showed before, nor are
    /// my bets of before looked for in them, whether I'm still at the table, had left it, or was away for it all. ("30 rounds didn't check out", till Pyr was
    /// started again.) And a house that cuts the line to change its seed gets no "✓" for it.
    #[test]
    fn a_server_started_again_is_no_cheat() {
        use pyr_poker::casino::roulette::{Chip, Spot};
        use pyr_poker::rlroom::RlRoom;
        let t0 = Instant::now();
        let red = || vec![Chip { spot: Spot::Red, chips: 10 }];
        // So many spins at a table that's just been started, with "bo" in every one of them and "me" in those I'm told to be in.
        struct Rng(Stream);
        impl pyr_poker::room::Random for Rng {
            fn seed(&mut self) -> [u8; 32] {
                let mut s = [0u8; 32];
                for b in &mut s {
                    *b = self.0.below(256) as u8;
                }
                s
            }
            fn below(&mut self, n: u32) -> u32 {
                self.0.below(n)
            }
        }
        let evening = |p: &mut PokerState, seed: u64, spins: u64, mine: bool, watching: bool, nth: &mut u64| {
            let mut rng = Rng(Stream::new(fair::seed_from(seed)));
            let mut t = RlRoom::new(7, "Monte Carlo", 10, 1_000, 0, &mut rng);
            t.sit("bo", "Bo", Default::default(), 1, 0).unwrap();
            if mine {
                t.sit("me", "Me", Default::default(), 0, 0).unwrap();
            }
            let mut now = 0;
            for _ in 0..spins {
                let spin = t.spin_no();
                if watching {
                    p.rl_view(t.view(Some("me"), now), t0);
                }
                while t.place("bo", red(), [200; 32], true, now).is_err() {
                    now += 250;
                    t.tick(now, &mut rng);
                }
                if mine {
                    *nth += 1;
                    let seed = [*nth as u8; 32];
                    p.bet_sent(SeedAt::Roulette, 7, spin, *nth, seed, false);
                    t.place("me", red(), seed, true, now).unwrap();
                    p.bet_answered(SeedAt::Roulette, 7, *nth, Said::Taken, t0);
                }
                while t.spin_no() == spin {
                    now += 250;
                    t.tick(now, &mut rng);
                }
                if watching {
                    p.rl_view(t.view(Some("me"), now), t0);
                }
            }
            t.view(Some("me"), now)
        };
        let (mut p, mut nth) = (PokerState::default(), 0);
        evening(&mut p, 1, 6, true, true, &mut nth);
        assert_eq!((p.casino.checked, p.casino.problems.len()), (6, 0));
        // The server's updated, and I'm at the table all along.
        p.line_went();
        evening(&mut p, 2, 6, true, true, &mut nth);
        p.pump(t0 + ANSWERS_COME);
        assert_eq!((p.casino.checked, p.casino.problems.clone()), (12, vec![]), "and every one of its spins counts");
        // Again, and I'd left the table: four spins without me, and then I open it.
        p.rl = None;
        p.line_went();
        let shown = evening(&mut p, 3, 4, false, false, &mut nth);
        p.rl_view(shown, t0);
        p.pump(t0 + ANSWERS_COME);
        assert_eq!((p.casino.checked, p.casino.problems.clone()), (13, vec![]));
        // Again as my bet on the spin to come is down: five of that number are spun without me before I'm back.
        p.bet_sent(SeedAt::Roulette, 7, 5, 99, [99; 32], false);
        p.bet_answered(SeedAt::Roulette, 7, 99, Said::Taken, t0);
        p.line_went();
        let shown = evening(&mut p, 4, 5, false, false, &mut nth);
        p.rl_view(shown, t0);
        p.pump(t0 + ANSWERS_COME);
        assert_eq!((p.casino.checked, p.casino.problems.clone()), (13, vec![]), "neither right nor wrong");
        // A house that shows one fingerprint and spins from another is caught; and one that cuts the line between them has nothing for it.
        let (spin, before, shown) = spun(5);
        let swapped = pyr_poker::net::RlView { commit: [1; 32], ..before.clone() };
        let mut p = PokerState::default();
        p.rl_view(swapped.clone(), t0);
        p.rl_view(shown.clone(), t0);
        assert_eq!(comes_to(p), (0, vec![format!("Roulette table: spin {spin}: the house showed a different fingerprint before the ball went")]));
        for again in [false, true] {
            let mut p = PokerState::default();
            p.rl_view(swapped.clone(), t0);
            p.line_went();
            if again {
                p.rl_view(before.clone(), t0);
            }
            p.rl_view(shown.clone(), t0);
            assert_eq!(comes_to(p), (0, vec![]), "shown the other one after: {again}");
        }
    }

    /// "Deal me in" (and a bet at blackjack) says nothing of which round it's for: pressed as the others are dealt, it's for the next. The one it came too late for
    /// is none of mine, and the next has it.
    #[test]
    fn a_bet_that_came_too_late_is_the_next_rounds() {
        use pyr_poker::casino::domino::Kind;
        use pyr_poker::domroom::DomRoom;
        use pyr_poker::net::DomStage;
        let (mut rng, t0) = (Stream::new(fair::seed_from(8)), Instant::now());
        let mut t = DomRoom::new(3, "Test", Kind::Solo, 10, 0, &mut rng);
        let mut p = PokerState::default();
        t.sit("bo", "Bo", Default::default(), 1, 0).unwrap();
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        p.dom_view(t.view(Some("me"), 0), t0);
        let first = t.view(None, 0).round_no;
        t.ready("bo", 10, [2; 32], 0).unwrap();
        let mut now = 0;
        while t.view(None, now).stage != DomStage::Playing {
            now += 250;
            t.tick(now, &mut rng);
            assert!(now < 3_600_000);
        }
        // (On its way as they're dealt: for that hand, as I saw it.)
        p.bet_sent(SeedAt::Domino, 3, first, 1, [7; 32], false);
        p.dom_view(t.view(Some("me"), now), t0);
        while t.ready("me", 10, [7; 32], now).is_err() {
            now += 250;
            t.tick(now, &mut rng);
            p.dom_view(t.view(Some("me"), now), t0);
            assert!(now < 3_600_000);
        }
        p.bet_answered(SeedAt::Domino, 3, 1, Said::Taken, t0);
        p.pump(t0 + ANSWERS_COME);
        assert_eq!((p.casino.checked, p.casino.problems.clone(), p.casino.stats.len()), (1, vec![], 0), "a hand of theirs");
        while t.view(None, now).last.unwrap().round == first {
            now += 250;
            t.tick(now, &mut rng);
            p.dom_view(t.view(Some("me"), now), t0);
            assert!(now < 3_600_000);
        }
        p.pump(t0 + ANSWERS_COME);
        assert_eq!((p.casino.checked, p.casino.problems.clone()), (2, vec![]));
        assert_eq!(p.casino.stats.values().map(|s| s.rounds).sum::<u64>(), 1, "and one of mine");
        assert!(t.view(None, now).last.unwrap().seeds.iter().any(|s| s.1 == "07".repeat(32)));
    }

    /// Dominó: my seed's looked for in the hand I was in, though I've stood up since, and the hand's in my numbers; and so in the next one.
    #[test]
    fn a_domino_hands_seed_is_looked_for_after_i_stand_up() {
        use pyr_poker::casino::domino::Kind;
        use pyr_poker::domroom::DomRoom;
        use pyr_poker::net::DomStage;
        let mut rng = Stream::new(fair::seed_from(5));
        let t0 = Instant::now();
        let played = |rng: &mut Stream, mine: [u8; 32], up: bool| {
            let mut t = DomRoom::new(3, "Test", Kind::Solo, 10, 0, rng);
            let mut p = PokerState::default();
            t.sit("me", "Me", Default::default(), 0, 0).unwrap();
            p.dom_view(t.view(Some("me"), 0), t0);
            p.bet_sent(SeedAt::Domino, 3, t.view(None, 0).round_no, 1, mine, false);
            t.ready("me", 10, [1; 32], 0).unwrap();
            p.bet_answered(SeedAt::Domino, 3, 1, Said::Taken, t0);
            let mut now = 0;
            let mut stood = false;
            loop {
                now += 250;
                t.tick(now, rng);
                let v = t.view(Some("me"), now);
                if v.stage == DomStage::Playing && up && !stood {
                    stood = true;
                    t.leave("me", now);
                }
                let over = v.last.is_some();
                p.dom_view(v, t0);
                if over {
                    break;
                }
                assert!(now < 3_600_000);
            }
            p.pump(t0 + SEEDS_NOTED);
            (t, now, p)
        };
        // (Left as it was played, my own numbers asked for again since, and the table opened again: they have it already.)
        let (t, now, mut p) = played(&mut rng, [1; 32], false);
        let shown = t.view(Some("me"), now);
        let mine = |p: &PokerState| p.casino.stats.values().map(|s| s.rounds).sum::<u64>();
        for (told, counted) in [(false, 1), (true, 0)] {
            let mut p = PokerState::default();
            p.bet_sent(SeedAt::Domino, 3, shown.last.as_ref().unwrap().round, 1, [1; 32], false);
            p.bet_answered(SeedAt::Domino, 3, 1, Said::Taken, t0);
            p.numbers_by = u64::from(told);
            p.dom_view(shown.clone(), t0);
            assert_eq!((mine(&p), p.casino.problems.len()), (counted, 0), "{told}");
        }
        assert_eq!(mine(&p), 1);
        p.dom = None;
        p.dom_view(shown, t0);
        assert_eq!(mine(&p), 1, "and once is enough");
        for up in [false, true] {
            let (.., p) = played(&mut rng, [1; 32], up);
            assert_eq!((p.casino.checked, p.casino.problems.len()), (1, 0), "{up}");
            assert_eq!(p.casino.stats.values().map(|s| s.rounds).sum::<u64>(), 1, "stood up: {up}");
            let (.., p) = played(&mut rng, [2; 32], up);
            assert_eq!((p.casino.checked, p.casino.problems.len()), (0, 1), "{up}: {:?}", p.casino.problems);
        }
        // Dealt in again: the next hand has that one's in it.
        let (mut t, mut now, mut p) = played(&mut rng, [1; 32], false);
        let first = t.view(None, now).last.unwrap().round;
        while t.view(None, now).stage == DomStage::Settled {
            now += 250;
            t.tick(now, &mut rng);
        }
        assert_eq!(t.view(None, now).round_no, first + 1);
        t.ready("me", 10, [7; 32], now).unwrap();
        p.bet_sent(SeedAt::Domino, 3, first + 1, 2, [7; 32], false);
        p.bet_answered(SeedAt::Domino, 3, 2, Said::Taken, t0);
        while t.view(None, now).last.unwrap().round == first {
            now += 250;
            t.tick(now, &mut rng);
            p.dom_view(t.view(Some("me"), now), t0);
        }
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!((p.casino.checked, p.casino.problems.len()), (2, 0), "{:?}", p.casino.problems);
        assert_eq!(p.casino.stats.values().map(|s| s.rounds).sum::<u64>(), 2);
    }

    /// Everyone all in before the flop: their cards turn over, then the flop, the turn and the
    /// river come a moment apart, and only then the pot goes to whoever won it (with whatever
    /// came meanwhile, a bot's word say, after it). And whoever has more chips: what nobody called goes back with the pot, not before it.
    #[test]
    fn an_all_in_board_comes_a_street_at_a_time() {
        for stacks in [[1000, 1000], [1000, 640], [640, 1000]] {
            an_all_in_board(stacks);
        }
    }

    fn an_all_in_board(stacks: [u64; 2]) {
        use pyr_poker::room::{RUNOUT_FIRST_MS, RUNOUT_SHOW_MS, RUNOUT_STREET_MS, RUNOUT_WIN_MS};
        let mut room = Room::new(1, "T", "alice", Rules::holdem(5, 10, 3), BuyIn::default()).unwrap();
        let mut rng = Stream::new(fair::seed_from(3));
        let mut ps = PokerState::default();
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        ps.apply(room.watch("alice"), t0);
        let feed = |out: pyr_poker::room::Output, ps: &mut PokerState| {
            for (to, m) in out.msgs {
                if to == Rcpt::All || to == Rcpt::User("alice".into()) {
                    ps.apply(m, t0);
                }
            }
        };
        feed(room.sit("alice", "Alice", 0, stacks[0], Look::default(), 0).unwrap(), &mut ps);
        feed(room.sit("bob", "Bob", 1, stacks[1], Look::default(), 0).unwrap(), &mut ps);
        let mut now = 0;
        while room.table.hand.as_ref().and_then(|h| h.to_act).is_none() {
            feed(room.tick(now, &mut rng), &mut ps);
            now += 100;
        }
        let hand = room.table.hand.as_ref().unwrap().number;
        let first = room.table.hand.as_ref().unwrap().to_act.unwrap();
        let uid = |s: usize| if s == 0 { "alice" } else { "bob" };
        feed(room.act(uid(first), hand, pyr_poker::game::Action::AllIn, now).unwrap(), &mut ps);
        let mut out = room.act(uid(1 - first), hand, pyr_poker::game::Action::Call, now).unwrap();
        out.msgs.push((Rcpt::All, ToApp::Say { table: 1, seat: 1, text: "Nice hand.".into() }));
        feed(out, &mut ps);
        let view = |ps: &PokerState| ps.table(1).unwrap().view.clone();
        let bob_shown = |ps: &PokerState| view(ps).seats[1].as_ref().is_some_and(|s| !s.cards.is_empty());
        // The call's in; nothing else yet.
        assert!(view(&ps).board.is_empty() && !bob_shown(&ps));
        assert!(ps.playing_out(), "nothing's to be said of how it ends");
        assert!(ps.next_due().is_some());
        ps.pump(ms(RUNOUT_SHOW_MS));
        assert!(bob_shown(&ps), "the cards turn over first");
        assert!(view(&ps).board.is_empty());
        ps.pump(ms(RUNOUT_FIRST_MS));
        assert_eq!(view(&ps).board.len(), 3, "the flop");
        ps.pump(ms(RUNOUT_FIRST_MS + RUNOUT_STREET_MS - 1));
        assert_eq!(view(&ps).board.len(), 3);
        ps.pump(ms(RUNOUT_FIRST_MS + RUNOUT_STREET_MS));
        assert_eq!(view(&ps).board.len(), 4, "the turn");
        ps.pump(ms(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS));
        assert_eq!(view(&ps).board.len(), 5, "the river");
        assert!(view(&ps).pot > 0, "the pot's still in the middle");
        assert!(ps.table(1).unwrap().says.is_empty(), "nothing said before it's over");
        ps.pump(ms(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS + RUNOUT_WIN_MS - 1));
        assert!(ps.table(1).unwrap().ended_at.is_none() && view(&ps).pot > 0 && ps.playing_out(), "the river's seen first: {stacks:?}");
        ps.pump(ms(RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS + RUNOUT_WIN_MS));
        let t = ps.table(1).unwrap();
        assert!(t.ended_at.is_some() && t.view.pot == 0, "and then the pot's pushed");
        assert_eq!(t.says.len(), 1);
        assert!(ps.held.is_empty() && ps.next_due().is_none() && !ps.playing_out());
        // It all adds up as at the table (less the rake).
        let have = |v: &TableView| v.seats.iter().flatten().map(|s| s.stack).collect::<Vec<_>>();
        assert_eq!(have(&t.view), have(&room.view(Some("alice"))));
        assert_eq!(pyr_poker::room::runout_ms(3), RUNOUT_FIRST_MS + 2 * RUNOUT_STREET_MS + RUNOUT_WIN_MS);
    }

    /// My parlays as the server tells them: a list from its start replaces what was here,
    /// what comes after (the rest of a long list, or one that changed) is put among them;
    /// the ones riding first, the newest first in each.
    #[test]
    fn my_parlays_come_whole_and_then_as_they_change() {
        use pyr_poker::props::{ParlayState, ParlayView};
        let t = |id: u64, state: ParlayState| ParlayView { id, state, chips: 100, ..Default::default() };
        let ids = |ps: &PokerState| ps.parlays.iter().map(|t| t.id).collect::<Vec<_>>();
        let mut ps = PokerState::default();
        let now = Instant::now();
        ps.apply(ToApp::Parlays { parlays: vec![t(9, ParlayState::Open), t(7, ParlayState::Open)], all: true }, now);
        ps.apply(ToApp::Parlays { parlays: vec![t(5, ParlayState::Lost), t(4, ParlayState::Won)], all: false }, now);
        assert_eq!((ids(&ps), ps.parlays_version), (vec![9, 7, 5, 4], 2));
        // One of them is paid, and a new one placed.
        ps.apply(ToApp::Parlays { parlays: vec![t(7, ParlayState::Won)], all: false }, now);
        ps.apply(ToApp::Parlays { parlays: vec![t(10, ParlayState::Open)], all: false }, now);
        assert_eq!(ids(&ps), vec![10, 9, 7, 5, 4]);
        assert_eq!(ps.parlays[2].state, ParlayState::Won);
        // Asked again (another server's list would be another PokerState): from its start.
        ps.apply(ToApp::Parlays { parlays: vec![t(10, ParlayState::Open)], all: true }, now);
        assert_eq!(ids(&ps), vec![10]);
    }
}
