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

    /// How many there have ever been.
    pub fn count(&self) -> u64 {
        self.gone + self.here.len() as u64
    }

    /// Those that haven't been told, `told` having been (it's all of them after).
    pub fn new_since(&self, told: &mut u64) -> &[T] {
        let all = self.count();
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
    /// What came of somebody of the casino's own I've just added or changed (the number `Engine::cast_own` gave for that; the app takes them): they're in, or why they aren't.
    pub own: Vec<(u64, Result<(), String>)>,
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
    /// Who can be played as here (0.18.1): everybody, but whoever's been taken out in the control room. (Told with the lobby; a server from before that says nothing of it.)
    pub cast: std::sync::Arc<pyr_poker::roster::Roster>,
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
    /// Bomb Pots whose wheel was spun with this Pyr there to hear of it: when that was by the house's clock, and when I heard.
    spun: BTreeMap<TourneyId, (u64, Instant)>,
    /// The casino's tables I've left ([`PokerState::left_table`]), and at which click.
    left: BTreeMap<(SeedAt, u64), u64>,
    /// How I stand after a hand that's still being shown ([`PokerState::keep_quiet`]), and what it brought me.
    later: Vec<(RecordView, Option<GainsView>)>,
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
///
/// And a round with a seed of mine in it has to be made of the very fingerprint that stood on my screen as that bet went down ([`SentBet::print`]). Made of
/// any other, the house may have picked it knowing my seed, whatever it has shown me in between. (0.16.32. The fingerprints were kept with the table that was
/// on the screen: a house that sent another table's view and then mine again, cut the line twice, or left a number out had its "✓" for a round it had picked.)
#[derive(Clone, Debug, Default)]
struct MySeeds {
    /// In the order they were sent. (One the house refused isn't here anymore.)
    bets: Vec<SentBet>,
    /// Rounds that have been shown and still wait.
    waiting: Vec<Shown>,
    /// The last round looked at.
    seen: Option<Looked>,
    /// How many have been shown.
    showings: u64,
    /// The last round I had chips riding on (craps: they stay from roll to roll, and my seed doesn't).
    rides: Option<u64>,
}

#[derive(Clone, Debug)]
struct SentBet {
    /// The round it's looked for in.
    round: u64,
    /// The round that was to come on the screen it was put down on, and the house's fingerprint for it there.
    was_for: u64,
    print: [u8; 32],
    /// Which one it was of all I've sent.
    nth: u64,
    /// In hex, as a round shows it.
    seed: String,
    said: Said,
    /// Nothing was put down with it ("I'm ready", at craps): the house may have stood me up for that before the roll, my seed and all.
    empty: bool,
    /// The house had taken it, and its round went by without me: it came too late for that one, or it was left out of it. There's no telling which.
    late: bool,
    /// Its round's been shown, or has gone by. (It isn't looked for by its number any more, then: a server that's been started again counts from one again. By its
    /// seed it still is.)
    over: bool,
    /// Which showing it was that it's looked for in ([`Shown::nth`]).
    shown: Option<u64>,
}

/// A round as it was shown.
#[derive(Clone, Debug)]
struct Shown {
    nth: u64,
    round: u64,
    commit: [u8; 32],
    /// The seeds it had (in hex).
    used: Vec<String>,
    since: Instant,
    /// It's of another fingerprint than was shown for it before the line went (see [`Print::NoTelling`]).
    apart: bool,
    /// The house had taken a bet of mine for a round before this one, and that round was never shown.
    skipped: bool,
}

/// The last round a table's shown that's been looked at: its number and its fingerprint (a server that's been started again counts from one again), all there
/// was to it, and whether it's been said that it isn't the same any more.
#[derive(Clone, Debug)]
struct Looked {
    round: u64,
    commit: [u8; 32],
    all: String,
    told: bool,
}

/// What a round that's shown is to the last one looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    New,
    /// That one again (a table shows its last round till the next, and opened again it shows it again).
    Again,
    /// That one, and not the same.
    Changed,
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
    /// It's made of another fingerprint than I put my bet down on.
    Swapped,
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
/// For how many rounds after its own a bet's seed is remembered, and how many of a table's at the most.
const SEEDS_KEPT: (u64, usize) = (50, 400);

impl MySeeds {
    /// A bet's gone to the house, for its round to come as I saw it, `print` the fingerprint of that.
    fn sent(&mut self, round: u64, print: [u8; 32], nth: u64, seed: [u8; 32], empty: bool) {
        let at = self.bets.partition_point(|b| b.nth < nth);
        // (Noted just as its round's been shown: it's that one's.)
        let shown = self.waiting.iter().find(|it| (it.round, it.commit) == (round, print)).map(|it| it.nth);
        let over = shown.is_some() || self.seen.as_ref().is_some_and(|l| (l.round, l.commit) == (round, print));
        self.bets.insert(at, SentBet { round, was_for: round, print, nth, seed: pyr_poker::net::hex32::to_hex(&seed), said: Said::Nothing, empty, late: false, over, shown });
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
        self.bets.iter_mut().filter(|b| b.round >= coming && !b.over).for_each(|b| b.said = Said::Unknown);
    }

    /// `round` was made, I'm sitting there, and I wasn't in it. A bet for it that the house hasn't answered came too late, and what it'll take it for is the next.
    /// (It isn't told at blackjack or dominó which it was for.) One it had taken by then is another matter: a house from before 0.16.31 took one in the
    /// middle of a hand, for the one after; and a house that leaves me out of the hands that would have been good for me says it did.
    fn not_in(&mut self, round: u64) {
        for b in self.bets.iter_mut().filter(|b| b.round == round && !b.over) {
            if b.said == Said::Nothing { b.round += 1 } else { b.late = true }
        }
    }

    /// Whether a seed of mine for `round` is among those it was made with.
    fn in_it(&self, round: u64, seeds: &[(u8, String)]) -> bool {
        self.bets.iter().any(|b| b.round == round && !b.over && seeds.iter().any(|(_, h)| *h == b.seed))
    }

    /// The connection's gone, and my seat with it: what became of the bets on rounds that haven't been shown, and of those that weren't answered, there's
    /// no knowing now.
    fn cut_off(&mut self) {
        self.bets.iter_mut().filter(|b| b.said == Said::Nothing || !b.over).for_each(|b| b.said = Said::Unknown);
    }

    /// My seat in a round, by the seed it was shown with there. (Whichever round that was sent for: one that came too late is in the next.)
    fn seat_in(&self, seeds: &[(u8, String)]) -> Option<u8> {
        let mine = |h: &str| self.bets.iter().any(|b| b.said != Said::Unknown && b.seed == h);
        seeds.iter().find(|(_, h)| mine(h)).map(|(seat, _)| *seat)
    }

    /// What a round comes to. `last_word`: there's been time enough for every answer.
    fn comes(&self, it: &Shown, last_word: bool) -> Comes {
        let used = |b: &SentBet| it.used.contains(&b.seed);
        // (With a seed of mine in it that was put down on something else. That's the house changing its mind if it was for this very round; if it was for another,
        // it came too late for that, or a number's been left out: neither right nor wrong.)
        if let Some(b) = self.bets.iter().rev().find(|b| used(b) && (b.print, b.was_for) != (it.commit, it.round)) {
            return if b.was_for == it.round && !b.late && b.said != Said::Unknown { Comes::Swapped } else { Comes::Unknown };
        }
        let mine = || self.bets.iter().filter(move |b| b.shown == Some(it.nth));
        // (Until they're all answered: my last bet's seed in it, and then that bet refused, is a round made with a seed that was no bet's.)
        if !last_word && mine().any(|b| b.said == Said::Nothing) {
            return Comes::Later;
        }
        match mine().last() {
            None if it.skipped || it.apart => Comes::Unknown,
            None => Comes::Fair,
            // (Made of what I put it down on: that's proof whatever was shown for its number before the line went.)
            Some(b) if used(b) => Comes::Fair,
            Some(b) if b.said == Said::Unknown || b.empty || b.late => Comes::Unknown,
            Some(_) if last_word => Comes::Without,
            Some(_) => Comes::Later,
        }
    }

    /// `round` has been shown: made of `commit`, with these seeds in it (`apart`: see [`Shown`]). What it comes to; if there's no telling yet, `settle` says.
    fn shown(&mut self, round: u64, commit: [u8; 32], seeds: &[(u8, String)], apart: bool, now: Instant) -> Comes {
        self.showings += 1;
        // (With my chips on it and no seed of mine sent for it, it's the house's alone: nothing's wrong with it that can be told, and it isn't checked either.)
        let skipped = self.rides == Some(round) || self.bets.iter().any(|b| b.round < round && !b.over && !b.late && !b.empty && b.said == Said::Taken);
        let it = Shown { nth: self.showings, round, commit, used: seeds.iter().map(|(_, h)| h.clone()).collect(), since: now, apart, skipped };
        self.bets.iter_mut().filter(|b| b.round == round && !b.over).for_each(|b| b.shown = Some(it.nth));
        self.went_by(round);
        let comes = self.comes(&it, false);
        if comes == Comes::Later {
            self.waiting.push(it);
        }
        comes
    }

    /// `round` has been shown, and what's to be said of it has been.
    fn went_by(&mut self, round: u64) {
        self.bets.iter_mut().filter(|b| b.round <= round).for_each(|b| b.over = true);
    }

    /// How long a round waits.
    fn patience(&self, it: &Shown) -> Duration {
        if self.bets.iter().any(|b| b.shown == Some(it.nth) && b.said == Said::Nothing) { ANSWERS_COME } else { SEEDS_NOTED }
    }

    /// When the first of those that wait has waited long enough.
    fn next_due(&self) -> Option<Instant> {
        self.waiting.iter().map(|it| it.since + self.patience(it)).min()
    }

    /// The rounds that waited and don't have to anymore, and what they come to.
    fn settle(&mut self, now: Instant) -> Vec<(u64, Comes)> {
        let mut told = Vec::new();
        for it in std::mem::take(&mut self.waiting) {
            match self.comes(&it, now.saturating_duration_since(it.since) >= self.patience(&it)) {
                Comes::Later => self.waiting.push(it),
                comes => told.push((it.round, comes)),
            }
        }
        told
    }

    /// What the round a table shows is to the last one looked at here, `all` being everything it says of it, and `off` that what's on the table isn't that. (The
    /// pages draw what's shown: dice shown again under the same number and not the same were never looked at, with a "✓" beside them. 0.16.32.)
    fn look(&mut self, round: u64, commit: [u8; 32], all: String, off: bool) -> Look {
        match &mut self.seen {
            Some(l) if (l.round, l.commit) == (round, commit) => {
                if l.told || l.all == all && !off {
                    return Look::Again;
                }
                l.told = true;
                Look::Changed
            }
            _ => {
                self.seen = Some(Looked { round, commit, all, told: off });
                Look::New
            }
        }
    }

    /// Forgets the seeds of rounds that were shown long ago.
    fn tidy(&mut self, last: u64) {
        let waiting = &self.waiting;
        self.bets.retain(|b| !b.over || b.round + SEEDS_KEPT.0 > last || waiting.iter().any(|w| b.shown == Some(w.nth)));
        let more = self.bets.len().saturating_sub(SEEDS_KEPT.1);
        self.bets.drain(..more);
    }
}

/// A table's round to come, as it stands on the screen a bet's put down on: its number, and the house's fingerprint for it.
#[derive(Clone, Copy, Debug)]
pub struct Coming {
    pub no: u64,
    pub print: [u8; 32],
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
    /// The table that's opened, or sat down at, with `msg`.
    pub fn opened(msg: &pyr_poker::net::ToServer) -> Option<(SeedAt, u64)> {
        use pyr_poker::net::ToServer as To;
        match msg {
            To::BjWatch { table } | To::BjSit { table, .. } => Some((SeedAt::Blackjack, *table)),
            To::CrapsWatch { table } | To::CrapsSit { table, .. } => Some((SeedAt::Craps, *table)),
            To::BacWatch { table } | To::BacSit { table, .. } => Some((SeedAt::Baccarat, *table)),
            To::RlWatch { table } | To::RlSit { table, .. } => Some((SeedAt::Roulette, *table)),
            To::DomWatch { table } | To::DomSit { table, .. } => Some((SeedAt::Domino, *table)),
            _ => None,
        }
    }

    /// What it's called where something's wrong, what its rounds are, and what they come of.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            SeedAt::Blackjack => ("Blackjack table", "round", "the deal"),
            SeedAt::Craps => ("Craps table", "roll", "the dice flew"),
            SeedAt::Baccarat => ("Baccarat table", "coup", "the deal"),
            SeedAt::Roulette => ("Roulette table", "spin", "the ball went"),
            SeedAt::Domino => ("Dominó table", "hand", "the deal"),
        }
    }

    /// What's said of a round made of another fingerprint than the one it was bet on.
    fn swapped(self, round: u64) -> String {
        let (_, what, before) = self.words();
        format!("{what} {round}: the house showed a different fingerprint before {before}")
    }

    /// And of one that's shown again, and isn't the same.
    fn changed(self, round: u64) -> String {
        let (table, what, _) = self.words();
        format!("{table}: {what} {round}: what the house shows of it isn't what it had shown")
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
        // (The first that was shown for a round is the one that counts, however often the line goes.)
        for (round, commit) in std::mem::take(&mut self.shown) {
            self.before.entry(round).or_insert(commit);
        }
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
    /// How many rounds have checked out here.
    pub fair: u64,
}

