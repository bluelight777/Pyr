//! Pyr Casino as this Pyr sees it on a server: my chips there, the house's fingerprint for my
//! next round, the jackpot, big wins, my blackjack hand and craps table, and every round that
//! came back, each one checked (this Pyr plays it again from the seeds and compares).

use std::collections::{BTreeMap, VecDeque};

use pyr_poker::casino::{self, blackjack, craps, show};
use pyr_poker::net::{BigWin, CasinoRes, GameStats, RoundView};
use pyr_poker::progress::CasinoStats;

/// Rounds kept for the history panes.
pub const ROUNDS_KEPT: usize = 80;

#[derive(Clone, Debug, Default)]
pub struct CasinoLive {
    /// The casino's state came (it's open on this server).
    pub open: bool,
    pub chips: u64,
    /// The fingerprint of the house's seed for my next round, and the round's number.
    pub commit: Option<[u8; 32]>,
    pub nonce: u64,
    /// Every fingerprint the house showed me, by round (each round is checked against the one
    /// shown before it).
    pub shown: BTreeMap<u64, [u8; 32]>,
    pub jackpot: u64,
    pub friday_ms: u64,
    pub friday_prize: u64,
    /// Newest first.
    pub big_wins: Vec<BigWin>,
    /// Big wins heard since I opened the casino (the app shows each once).
    pub big_win_seq: u64,
    pub blackjack: Option<blackjack::View>,
    pub craps: craps::Table,
    pub stats: BTreeMap<String, CasinoStats>,
    /// Rounds that came back, oldest first, and how many have come altogether.
    pub rounds: VecDeque<RoundView>,
    pub round_seq: u64,
    /// Rounds this Pyr played again and found exactly as the house said; and any that weren't.
    pub checked: u64,
    pub problems: Vec<String>,
    /// A request is on its way (the app waits before the next).
    pub busy: bool,
    /// Answers to my requests (or refusals) so far: the app's wait is over when it changes.
    pub answers: u64,
    /// The rounds among them, played or refused: the house's word for one that was on its way is anybody's again when this changes (0.16.31).
    pub turns: u64,
    /// Games' statistics, as last asked for (by statistics key).
    pub game_stats: BTreeMap<String, GameStats>,
    /// Ember Dragon: my dragon's growth at each bet, and the jackpots' pools (0.12.0 servers).
    pub dragon: Option<pyr_poker::net::DragonView>,
    /// Reel Row's progressive jackpots (0.13.0 servers): each machine's pool, as last seen.
    pub row_pools: BTreeMap<u8, u64>,
    /// How many are playing each game now, by statistics key (0.13.4 servers; none for the games
    /// nobody is).
    pub playing: BTreeMap<String, u32>,
    /// And who they are (0.16.29 servers): user ids, whoever played last first.
    pub here: BTreeMap<String, Vec<String>>,
    /// Congrats! and drinks for my big wins (0.13.7): who, a drink or not, its chips; and how
    /// many have come altogether (the app tells me of each once).
    pub cheered: Vec<(String, bool, u64)>,
    pub cheered_seq: u64,
    /// My own Congrats! and drinks the house passed on: by the win's cheer, (congrats, drink).
    pub cheers_sent: BTreeMap<u64, (bool, bool)>,
    /// The new slots (0.18): my rounds that wait for me to say how they go on, by machine, and how many times the house has said so; and what each machine keeps for me,
    /// by whose it is.
    pub shows: BTreeMap<u8, show::Open>,
    pub show_seq: u64,
    pub kept: BTreeMap<show::KeptAt, u64>,
    /// And those of its jackpots that grow with everybody's spins (Fortune of Asgard's), by machine and bet: how many have been made since each was last taken.
    pub pots: BTreeMap<(u8, u64), show::Since>,
}

impl CasinoLive {
    fn remember(&mut self, nonce: u64, commit: [u8; 32]) {
        self.commit = Some(commit);
        self.nonce = nonce;
        self.shown.insert(nonce, commit);
        while self.shown.len() > 200 {
            let first = *self.shown.keys().next().unwrap();
            self.shown.remove(&first);
        }
    }

