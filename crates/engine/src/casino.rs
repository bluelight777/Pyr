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
    /// Those of them that I'd asked for a round with, played or refused or lost: the house's word for one that was on its way is anybody's again when this changes (0.16.31). (What I say in the middle of one is
    /// answered with a round as well. That isn't one of them: `Engine::poker`.)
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
    /// The last round of mine that waited on each: its number and its fingerprint. (It's checked by that whenever I hear how it came out, though it waits there no more, and though the house has promised
    /// another for a round of that number since its server was started again.)
    pub waited: BTreeMap<u8, (u64, [u8; 32])>,
    pub kept: BTreeMap<show::KeptAt, u64>,
    /// And those of its jackpots that grow with everybody's spins (Fortune of Asgard's), by machine and bet: how many have been made since each was last taken.
    pub pots: BTreeMap<(u8, u64), show::Since>,
    /// Those of its machines that aren't played by their first numbers any more, and by which they are ([`Self::plays_as_mine`]).
    pub numbers: BTreeMap<u8, u16>,
    /// How many times I've been told how everything stands here.
    pub views: u64,
}

impl CasinoLive {
    fn remember(&mut self, nonce: u64, commit: [u8; 32]) {
        // (It counts from the first anew: its server's been started again since. What I'd been shown till then was for rounds that are over, or that wait; and once there were two hundred of those, each new
        // one was the lowest, and the first to be let go of: nothing was checked any more.)
        if nonce < self.nonce {
            self.shown.clear();
        }
        self.commit = Some(commit);
        self.nonce = nonce;
        self.shown.insert(nonce, commit);
        while self.shown.len() > 200 {
            let first = *self.shown.keys().next().unwrap();
            self.shown.remove(&first);
        }
    }

    /// Whether the house plays one of the new slots by the numbers this Pyr has for it: less, if the house's are older than mine; greater, if they're newer.
    pub fn plays_as_mine(&self, machine: u8) -> std::cmp::Ordering {
        self.numbers.get(&machine).copied().unwrap_or(1).cmp(&show::numbers(machine))
    }

    /// The fingerprint a round's to be checked by: the one I was shown for its number, or, on one of the new slots, that of the round of mine that waited there. (That one may be from before the
    /// server was started again, and it counts its rounds from the first anew then.) It's the round's own if either is; if neither is, the house has some explaining to do.
    fn promised(&self, round: &RoundView) -> Option<[u8; 32]> {
        let waited = if let casino::Outcome::Show(o) = &round.outcome { self.waited.get(&o.bet.machine).filter(|w| w.0 == round.nonce) } else { None };
        let all = [waited.map(|w| w.1), self.shown.get(&round.nonce).copied()];
        all.iter().flatten().find(|c| **c == round.commit).or(all.iter().flatten().next()).copied()
    }