impl BjLive {
    fn new(view: pyr_poker::net::BjView, now: Instant) -> BjLive {
        BjLive { view, at: now, commits: Commits::default(), fair: 0 }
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
        let msg = self.keep_quiet(msg)?;
        let msg = self.hold(msg, now)?;
        let seed = self.apply_now(msg, now);
        // (A table gone with the rest of its hand.)
        self.tell_later(now);
        seed
    }

    /// What gives away how a hand ends that's still being shown is kept till it has been. An all-in's settled the moment it's called, and its board comes a street
    /// at a time: "10,250 at tables" was in the lobby on the page beside it, with my level, my rating and a prize, and the whole hand under "Last hands here" at
    /// the table itself, with the flop still to come. (0.16.32)
    fn keep_quiet(&mut self, msg: ToApp) -> Option<ToApp> {
        let mine = self.playing_out();
        let showing: Vec<TableId> = self.held.iter().filter(|(_, q)| !q.is_empty()).map(|(id, _)| *id).collect();
        Some(match msg {
            ToApp::Record { me, gains } if mine && self.me.is_some() => {
                self.later.push((me, gains));
                return None;
            }
            ToApp::Lobby { tables, me, face, cast } if mine && self.me.is_some() => {
                self.later.push((me, None));
                ToApp::Lobby { tables, me: self.me.clone()?, face, cast }
            }
            // (Asked for again every few seconds.)
            ToApp::Leaderboard { .. } if mine && self.leaderboard.is_some() => return None,
            ToApp::Ratings { .. } if mine && self.ratings.is_some() => return None,
            ToApp::Tourneys { mut list } => {
                for id in &showing {
                    let of = self.tables.get(id).and_then(|t| t.view.tourney);
                    if let Some(row) = list.iter_mut().find(|t| of == Some(t.id))
                        && let Some(was) = self.tourneys.iter().flatten().find(|t| of == Some(t.id))
                    {
                        row.clone_from(was);
                    }
                }
                ToApp::Tourneys { list }
            }
            msg => msg,
        })
    }