    pub fn apply(&mut self, res: CasinoRes) {
        if !matches!(res, CasinoRes::BigWin { .. } | CasinoRes::Jackpot { .. } | CasinoRes::Stats { .. } | CasinoRes::Cheered { .. }) {
            self.answers += 1;
        }
        self.turns += u64::from(matches!(res, CasinoRes::Round { .. } | CasinoRes::Show { .. }));
        match res {
            CasinoRes::State { view } => {
                self.open = true;
                self.chips = view.chips;
                self.remember(view.nonce, view.commit);
                self.jackpot = view.jackpot;
                self.friday_ms = view.friday_ms;
                self.friday_prize = view.friday_prize;
                self.big_wins = view.big_wins;
                self.blackjack = view.blackjack;
                self.craps = view.craps;
                self.stats = view.stats;
                if view.dragon.is_some() {
                    self.dragon = view.dragon;
                }
                self.row_pools = view.row_pools.into_iter().collect();
                self.playing = view.playing.into_iter().collect();
                self.here = view.here.into_iter().collect();
                self.shows = view.shows.into_iter().map(|o| (o.bet.machine, o)).collect();
                self.kept = view.kept.into_iter().map(|(m, b, w, n)| ((m, b, w), n)).collect();
                self.pots = view.pots.into_iter().map(|(m, b, s)| ((m, b), s)).collect();
                self.busy = false;
            }
            CasinoRes::Round { round } => {
                let round = *round;
                match self.shown.get(&round.nonce) {
                    Some(c) => match casino::verify(c, &round.server_seed, &round.client_seed, round.nonce, &round.outcome) {
                        Ok(()) => self.checked += 1,
                        Err(e) => self.problems.push(format!("Round {}: {e}", round.nonce)),
                    },
                    // (A round from before this Pyr opened the casino: nothing to check it by.)
                    None => {}
                }
                // One of the new slots': what its parts were told by has to be what follows from the seed that's shown now.
                if let casino::Outcome::Show(o) = &round.outcome {
                    if let Some(open) = self.shows.remove(&o.bet.machine).filter(|open| open.nonce == round.nonce) {
                        let all = casino::round_seed(&round.server_seed, &round.client_seed, casino::Game::Reels, round.nonce);
                        let same = open.seeds.iter().enumerate().all(|(n, s)| *s == show::to_hex(&show::part_seed(&all, n as u32)));
                        if !same || !o.said.starts_with(&open.said) || open.bet != o.bet {
                            self.problems.push(format!("Round {}: the house told a part of it otherwise than it came out", round.nonce));
                        }
                    }
                    if o.keeps > 0 { self.kept.insert(o.bet.keeps_at(), o.keeps) } else { self.kept.remove(&o.bet.keeps_at()) };
                }
                self.chips = round.chips;
                self.jackpot = round.jackpot;
                self.pots.extend(round.pots.map(|(m, b, s)| ((m, b), s)));
                // A progressive machine's pool, as its round left it (back to its seed if won).
                if let casino::Outcome::Row(o) = &round.outcome
                    && o.pool > 0
                {
                    let won = o.bonus.as_ref().map(|b| b.top).unwrap_or(0);
                    self.row_pools.insert(o.machine, o.pool.saturating_sub(won).max(casino::reelrow::POOL_SEED));
                }
                if let casino::Outcome::Remaster(o) = &round.outcome
                    && o.pool > 0
                {
                    self.row_pools.insert(o.machine, o.pool.saturating_sub(o.pool_won()).max(casino::reelrow::POOL_SEED));
                }
                self.remember(round.next_nonce, round.next_commit);
                // Ember Dragon: the dragon's new growth, and the pools as the spin left them.
                if let casino::Outcome::Dragon(o) = &round.outcome {
                    let d = self.dragon.get_or_insert_with(|| pyr_poker::net::DragonView { growth: Default::default(), pools: casino::dragon::seed_pools() });
                    d.growth.insert(o.bet, o.growth_after);
                    d.pools = o.pools;
                    if let Some(r) = &o.respins {
                        for j in casino::dragon::Jackpot::ALL {
                            if r.pooled[j.index()] > 0 {
                                d.pools[j.index()] = d.pools[j.index()].saturating_sub(r.pooled[j.index()]).max(j.seed());
                            }
                        }
                    }
                }
                match round.outcome.game() {
                    casino::Game::Blackjack => self.blackjack = None,
                    casino::Game::Craps => {
                        if let Some(t) = &round.craps {
                            self.craps = t.clone();
                        }
                    }
                    _ => {}
                }
                pyr_poker::progress::count_casino(self.stats.entry(round.outcome.stats_key()).or_default(), &round.outcome);
                self.rounds.push_back(round);
                while self.rounds.len() > ROUNDS_KEPT {
                    self.rounds.pop_front();
                }
                self.round_seq += 1;
                self.busy = false;
            }
            CasinoRes::Blackjack { view, chips, next_commit, next_nonce } => {
                self.blackjack = Some(view);
                self.chips = chips;
                self.remember(next_nonce, next_commit);
                self.busy = false;
            }
            CasinoRes::Show { open, chips, next_commit, next_nonce, pots } => {
                self.pots.extend(pots.map(|(m, b, s)| ((m, b), s)));
                // (A round's never told under another's fingerprint.)
                if self.shown.get(&open.nonce).is_some_and(|c| *c != open.commit) {
                    self.problems.push(format!("Round {}: the house's seed isn't the one it promised before the round", open.nonce));
                }
                self.shows.insert(open.bet.machine, *open);
                self.show_seq += 1;
                self.chips = chips;
                self.remember(next_nonce, next_commit);
                self.busy = false;
            }
            CasinoRes::Craps { table, chips } => {
                self.craps = table;
                self.chips = chips;
                self.busy = false;
            }
            CasinoRes::BigWin { win } => {
                self.big_wins.insert(0, win);
                self.big_wins.truncate(30);
                self.big_win_seq += 1;
            }
            CasinoRes::Jackpot { pool, pots } => {
                self.jackpot = pool;
                self.pots.extend(pots.into_iter().map(|(m, b, s)| ((m, b), s)));
            }
            CasinoRes::Stats { view } => {
                self.game_stats.insert(view.key.clone(), view);
            }
            CasinoRes::Cheered { from, drink, chips, .. } => {
                self.cheered.push((from, drink, chips));
                let over = self.cheered.len().saturating_sub(20);
                self.cheered.drain(..over);
                self.cheered_seq += 1;
            }
            CasinoRes::CheerSent { cheer, drink } => {
                let e = self.cheers_sent.entry(cheer).or_default();
                if drink { e.1 = true } else { e.0 = true }
                while self.cheers_sent.len() > 50 {
                    self.cheers_sent.pop_first();
                }
            }
        }
    }

    /// The last round of a game.
    pub fn last(&self, game: casino::Game) -> Option<&RoundView> {
        self.rounds.iter().rev().find(|r| r.outcome.game() == game)
    }
}