    pub fn apply(&mut self, res: CasinoRes) {
        if !matches!(res, CasinoRes::BigWin { .. } | CasinoRes::Jackpot { .. } | CasinoRes::Stats { .. } | CasinoRes::Cheered { .. }) {
            self.answers += 1;
        }
        match res {
            CasinoRes::State { view } => {
                self.open = true;
                self.views += 1;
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
                self.waited.extend(self.shows.iter().map(|(n, o)| (*n, (o.nonce, o.commit))));
                self.kept = view.kept.into_iter().map(|(m, b, w, n)| ((m, b, w), n)).collect();
                self.pots = view.pots.into_iter().map(|(m, b, s)| ((m, b), s)).collect();
                self.numbers = view.numbers.into_iter().collect();
                self.busy = false;
            }
            CasinoRes::Round { round } => {
                let round = *round;
                // (One that's told once more, and that I've had: how things stand is all that's new in it.)
                let had = round.again && self.rounds.iter().any(|r| r.commit == round.commit);
                match self.promised(&round).filter(|_| !had) {
                    Some(c) => match casino::verify(&c, &round.server_seed, &round.client_seed, round.nonce, &round.outcome) {
                        Ok(()) => self.checked += 1,
                        Err(e) => self.problems.push(format!("Round {}: {e}", round.nonce)),
                    },
                    // (A round from before this Pyr opened the casino: nothing to check it by.)
                    None => {}
                }
                // One of the new slots': what its parts were told by has to be what follows from the seed that's shown now.
                if let casino::Outcome::Show(o) = &round.outcome {
                    // (Another of mine may wait there by now, if this one's told late.)
                    if let Some(open) = self.shows.get(&o.bet.machine).filter(|open| open.commit == round.commit).cloned() {
                        self.shows.remove(&o.bet.machine);
                        let all = casino::round_seed(&round.server_seed, &round.client_seed, casino::Game::Reels, round.nonce);
                        let same = open.seeds.iter().enumerate().all(|(n, s)| *s == show::to_hex(&show::part_seed(&all, n as u32)));
                        if !same || !o.said.starts_with(&open.said) || open.bet != o.bet {
                            self.problems.push(format!("Round {}: the house told a part of it otherwise than it came out", round.nonce));
                        }
                    }
                    if !had {
                        if o.keeps > 0 { self.kept.insert(o.bet.keeps_at(), o.keeps) } else { self.kept.remove(&o.bet.keeps_at()) };
                    }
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
                self.busy = false;
                if had {
                    return;
                }
                // (Told once more, it's been counted: the statistics have come since with it in them, or come with the next that are asked for.)
                if !round.again {
                    pyr_poker::progress::count_casino(self.stats.entry(round.outcome.stats_key()).or_default(), &round.outcome);
                }
                self.rounds.push_back(round);
                while self.rounds.len() > ROUNDS_KEPT {
                    self.rounds.pop_front();
                }
                self.round_seq += 1;
            }
            CasinoRes::Blackjack { view, chips, next_commit, next_nonce } => {
                self.blackjack = Some(view);
                self.chips = chips;
                self.remember(next_nonce, next_commit);
                self.busy = false;
            }
            CasinoRes::Show { open, chips, next_commit, next_nonce, pots } => {
                self.pots.extend(pots.map(|(m, b, s)| ((m, b), s)));
                // (A round's never told under another's fingerprint. One that waited already is the one it was, whatever the house has promised for a round of that number since it was started again.)
                let waited = self.shows.get(&open.bet.machine).is_some_and(|o| (o.nonce, o.commit) == (open.nonce, open.commit));
                if !waited && self.shown.get(&open.nonce).is_some_and(|c| *c != open.commit) {
                    self.problems.push(format!("Round {}: the house's seed isn't the one it promised before the round", open.nonce));
                }
                self.waited.insert(open.bet.machine, (open.nonce, open.commit));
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

#[cfg(test)]
mod tests {
    use super::*;

    const SEAT: show::Bet = show::Bet { machine: show::FIRST, bet: 100, play: 2, kept: 0 };

    /// A round of Zeus' that's bought, of a house with these seeds: as it waits for a word, and as it's over once that's said.
    fn round(house: [u8; 32], nonce: u64, chips: u64) -> (show::Open, RoundView) {
        let (mine, commit) = ([7; 32], casino::commit(&house));
        let all = casino::round_seed(&house, &mine, casino::Game::Reels, nonce);
        let open = show::Open { bet: SEAT, nonce, commit, client_seed: mine, seeds: vec![show::to_hex(&show::part_seed(&all, 0))], said: vec![], since: None };
        let o = show::Outcome::of(&SEAT, &all, &[1]).unwrap().unwrap();
        let chips = chips + o.paid;
        let over = RoundView {
            nonce,
            commit,
            server_seed: house,
            client_seed: mine,
            outcome: casino::Outcome::Show(o),
            next_commit: casino::commit(&[99; 32]),
            next_nonce: nonce + 1,
            chips,
            jackpot: 5,
            craps: None,
            pots: None,
            again: false,
        };
        (open, over)
    }

    fn told(c: &mut CasinoLive, open: &show::Open, next: ([u8; 32], u64)) {
        c.apply(CasinoRes::Show { open: Box::new(open.clone()), chips: 0, next_commit: next.0, next_nonce: next.1, pots: None });
    }

    /// (Dec 29) The house counts its rounds from the first anew whenever its server's started: a round of mine that waited all the while is checked by its own fingerprint, and not by the one there's been
    /// since for a round of the same number. One that comes out under any other is found out as ever.
    #[test]
    fn a_round_from_before_the_server_was_started_again() {
        let (open, over) = round([1; 32], 5, 1_000);
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &open, (casino::commit(&[2; 32]), 6));
        assert_eq!((c.shows.len(), &c.problems[..]), (1, &[][..]));
        // Started again: round 5 comes round once more, under another seed.
        c.remember(5, casino::commit(&[3; 32]));
        // (It's told again as it stood, whatever was said meanwhile.)
        told(&mut c, &open, (casino::commit(&[4; 32]), 6));
        c.apply(CasinoRes::Round { round: Box::new(over.clone()) });
        assert_eq!((c.checked, &c.problems[..], c.shows.len(), c.rounds.len()), (1, &[][..], 0, 1));
        // The same, and my last word was heard as my connection went: it waits no more once I'm back, and its end's told when I ask what's become of it.
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &open, (casino::commit(&[2; 32]), 6));
        c.remember(5, casino::commit(&[3; 32]));
        c.shows.clear();
        c.apply(CasinoRes::Round { round: Box::new(RoundView { again: true, ..over.clone() }) });
        assert_eq!((c.checked, &c.problems[..], c.rounds.len()), (1, &[][..], 1), "it's the one that waited");
        // Another round under that number: the one I was shown, or it's said.
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &round([8; 32], 5, 1_000).0, (casino::commit(&[2; 32]), 6));
        assert_eq!(c.problems.len(), 1, "it isn't the seed it promised");
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &open, (casino::commit(&[2; 32]), 6));
        c.apply(CasinoRes::Round { round: Box::new(round([8; 32], 5, 1_000).1) });
        assert_eq!((c.checked, c.problems.len()), (0, 1), "it isn't the round that waited");
        assert_eq!(c.shows.len(), 1, "that one still does, as far as I know");
    }

    /// (Dec 29) I've played for hours, and the house starts again and counts from the first: what it promises from then on is what I check by, from the first round on. (I held two hundred from before, all of
    /// higher numbers: of those of the new ones each was let go of at once, and nothing was checked till it had come as far.)
    #[test]
    fn its_promises_are_kept_however_often_it_starts_again() {
        let mut c = CasinoLive::default();
        for n in 1..=400u64 {
            c.remember(n, casino::commit(&[n as u8; 32]));
        }
        assert_eq!(c.shown.len(), 200);
        let (open, over) = round([1; 32], 3, 1_000);
        for n in 1..3u64 {
            c.remember(n, casino::commit(&[70; 32]));
        }
        c.remember(3, open.commit);
        c.apply(CasinoRes::Round { round: Box::new(over) });
        assert_eq!((c.checked, &c.problems[..]), (1, &[][..]));
        // And one that isn't what was promised is found out.
        c.apply(CasinoRes::Round { round: Box::new(round([9; 32], 4, 1_000).1) });
        assert_eq!((c.checked, c.problems.len()), (1, 1));
    }

    /// (Dec 29) The end of a round, told once more because its answer went with my connection: it's checked and it's in my history, once; its chips are what I have; and nothing's counted twice.
    #[test]
    fn a_round_thats_told_once_more() {
        let (open, over) = round([1; 32], 5, 1_000);
        let again = |chips| CasinoRes::Round { round: Box::new(RoundView { again: true, chips, ..over.clone() }) };
        // I'd never had it.
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &open, (casino::commit(&[2; 32]), 6));
        c.busy = true;
        c.apply(again(777));
        assert_eq!((c.checked, &c.problems[..], c.shows.len(), c.rounds.len(), c.round_seq), (1, &[][..], 0, 1, 1));
        assert_eq!((c.chips, c.busy, c.stats.len()), (777, false, 0), "the house counted it when it was over");
        // And I had.
        let mut c = CasinoLive::default();
        c.remember(5, open.commit);
        told(&mut c, &open, (casino::commit(&[2; 32]), 6));
        c.apply(CasinoRes::Round { round: Box::new(over.clone()) });
        let kept = c.kept.clone();
        c.kept.insert(SEAT.keeps_at(), 44);
        c.apply(again(888));
        assert_eq!((c.checked, c.rounds.len(), c.round_seq, c.chips), (1, 1, 1, 888));
        assert_eq!((kept.len(), c.kept[&SEAT.keeps_at()]), (0, 44), "what's kept there has changed since");
        assert_eq!(c.stats.values().map(|s| s.rounds).sum::<u64>(), 1);
        // Another of mine waits there by now: it still does.
        let next = round([6; 32], 9, 0).0;
        told(&mut c, &next, (casino::commit(&[2; 32]), 10));
        c.apply(again(999));
        assert_eq!((c.shows.get(&show::FIRST), &c.problems[..]), (Some(&next), &[][..]));
    }

    /// (Dec 29) A house that plays a machine by other numbers than mine says so, and one that doesn't says nothing.
    #[test]
    fn whose_numbers_are_newer() {
        use std::cmp::Ordering::*;
        let mut c = CasinoLive::default();
        assert!((show::FIRST..).take(show::MACHINES.len()).all(|n| c.plays_as_mine(n) == Equal || show::numbers(n) > 1));
        c.numbers.insert(show::FIRST, show::numbers(show::FIRST) + 1);
        assert_eq!(c.plays_as_mine(show::FIRST), Greater);
        c.numbers.insert(show::FIRST, 0);
        assert_eq!(c.plays_as_mine(show::FIRST), Less);
    }
}