    /// What was kept till a hand of mine had been shown is told, once it has.
    fn tell_later(&mut self, now: Instant) {
        if self.later.is_empty() || self.playing_out() {
            return;
        }
        for (me, gains) in std::mem::take(&mut self.later) {
            let _ = self.apply_now(ToApp::Record { me, gains }, now);
        }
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

    /// A round I'm in at the blackjack or the dominó table is being played: my cards are out, or my tiles, and a clock's on my turns. What I'm given waits till it's
    /// over: a level that came with the bet burst over my cards while I'd twenty seconds to play them. (At the other tables a round's over as it comes.)
    pub fn in_a_round(&self) -> bool {
        use pyr_poker::net::{BjStage, DomStage};
        let cards = self.bj.as_ref().map(|t| &t.view).filter(|v| v.stage == BjStage::Playing).is_some_and(|v| v.my_seat.zip(v.round.as_ref()).is_some_and(|(me, r)| r.seats.iter().any(|x| x.seat == me)));
        let tiles = self.dom.as_ref().map(|t| &t.view).filter(|v| v.stage == DomStage::Playing).is_some_and(|v| v.my_seat.zip(v.hand.as_ref()).is_some_and(|(me, h)| h.seats.contains(&me)));
        cards || tiles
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
        self.tell_later(now);
    }

    /// A table gone at once (whatever was still to be shown at it with it).
    pub fn forget_table(&mut self, table: TableId) {
        self.held.remove(&table);
        // (As if closed, without the words about the chips: the caller says why.)
        self.tables.remove(&table);
        if let Some(l) = &mut self.lobby {
            l.retain(|t| t.id != table);
        }
        self.tell_later(Instant::now());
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
            // (What somebody's won there has the hand in it, down to their biggest pot and how they do at showdowns: it comes with the hand's end.)
            | ToApp::Player { table, .. }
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
            ToApp::Lobby { tables, me, face, cast } => {
                self.lobby = Some(tables);
                self.me = Some(me);
                self.face = face;
                if *self.cast.cast() != cast {
                    self.cast = std::sync::Arc::new(pyr_poker::roster::Roster::of(&cast));
                }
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
                use pyr_poker::net::CasinoRes;
                let told = matches!(res, CasinoRes::State { .. } | CasinoRes::Round { .. } | CasinoRes::Blackjack { .. } | CasinoRes::Craps { .. } | CasinoRes::Show { .. });
                self.casino.apply(res);
                // (Newer than what's kept of a hand that's still being shown.)
                if told {
                    self.later.iter_mut().for_each(|(me, _)| me.chips = self.casino.chips);
                }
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
                if let Some(at) = view.bomb.and_then(|b| b.spun_ms)
                    && self.tourney.get(&view.id).and_then(|was| was.bomb).is_some_and(|was| was.spun_ms.is_none())
                {
                    self.spun.insert(view.id, (at, now));
                    while self.spun.len() > 20 {
                        self.spun.pop_first();
                    }
                }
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

    /// Whether it's a table I've left, whose view isn't for the screen. That my seat's gone (`gone`: the round it's gone for) is taken in all the same, and my seed for
    /// that round with it: chips put down, a click on a text channel, and back at the table with somebody else's round just over, was an honest round called wrong.
    fn away(&mut self, at: SeedAt, table: u64, gone: Option<u64>) -> bool {
        if !self.left.contains_key(&(at, table)) {
            return false;
        }
        if let Some(coming) = gone
            && let Some(mine) = self.my_seeds.get_mut(&(at, table))
        {
            mine.stood_up(coming);
        }
        true
    }

    /// A blackjack table as it is now. A round just over is played again here from its seeds
    /// (the house's, shown only now, against the fingerprint it showed before the deal; and
    /// mine, which has to be among them), and counted in my statistics.
    fn bj_view(&mut self, view: pyr_poker::net::BjView, now: Instant) {
        use pyr_poker::net::BjStage;
        if self.away(SeedAt::Blackjack, view.id, (view.my_seat.is_none() && matches!(view.stage, BjStage::Waiting | BjStage::Betting)).then_some(view.round_no)) {
            return;
        }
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
        let Some(last) = b.view.last.clone() else { return };
        // (What's on the table once a round's over is that round: the page draws the one, and it's the other that's played again. 0.16.32.)
        let off = b.view.round.as_ref().is_some_and(|r| b.view.stage != BjStage::Playing && (r.dealer != last.dealer || r.seats != last.seats));
        match mine.look(last.round, last.commit, whole(&last), off) {
            Look::New => {}
            Look::Again => return,
            Look::Changed => return self.casino.problems.push(SeedAt::Blackjack.changed(last.round)),
        }
        // (In a seat there and not in the round: my bet came too late for it.)
        if b.view.my_seat.is_some_and(|seat| !last.bets.iter().any(|x| x.0 == seat)) && !mine.in_it(last.round, &last.seeds) {
            mine.not_in(last.round);
        }
        let played = pyr_poker::bjroom::checked(&last).and_then(|o| if off { Err(format!("round {}: {NOT_AS_SHOWN}", last.round)) } else { Ok(o) });
        match played.and_then(|o| judged(&b.commits, mine, SeedAt::Blackjack, (last.round, last.commit), &last.seeds, now).map(|fair| (o, fair))) {
            Ok((o, fair)) => {
                if fair {
                    b.fair += 1;
                    self.casino.checked += 1;
                }
                // My hands, in my statistics as the server counts them (if I've stood up since, too). Not one that was over as I opened its table: the server's own
                // numbers may have it, and are asked for again on the floor (it was in mine twice, or not at all. 0.16.32).
                if !anew && let Some(me) = mine.seat_in(&last.seeds).and_then(|seat| o.for_seat(seat)) {
                    let o = pyr_poker::casino::Outcome::Blackjack(me);
                    pyr_poker::progress::count_casino(self.casino.stats.entry(o.stats_key()).or_default(), &o);
                }
            }
            Err(e) => {
                mine.went_by(last.round);
                self.casino.problems.push(format!("Blackjack table: {e}"));
            }
        }
        b.commits.tidy(last.round);
        mine.tidy(last.round);
    }

    /// A craps table as it is now. A roll just made is rolled again here from its seeds (the
    /// house's, shown only now, against the fingerprint it showed before; and mine, which has to
    /// be among them).
    fn craps_view(&mut self, view: pyr_poker::net::CrapsView, now: Instant) {
        if self.away(SeedAt::Craps, view.id, view.my_seat.is_none().then_some(view.roll_no)) {
            return;
        }
        // (What I had on the layout for the roll that was to come.)
        let riding = self.craps.as_ref().filter(|c| c.view.id == view.id).and_then(|c| {
            let me = c.view.seats.get(c.view.my_seat? as usize)?.as_ref()?;
            (me.bets.total() > 0).then_some(c.view.roll_no)
        });
        let c = match self.craps.as_mut() {
            Some(c) if c.view.id == view.id => {
                c.view = view;
                c.at = now;
                c
            }
            _ => self.craps.insert(SharedLive::new(view, now)),
        };
        let mine = my_seeds(&mut self.my_seeds, SeedAt::Craps, c.view.id);
        mine.rides = riding.or(mine.rides);
        c.commits.show(c.view.roll_no, c.view.commit);
        // (Not sitting: my seed for the coming roll went with my seat; see the blackjack tables.)
        if c.view.my_seat.is_none() {
            mine.stood_up(c.view.roll_no);
        }
        let Some(last) = c.view.last.clone() else { return };
        if last.roll != c.checked {
            c.checked = last.roll;
            c.rolls.insert(0, last.dice);
            c.rolls.truncate(24);
        }
        match mine.look(last.roll, last.commit, whole(&last), false) {
            Look::New => {}
            Look::Again => return,
            Look::Changed => return self.casino.problems.push(SeedAt::Craps.changed(last.roll)),
        }
        // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
        match pyr_poker::crapsroom::check(&last).and_then(|()| judged(&c.commits, mine, SeedAt::Craps, (last.roll, last.commit), &last.seeds, now)) {
            Ok(fair) => {
                c.fair += u64::from(fair);
                self.casino.checked += u64::from(fair);
            }
            Err(e) => {
                mine.went_by(last.roll);
                self.casino.problems.push(format!("Craps table: {e}"));
            }
        }
        c.commits.tidy(last.roll);
        mine.tidy(last.roll);
    }

    /// A baccarat table as it is now; a coup just dealt is dealt again here from its seeds.
    fn bac_view(&mut self, view: pyr_poker::net::BacView, now: Instant) {
        if self.away(SeedAt::Baccarat, view.id, view.my_seat.is_none().then_some(view.coup_no)) {
            return;
        }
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
        let Some(last) = b.view.last.clone() else { return };
        b.checked = last.coup;
        match mine.look(last.coup, last.commit, whole(&last), false) {
            Look::New => {}
            Look::Again => return,
            Look::Changed => return self.casino.problems.push(SeedAt::Baccarat.changed(last.coup)),
        }
        // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
        match pyr_poker::bacroom::check(&last).and_then(|()| judged(&b.commits, mine, SeedAt::Baccarat, (last.coup, last.commit), &last.seeds, now)) {
            Ok(fair) => {
                b.fair += u64::from(fair);
                self.casino.checked += u64::from(fair);
            }
            Err(e) => {
                mine.went_by(last.coup);
                self.casino.problems.push(format!("Baccarat table: {e}"));
            }
        }
        b.commits.tidy(last.coup);
        mine.tidy(last.coup);
    }

    /// A roulette table as it is now; a spin just decided is spun again here from its seeds.
    fn rl_view(&mut self, view: pyr_poker::net::RlView, now: Instant) {
        if self.away(SeedAt::Roulette, view.id, view.my_seat.is_none().then_some(view.spin_no)) {
            return;
        }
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
        let Some(last) = b.view.last.clone() else { return };
        b.checked = last.spin;
        match mine.look(last.spin, last.commit, whole(&last), false) {
            Look::New => {}
            Look::Again => return,
            Look::Changed => return self.casino.problems.push(SeedAt::Roulette.changed(last.spin)),
        }
        // (It may have to wait a moment for the answers to my last bets: `MySeeds`.)
        match pyr_poker::rlroom::check(&last).and_then(|()| judged(&b.commits, mine, SeedAt::Roulette, (last.spin, last.commit), &last.seeds, now)) {
            Ok(fair) => {
                b.fair += u64::from(fair);
                self.casino.checked += u64::from(fair);
            }
            Err(e) => {
                mine.went_by(last.spin);
                self.casino.problems.push(format!("Roulette table: {e}"));
            }
        }
        b.commits.tidy(last.spin);
        mine.tidy(last.spin);
    }

    /// A bet of mine's gone to a table, the `nth` I've sent, for `round` there, with `seed` (and nothing put down with it: `empty`): what that round's checked by
    /// (see [`MySeeds`]). (The house isn't told at blackjack or dominó which round it's for: it's the coming one as I saw it, or, when it comes too late for
    /// that, the one after: `MySeeds::not_in`.)
    pub fn bet_sent(&mut self, at: SeedAt, table: u64, round: Coming, nth: u64, seed: [u8; 32], empty: bool) {
        // (Tables left long ago, as others are bet at: as many as anybody goes between. Never one with a bet of mine on a round that hasn't been looked at.)
        if self.my_seeds.len() > 24 {
            self.my_seeds.retain(|k, m| *k == (at, table) || !m.waiting.is_empty() || m.bets.iter().any(|b| !b.over && b.said != Said::Unknown));
        }
        my_seeds(&mut self.my_seeds, at, table).sent(round.no, round.print, nth, seed, empty);
    }

    /// I've left a table of the casino's (`at`, its number): what comes of it after that isn't put back on the screen. (The house answers with how it stands, and
    /// that brought it back, a hand behind, with nobody to say how it went on; and it was followed again whenever the connection came back. 0.16.32.)
    /// (`click`: which of my clicks it was, counted up.)
    pub fn left_table(&mut self, at: SeedAt, table: u64, click: u64) {
        while self.left.len() > 200 {
            self.left.pop_first();
        }
        self.left.insert((at, table), click);
        match at {
            SeedAt::Blackjack => self.bj = None,
            SeedAt::Craps => self.craps = None,
            SeedAt::Baccarat => self.bac = None,
            SeedAt::Roulette => self.rl = None,
            SeedAt::Domino => self.dom = None,
        }
    }

    /// I'm at that one again, or going to be: what the house says of it is for the screen. (Not if I've left it since that `click`: the answer to the one that
    /// opened it can come after the one that left it.)
    pub fn back_at_table(&mut self, at: SeedAt, table: u64, click: u64) {
        if self.left.get(&(at, table)).is_some_and(|left| *left < click) {
            self.left.remove(&(at, table));
        }
    }

    /// The connection's gone. The tables stay as they were till it's back (`rewatch_poker` follows them again), but a server that comes back may have been
    /// started again: what it showed for its rounds to come is held against nobody (`Commits::before`), and there's no knowing what's become of my bets.
    pub fn line_went(&mut self) {
        // (Nor is a table of its with the number of one I'd left that one. What I left isn't told to me any more on another line.)
        self.left.clear();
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
                        let (table, what, _) = at.words();
                        self.casino.problems.push(format!("{table}: {what} {round}: my Pyr's seed wasn't used"));
                    }
                    Comes::Swapped => self.casino.problems.push(format!("{}: {}", at.words().0, at.swapped(round))),
                    Comes::Unknown | Comes::Later => {}
                }
            }
        }
    }

    /// What time it is at the house, for a Bomb Pot's wheel and its fuse: by when the wheel was spun, if I was there, wherever my PC's clock is by more than what
    /// a message takes. (A PC 20 s behind had the wheel come in over the first hand, with the page dark for nine seconds; one 10 s ahead never saw it: 0.16.32.)
    pub fn house_ms(&self, id: TourneyId) -> u64 {
        let mine = pyr_proto::now_ms().max(0) as u64;
        self.spun.get(&id).map(|(ms, at)| ms + at.elapsed().as_millis() as u64).filter(|house| house.abs_diff(mine) > 2_000).unwrap_or(mine)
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

    /// A dominó table as it is now. A hand just over is played again here from its seeds (the
    /// house's, shown only now, against the fingerprint it showed before the deal; and mine,
    /// which has to be among them if I was in it), and my hand counted in my statistics.
    fn dom_view(&mut self, view: pyr_poker::net::DomView, now: Instant) {
        use pyr_poker::net::DomStage;
        if self.away(SeedAt::Domino, view.id, (view.my_seat.is_none() && matches!(view.stage, DomStage::Waiting | DomStage::Gathering)).then_some(view.round_no)) {
            return;
        }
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
        let Some(last) = d.view.last.clone() else { return };
        d.checked = last.round;
        let ante = d.view.ante;
        // (A hand that's over is on the table still: as its record has it played, or it isn't that one.)
        let off = d.view.stage != DomStage::Playing && d.view.hand.as_ref().is_some_and(|h| !pyr_poker::domroom::stands(&last, ante, h, d.view.result.as_ref()));
        match seeds.look(last.round, last.commit, whole(&last), off) {
            Look::New => {}
            Look::Again => return,
            Look::Changed => return self.casino.problems.push(SeedAt::Domino.changed(last.round)),
        }
        // (In a seat there and not in the hand: "Deal me in" was for the next one.)
        if d.view.my_seat.is_some_and(|seat| !last.seats.contains(&seat)) && !seeds.in_it(last.round, &last.seeds) {
            seeds.not_in(last.round);
        }
        let played = pyr_poker::domroom::check(&last, ante).and_then(|pay| if off { Err(format!("hand {}: {NOT_AS_SHOWN}", last.round)) } else { Ok(pay) });
        match played.and_then(|pay| judged(&d.commits, seeds, SeedAt::Domino, (last.round, last.commit), &last.seeds, now).map(|fair| (pay, fair))) {
            Ok((pay, fair)) => {
                if fair {
                    d.fair += 1;
                    self.casino.checked += 1;
                }
                // My hand, in my statistics as the server counts it (if I've stood up since, too; not one that was over as I opened its table: see blackjack's).
                if !anew
                    && let Some(seat) = seeds.seat_in(&last.seeds)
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
            Err(e) => {
                seeds.went_by(last.round);
                self.casino.problems.push(format!("Dominó table: {e}"));
            }
        }
        d.commits.tidy(last.round);
        seeds.tidy(last.round);
    }
}

/// My clicks at the casino's tables, counted up (which came first: [`PokerState::back_at_table`]).
pub fn next_click() -> u64 {
    static CLICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    CLICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// What's wrong with a round that isn't the one that was on the table.
const NOT_AS_SHOWN: &str = "what was on the table isn't what the house says was played";

/// All that's shown of a round, to know it by if it's shown again.
fn whole(last: &impl serde::Serialize) -> String {
    serde_json::to_string(last).unwrap_or_default()
}

/// What there is to say of `round` (its number, and the fingerprint it's made of), shown with these seeds in it and played again all right: what's wrong with it,
/// else whether it counts as checked. (Not one there's no telling of, and not yet one that waits for the house's answers: `PokerState::settle_rounds`.)
fn judged(commits: &Commits, mine: &mut MySeeds, at: SeedAt, round: (u64, [u8; 32]), seeds: &[(u8, String)], now: Instant) -> Result<bool, String> {
    let print = commits.of(round.0, &round.1);
    if print == Print::Another {
        return Err(at.swapped(round.0));
    }
    match mine.shown(round.0, round.1, seeds, print == Print::NoTelling, now) {
        Comes::Swapped => Err(at.swapped(round.0)),
        comes => Ok(comes == Comes::Fair),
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
        let it = |once: u64, nth: u64| Opened { what: "chest1".into(), once, nth, first: false, things: store::open(of.opened().unwrap(), store::seed(&house, &mine, nth), &[]), house, mine };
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
        ps.bet_sent(SeedAt::Craps, 1, Coming { no: roll, print: t.view(None, now).commit }, 1, [7; 32], false);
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
        ps.bet_sent(SeedAt::Craps, 1, Coming { no: roll, print: t.view(None, now).commit }, 2, [9; 32], false);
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
        let made_of = Coming { no: roll, print: shown.last.as_ref().unwrap().commit };
        // The same roll again with other dice, which is what the page would draw: found out, and once. (A roll that had been looked at wasn't looked at again,
        // with a "✓" beside whatever dice were shown: an outside reader, Dec 25.)
        let mut lied = shown.clone();
        let dice = &mut lied.last.as_mut().unwrap().dice;
        dice.0 = dice.0 % 6 + 1;
        ps.craps_view(lied.clone(), t0);
        ps.craps_view(lied, t0);
        ps.craps_view(shown.clone(), t0);
        assert_eq!(ps.casino.problems, [format!("Craps table: roll {roll}: what the house shows of it isn't what it had shown")]);
        // (The same roll, to a Pyr whose seed for it was another: it wasn't used.)
        let mut other = PokerState::default();
        other.bet_sent(SeedAt::Craps, 1, made_of, 1, [5; 32], false);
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
        idle.bet_sent(SeedAt::Craps, 1, made_of, 1, [5; 32], true);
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
                p.bet_sent(SeedAt::Roulette, 7, Coming { no: spin, print: before.commit }, n, [n as u8; 32], false);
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
            let coming = Coming { no: spin, print: was.commit };
            p.rl_view(was, t0);
            for n in sent {
                p.bet_sent(SeedAt::Roulette, 7, coming, *n, [*n as u8; 32], false);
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
        let coming = Coming { no: spin, print: before.commit };
        let start = |bets: &[u64], said: Said| {
            let mut p = PokerState::default();
            p.rl_view(before.clone(), t0);
            for n in bets {
                p.bet_sent(SeedAt::Roulette, 7, coming, *n, [*n as u8; 32], false);
                p.bet_answered(SeedAt::Roulette, 7, *n, said, t0);
            }
            p
        };
        let wrong = vec![format!("Roulette table: spin {spin}: my Pyr's seed wasn't used")];
        // Left, and the table opened again.
        let mut p = start(&[9], Said::Taken);
        p.rl_view(shown.clone(), t0);
        p.left_table(SeedAt::Roulette, 7, 1);
        p.rl_view(pyr_poker::net::RlView { my_seat: None, ..shown.clone() }, t0);
        p.back_at_table(SeedAt::Roulette, 7, 2);
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, wrong.clone()));
        // The connection goes as it waits.
        let mut p = start(&[9], Said::Taken);
        p.rl_view(shown.clone(), t0);
        p.line_went();
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, wrong));
        // It goes with my last bet not answered, or before the spin.
        let mut p = start(&[9], Said::Nothing);
        p.rl_view(shown.clone(), t0);
        p.line_went();
        p.bet_answered(SeedAt::Roulette, 7, 9, Said::Unknown, t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, vec![]));
        let mut p = start(&[9], Said::Taken);
        p.line_went();
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (0, vec![]));
        // (With my last bet's seed in it, it's fair whatever wasn't said.)
        let mut p = start(&[4, 5], Said::Nothing);
        p.line_went();
        p.rl_view(shown.clone(), t0);
        p.pump(t0 + SEEDS_NOTED);
        assert_eq!(comes_to(p), (1, vec![]));
        // Up again before the answer to my bet's been noted: the seed goes with my seat, and the answer brings nothing back. The spin's neither right nor wrong
        // (a house could say I'd stood up for a moment, and make it without my seed).
        let mut p = PokerState::default();
        p.rl_view(before.clone(), t0);
        p.bet_sent(SeedAt::Roulette, 7, coming, 9, [9; 32], false);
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
                    p.bet_sent(SeedAt::Roulette, 7, Coming { no: spin, print: t.view(None, now).commit }, *nth, seed, false);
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
        let coming = Coming { no: 5, print: p.rl.as_ref().unwrap().view.commit };
        p.bet_sent(SeedAt::Roulette, 7, coming, 99, [99; 32], false);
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

    /// A round with my seed in it is made of the fingerprint I put my bet down on, or it's no round to say "✓" of: whatever the house shows me in between, however
    /// often it cuts the line, and whichever number it says it's of. (The fingerprints were kept with the table on the screen. An outside reader, Dec 25.)
    #[test]
    fn a_round_is_made_of_what_i_bet_on() {
        let t0 = Instant::now();
        let (spin, before, shown) = spun(5);
        // (The one I saw as I bet, and the house has my seed now: the spin's made of another.)
        let seen = pyr_poker::net::RlView { commit: [1; 32], ..before.clone() };
        let bet = |no: u64, print: [u8; 32], seed: u8| {
            let mut p = PokerState::default();
            p.rl_view(seen.clone(), t0);
            p.bet_sent(SeedAt::Roulette, 7, Coming { no, print }, 1, [seed; 32], false);
            p.bet_answered(SeedAt::Roulette, 7, 1, Said::Taken, t0);
            p
        };
        let after = |mut p: PokerState| {
            p.rl_view(shown.clone(), t0);
            p.pump(t0 + ANSWERS_COME);
            comes_to(p)
        };
        let caught = (0, vec![format!("Roulette table: spin {spin}: the house showed a different fingerprint before the ball went")]);
        assert_eq!(after(bet(spin, [1; 32], 5)), caught);
        // Another table's view in between, and mine as if I'd just come.
        let mut p = bet(spin, [1; 32], 5);
        p.rl_view(pyr_poker::net::RlView { id: 8, ..before.clone() }, t0);
        assert_eq!(after(p), caught);
        // The line cut, and a number from before shown as it's back; or cut twice, and the other fingerprint between.
        let nothing = (0, vec![]);
        let mut p = bet(spin, [1; 32], 5);
        p.line_went();
        p.rl_view(pyr_poker::net::RlView { spin_no: 0, commit: [2; 32], ..before.clone() }, t0);
        assert_eq!(after(p), nothing);
        let mut p = bet(spin, [1; 32], 5);
        p.line_went();
        p.rl_view(before.clone(), t0);
        p.line_went();
        assert_eq!(after(p), nothing);
        // A number left out: my bet was for the one before, and this one has its seed; or hasn't.
        assert_eq!(after({ let mut p = bet(spin - 1, [1; 32], 5); p.rl = None; p }), nothing);
        assert_eq!(after({ let mut p = bet(spin - 1, [1; 32], 9); p.rl = None; p }), nothing);
        // What I bet on, and nothing in between that matters: it's fair, though the line went and the number had another before that.
        let mut p = PokerState::default();
        p.rl_view(seen, t0);
        p.line_went();
        p.rl_view(before.clone(), t0);
        p.bet_sent(SeedAt::Roulette, 7, Coming { no: spin, print: before.commit }, 1, [5; 32], false);
        p.bet_answered(SeedAt::Roulette, 7, 1, Said::Taken, t0);
        assert_eq!(after(p), (1, vec![]));
    }

    /// Where the house isn't told which round a bet's for, it can't say whenever it likes that it came too late, and have its "✓" for the next: it had my seed before
    /// it showed what that would be made of.
    #[test]
    fn too_late_is_no_excuse() {
        let t0 = Instant::now();
        let seeds = vec![(0u8, "07".repeat(32))];
        let sent = || {
            let mut m = MySeeds::default();
            m.sent(5, [1; 32], 1, [7; 32], false);
            m
        };
        // It had taken it, and the round went by without me: neither that one nor the next is anything to go by.
        let mut m = sent();
        m.answered(1, Said::Taken);
        m.not_in(5);
        assert_eq!(m.shown(5, [1; 32], &[], false, t0), Comes::Unknown);
        assert_eq!(m.seat_in(&seeds), Some(0), "the hand's mine all the same");
        assert_eq!(m.shown(6, [2; 32], &seeds, false, t0), Comes::Unknown);
        assert_eq!(m.shown(7, [3; 32], &[], false, t0), Comes::Fair, "and there it ends");
        // It hadn't said: it's for the next, and has to be in it.
        for with in [true, false] {
            let mut m = sent();
            m.not_in(5);
            assert_eq!(m.shown(5, [1; 32], &[], false, t0), Comes::Fair);
            m.answered(1, Said::Taken);
            let now = m.shown(6, [2; 32], if with { &seeds } else { &[] }, false, t0);
            let then = m.settle(t0 + ANSWERS_COME);
            assert_eq!((now, then), if with { (Comes::Unknown, vec![]) } else { (Comes::Later, vec![(6, Comes::Without)]) });
        }
        // However long an evening is, what's remembered of it isn't.
        let mut m = MySeeds::default();
        for n in 1..=2_000u64 {
            m.sent(n, [1; 32], n, [n as u8; 32], false);
            m.answered(n, Said::Taken);
            m.shown(n, [1; 32], &[], false, t0);
            m.settle(t0 + ANSWERS_COME);
            m.tidy(n);
        }
        assert!(m.bets.len() <= SEEDS_KEPT.0 as usize && m.waiting.is_empty(), "{}", m.bets.len());
    }

    /// Chips down, a click on a text channel, and back at the table: the house gave them back as I went, and told a Pyr that wasn't looking any more. The round
    /// that was made since is an honest one, without my seed as it is.
    #[test]
    fn a_table_left_with_a_bet_down_is_come_back_to() {
        use pyr_poker::net::{BjStage, RlView};
        let t0 = Instant::now();
        let (spin, before, shown) = spun(5);
        let bet = || {
            let mut p = PokerState::default();
            p.rl_view(before.clone(), t0);
            p.bet_sent(SeedAt::Roulette, 7, Coming { no: spin, print: before.commit }, 9, [9; 32], false);
            p.bet_answered(SeedAt::Roulette, 7, 9, Said::Taken, t0);
            p
        };
        // (Nothing said of my seat, it's still mine, as far as anybody's told me: then it's without my seed for no reason.)
        for (said_so, of) in [(true, vec![]), (false, vec![format!("Roulette table: spin {spin}: my Pyr's seed wasn't used")])] {
            let mut p = bet();
            p.left_table(SeedAt::Roulette, 7, 1);
            if said_so {
                p.rl_view(RlView { my_seat: None, ..before.clone() }, t0);
            }
            assert!(p.rl.is_none(), "it's off the screen");
            p.back_at_table(SeedAt::Roulette, 7, 2);
            p.rl_view(shown.clone(), t0);
            p.pump(t0 + SEEDS_NOTED);
            assert_eq!(comes_to(p), (0, of), "{said_so}");
        }
        // The same at blackjack, with somebody else there to be dealt to.
        let mut rng = Stream::new(fair::seed_from(6));
        let mut t = pyr_poker::bjroom::BjRoom::new(2, "Test", 10, 1_000, 0, &mut rng);
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        t.sit("bo", "Bo", Default::default(), 1, 0).unwrap();
        let mut p = PokerState::default();
        let coming = t.view(Some("me"), 0);
        p.bj_view(coming.clone(), t0);
        p.bet_sent(SeedAt::Blackjack, 2, Coming { no: coming.round_no, print: coming.commit }, 1, [7; 32], false);
        t.bet("me", 50, [7; 32], 0).unwrap();
        p.bet_answered(SeedAt::Blackjack, 2, 1, Said::Taken, t0);
        p.left_table(SeedAt::Blackjack, 2, 3);
        t.leave("me", 100);
        p.bj_view(t.view(Some("me"), 100), t0);
        t.bet("bo", 50, [8; 32], 200).unwrap();
        let mut now = 200;
        while t.view(None, now).stage != BjStage::Settled {
            now += 250;
            t.tick(now, &mut rng);
            assert!(now < 3_600_000);
        }
        p.back_at_table(SeedAt::Blackjack, 2, 4);
        p.bj_view(t.view(Some("me"), now), t0);
        p.pump(t0 + ANSWERS_COME);
        assert_eq!(comes_to(p), (0, vec![]));
        // The answer to the click that opened it can come after the one that left it: that doesn't bring it back.
        let mut p = bet();
        p.left_table(SeedAt::Roulette, 7, 5);
        p.back_at_table(SeedAt::Roulette, 7, 4);
        p.rl_view(before.clone(), t0);
        assert!(p.rl.is_none());
        // And a server that's been started again counts its tables from one again: its seventh isn't the one I left.
        p.line_went();
        p.rl_view(before.clone(), t0);
        assert!(p.rl.is_some());
    }

    /// Craps: my chips stay on the layout from roll to roll. One that's made with a seed of mine sent for it is checked; one with none is the house's alone: it
    /// isn't counted with those, and nothing's said against it.
    #[test]
    fn a_roll_with_my_chips_riding_is_checked_by_a_seed_of_mine() {
        use pyr_poker::casino::craps::Bets;
        use pyr_poker::crapsroom::CrapsRoom;
        use pyr_poker::net::CrapsStage;
        let t0 = Instant::now();
        let mut rode = [0; 2];
        for with in [true, false] {
            for from in 0..12 {
                let mut rng = Stream::new(fair::seed_from(from));
                let mut t = CrapsRoom::new(4, "Test", 10, 1_000, 0, &mut rng);
                t.sit("me", "Me", Default::default(), 0, 0).unwrap();
                let mut p = PokerState::default();
                let (mut now, mut nth, mut checked) = (0, 0, 0);
                t.tick(now, &mut rng);
                // (A bet to begin with, and then whatever's left of it.)
                for roll in 0..5 {
                    while t.view(None, now).stage != CrapsStage::Betting {
                        now += 250;
                        t.tick(now, &mut rng);
                    }
                    let v = t.view(Some("me"), now);
                    p.craps_view(v.clone(), t0);
                    let mine = v.seats[0].as_ref().unwrap().bets.clone();
                    let bets = if roll == 0 { Bets { pass: 100, ..Bets::default() } } else { mine };
                    if bets.total() == 0 {
                        break;
                    }
                    let sent = roll == 0 || with;
                    if sent {
                        nth += 1;
                        let seed = [nth as u8 + 1; 32];
                        p.bet_sent(SeedAt::Craps, 4, Coming { no: v.roll_no, print: v.commit }, nth, seed, false);
                        t.place("me", bets, seed, false, now).unwrap();
                        p.bet_answered(SeedAt::Craps, 4, nth, Said::Taken, t0);
                        p.craps_view(t.view(Some("me"), now), t0);
                    }
                    while t.view(None, now).roll_no == v.roll_no {
                        now += 250;
                        t.tick(now, &mut rng);
                        assert!(now < 3_600_000);
                    }
                    p.craps_view(t.view(Some("me"), now), t0);
                    p.pump(t0 + ANSWERS_COME);
                    checked += u64::from(sent);
                    rode[usize::from(with)] += u32::from(roll > 0);
                    assert_eq!((p.casino.checked, p.casino.problems.clone()), (checked, vec![]), "roll {roll} with my seed: {sent}");
                }
            }
        }
        assert!(rode.iter().all(|n| *n > 5), "{rode:?}");
    }

    /// Between my bet and the end of its round I'm in one, at blackjack and at dominó; not while I bet, nor once it's over, nor when it's others who play.
    #[test]
    fn a_round_of_mine_is_one_im_in() {
        use pyr_poker::bjroom::BjRoom;
        use pyr_poker::casino::domino::Kind;
        use pyr_poker::domroom::DomRoom;
        use pyr_poker::net::{BjStage, DomStage};
        let (mut rng, t0) = (Stream::new(fair::seed_from(4)), Instant::now());
        // Cards: I bet, Ann watches.
        let mut t = BjRoom::new(2, "Test", 10, 1_000, 0, &mut rng);
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        let (mut mine, mut anns) = (PokerState::default(), PokerState::default());
        let mut now = 0;
        t.bet("me", 50, [7; 32], 0).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        while !seen.contains("Settled") {
            let v = t.view(Some("me"), now);
            let stage = v.stage;
            mine.bj_view(v, t0);
            anns.bj_view(t.view(Some("ann"), now), t0);
            assert_eq!((mine.in_a_round(), anns.in_a_round()), (stage == BjStage::Playing, false), "{stage:?}");
            seen.insert(format!("{stage:?}"));
            now += 250;
            t.tick(now, &mut rng);
            assert!(now < 3_600_000);
        }
        assert!(seen.contains("Playing") && seen.contains("Betting"), "{seen:?}");
        // Tiles: I'm in, Bo sits and isn't.
        let mut t = DomRoom::new(1, "Test", Kind::Solo, 10, 0, &mut rng);
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        t.sit("bo", "Bo", Default::default(), 1, 0).unwrap();
        t.ready("me", 10, [1; 32], 0).unwrap();
        let (mut mine, mut bos) = (PokerState::default(), PokerState::default());
        let (mut now, mut played) = (0, false);
        loop {
            let v = t.view(Some("me"), now);
            let stage = v.stage;
            mine.dom_view(v, t0);
            bos.dom_view(t.view(Some("bo"), now), t0);
            assert_eq!((mine.in_a_round(), bos.in_a_round()), (stage == DomStage::Playing, false), "{stage:?}");
            played |= stage == DomStage::Playing;
            if stage == DomStage::Settled {
                break;
            }
            now += 250;
            t.tick(now, &mut rng);
            assert!(now < 36_000_000);
        }
        assert!(played);
    }

    /// What lies on a blackjack table as its round's over is what's played again: other cards there than the house's own record has are found out.
    #[test]
    fn the_cards_on_the_table_are_the_ones_that_are_checked() {
        use pyr_poker::bjroom::BjRoom;
        use pyr_poker::net::BjStage;
        let (mut rng, t0) = (Stream::new(fair::seed_from(4)), Instant::now());
        let mut t = BjRoom::new(2, "Test", 10, 1_000, 0, &mut rng);
        t.sit("me", "Me", Default::default(), 0, 0).unwrap();
        let before = t.view(Some("me"), 0);
        t.bet("me", 50, [7; 32], 0).unwrap();
        let mut now = 0;
        while t.view(None, now).stage != BjStage::Settled {
            now += 250;
            t.tick(now, &mut rng);
            assert!(now < 3_600_000);
        }
        let over = t.view(Some("me"), now);
        let at = |shown: pyr_poker::net::BjView| {
            let mut p = PokerState::default();
            p.bj_view(before.clone(), t0);
            p.bet_sent(SeedAt::Blackjack, 2, Coming { no: before.round_no, print: before.commit }, 1, [7; 32], false);
            p.bet_answered(SeedAt::Blackjack, 2, 1, Said::Taken, t0);
            p.bj_view(shown.clone(), t0);
            p.bj_view(shown, t0);
            p
        };
        let hands = |p: &PokerState| p.casino.stats.values().map(|s| s.rounds).sum::<u64>();
        let p = at(over.clone());
        assert_eq!((p.casino.checked, p.casino.problems.len(), hands(&p)), (1, 0, 1), "{:?}", p.casino.problems);
        // The dealer with another card; and a hand of mine with one.
        for mine in [false, true] {
            let mut lied = over.clone();
            let round = lied.round.as_mut().unwrap();
            let card = if mine { &mut round.seats[0].hands[0].cards[0] } else { &mut round.dealer[0] };
            *card = Card::new((card.rank() + 1) % 13, card.suit());
            let p = at(lied.clone());
            assert_eq!(comes_to(p), (0, vec![format!("Blackjack table: round {}: what was on the table isn't what the house says was played", before.round_no)]), "{mine}");
            // (Shown right, and then not.)
            let mut p = at(over.clone());
            p.bj_view(lied, t0);
            assert_eq!(p.casino.problems, [format!("Blackjack table: round {}: what the house shows of it isn't what it had shown", before.round_no)]);
        }
        // Opened again once it's over (I'd left with the hand still going): it's checked, and not in my numbers here, where it may be already.
        let mut p = PokerState::default();
        p.bj_view(before.clone(), t0);
        p.bet_sent(SeedAt::Blackjack, 2, Coming { no: before.round_no, print: before.commit }, 1, [7; 32], false);
        p.bet_answered(SeedAt::Blackjack, 2, 1, Said::Taken, t0);
        p.left_table(SeedAt::Blackjack, 2, next_click());
        p.bj_view(before.clone(), t0);
        assert!(p.bj.is_none(), "what comes after I've left doesn't bring it back");
        p.back_at_table(SeedAt::Blackjack, 2, next_click());
        p.bj_view(over, t0);
        assert_eq!((p.casino.checked, p.casino.problems.len(), hands(&p), p.bj.is_some()), (1, 0, 0, true));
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
        p.bet_sent(SeedAt::Domino, 3, Coming { no: first, print: t.view(None, now).commit }, 1, [7; 32], false);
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
        // (Neither right nor wrong: the house had my seed before it showed what that hand would be made of.)
        assert_eq!((p.casino.checked, p.casino.problems.clone()), (1, vec![]));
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
            p.bet_sent(SeedAt::Domino, 3, Coming { no: t.view(None, 0).round_no, print: t.view(None, 0).commit }, 1, mine, false);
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
        let made_of = shown.last.as_ref().map(|l| Coming { no: l.round, print: l.commit }).unwrap();
        let opened = |shown: pyr_poker::net::DomView| {
            let mut p = PokerState::default();
            p.bet_sent(SeedAt::Domino, 3, made_of, 1, [1; 32], false);
            p.bet_answered(SeedAt::Domino, 3, 1, Said::Taken, t0);
            p.dom_view(shown, t0);
            p
        };
        let again = opened(shown.clone());
        assert_eq!((mine(&again), again.casino.checked, again.casino.problems.len()), (0, 1, 0));
        // (Another line of tiles on the table than was played; and another pot.)
        for pot in [false, true] {
            let mut lied = shown.clone();
            if pot { lied.result.as_mut().unwrap().pot += 10 } else { drop(lied.hand.as_mut().unwrap().chain.pop()) }
            assert_eq!(comes_to(opened(lied)), (0, vec![format!("Dominó table: hand {}: what was on the table isn't what the house says was played", made_of.no)]));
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
        p.bet_sent(SeedAt::Domino, 3, Coming { no: first + 1, print: t.view(None, now).commit }, 2, [7; 32], false);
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

    /// A Bomb Pot's wheel goes by the house's clock, as far off as my PC's may be; if I came after it was spun, there's only my PC's to go by.
    #[test]
    fn the_wheel_goes_by_the_houses_clock() {
        use pyr_poker::game::{Limit, Variant};
        use pyr_poker::net::{BombView, TourneyPhase, TourneyRules};
        let mine = pyr_proto::now_ms() as u64;
        let bomb = |spun: Option<u64>| BombView { fuse_ms: 180_000, multiplier: spun.map(|_| 5), spun_ms: spun, goes_off_ms: None, exploded: false };
        let view = |spun: Option<u64>| TourneyView {
            id: 4,
            rules: TourneyRules { name: String::new(), variant: Variant::Holdem, limit: Limit::NoLimit, seats: 5, stack: 500, buy_in: 100, min_players: 5, max_players: 5, start_ms: 0, level_ms: 1, levels: Vec::new(), late_levels: 0, added: 0, bomb: None, bounty: None },
            phase: TourneyPhase::Running,
            host: String::new(),
            entrants: Vec::new(),
            level: 0,
            next_level_ms: None,
            prize_pool: 0,
            payouts: Vec::new(),
            my_table: None,
            tables: Vec::new(),
            bomb: Some(bomb(spun)),
        };
        for (off, there) in [(-20_000i64, true), (9_000, true), (300, true), (-20_000, false)] {
            let house = (mine as i64 + off) as u64;
            let mut p = PokerState::default();
            if there {
                p.apply(ToApp::Tourney { view: view(None) }, Instant::now());
            }
            p.apply(ToApp::Tourney { view: view(Some(house)) }, Instant::now());
            let since = p.house_ms(4) as i64 - house as i64;
            let right = if there && off.abs() > 2_000 { 0 } else { -off };
            assert!((since - right).abs() < 1_500, "{off} ms off, there: {there}: {since} ms since it was spun");
        }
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
        let had = |chips: u64, at_tables: u64| RecordView { chips, at_tables, ..Default::default() };
        let told = |ps: &PokerState| ps.me.as_ref().map(|m| (m.chips, m.at_tables));
        ps.apply(ToApp::Record { me: had(5_000, 1_000), gains: None }, t0);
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
        // What I have by then comes with it, and is told when the hand has been shown; how the lobby stands is told now, without that. What I win meanwhile at
        // another game is newer than either.
        ps.apply(ToApp::Record { me: had(5_000, 2_000), gains: Some(GainsView::default()) }, t0);
        // (Who's been taken out of the casino's cast is, too.)
        let out = pyr_poker::roster::Cast::without(["fox"]);
        ps.apply(ToApp::Lobby { tables: Vec::new(), me: had(5_000, 2_000), face: String::new(), cast: out }, t0);
        assert_eq!((told(&ps), ps.lobby.as_ref().map(Vec::len)), (Some((5_000, 1_000)), Some(0)));
        let all = pyr_poker::roster::Roster::default().everybody().len();
        assert!(ps.cast.is_out("fox") && ps.cast.playable("fox").is_none() && ps.cast.everybody().len() == all - 1);
        ps.casino.open = true;
        ps.apply(ToApp::Casino { res: pyr_poker::net::CasinoRes::Craps { table: Default::default(), chips: 7_000 } }, t0);
        assert_eq!((told(&ps), ps.gains.new_since(&mut 0).len()), (Some((7_000, 1_000)), 0));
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
        assert_eq!((told(&ps), ps.gains.new_since(&mut 0).len(), ps.later.len()), (Some((7_000, 2_000)), 1, 0), "and what I have by it");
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
