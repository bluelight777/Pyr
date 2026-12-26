use super::*;
use crate::fair::seed_from;
use crate::game::Rules;

fn room() -> Room {
    Room::new(1, "Test", "alice", Rules::holdem(5, 10, 6), BuyIn::default()).unwrap()
}

/// Runs the clock in steps, with `people` acting (by `choose`) when it's their turn.
fn run(r: &mut Room, rng: &mut Stream, from: u64, until: u64, choose: &mut dyn FnMut(&Room, &str) -> Option<Action>, log: &mut Vec<(Rcpt, ToApp)>, effects: &mut Vec<Effect>) -> u64 {
    let mut now = from;
    while now < until {
        let out = r.tick(now, rng);
        log.extend(out.msgs);
        effects.extend(out.effects);
        // People whose turn it is.
        if let Some(seat) = r.table.hand.as_ref().and_then(|h| h.to_act)
            && let Some(uid) = r.uid_at(seat).map(|s| s.to_string())
            && !uid.starts_with("bot:")
            && let Some(a) = choose(r, &uid)
        {
            let hand = r.table.hand.as_ref().unwrap().number;
            let out = r.act(&uid, hand, a, now).unwrap();
            log.extend(out.msgs);
            effects.extend(out.effects);
        }
        now += 250;
    }
    now
}

#[test]
fn people_and_bots_play_and_every_chip_is_kept() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(1));
    let look = Look::default();
    r.sit("alice", "Alice", 0, 1000, look.clone(), 0).unwrap();
    r.sit("bob", "Bob", 2, 1500, look.clone(), 0).unwrap();
    r.add_bot(3, Level::Shark, None, 0, &mut rng).unwrap();
    r.add_bot(5, Level::Rookie, None, 0, &mut rng).unwrap();
    let mut log = Vec::new();
    let mut effects = Vec::new();
    let mut choose = |r: &Room, uid: &str| {
        let seat = r.seat_of(uid)?;
        let l = r.table.legal(seat)?;
        Some(if l.can_check { Action::Check } else if l.call <= 40 { Action::Call } else { Action::Fold })
    };
    run(&mut r, &mut rng, 0, 600_000, &mut choose, &mut log, &mut effects);
    let hands = effects.iter().filter(|e| matches!(e, Effect::Hand { uid, .. } if uid == "alice")).count();
    assert!(hands > 20, "{hands} hands in ten minutes");
    // People's chips: at the table and nothing else (no credits: nobody left).
    assert!(effects.iter().all(|e| !matches!(e, Effect::Credit { .. })));
    // Every reveal checks out against the promise made before the hand.
    let mut promised: HashMap<u64, [u8; 32]> = HashMap::new();
    let mut seeds: HashMap<u64, Vec<[u8; 32]>> = HashMap::new();
    let mut checked = 0;
    for (_, m) in &log {
        match m {
            ToApp::Shuffle { hand, commit, .. } => {
                promised.insert(*hand, *commit);
            }
            ToApp::Seeds { hand, seeds: s, .. } => {
                seeds.insert(*hand, s.clone());
            }
            ToApp::Reveal { hand, dealer, dealt, .. } => {
                fair::verify(&promised[hand], dealer, &seeds[hand], *hand, dealt).unwrap();
                checked += 1;
            }
            _ => {}
        }
    }
    assert!(checked > 20);
    // Hole cards only ever go to their owner.
    for (to, m) in &log {
        if let ToApp::Event { event: Event::Dealt { seat, .. }, .. } = m {
            let owner = if *seat == 0 { "alice" } else { "bob" };
            assert_eq!(to, &Rcpt::User(owner.into()));
        }
    }
}

/// Whoever sits out has no part in the hands that go by: their rating counts only the ones they were dealt.
#[test]
fn a_hand_sat_out_is_nobodys_to_rate() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(4));
    let look = Look::default();
    r.sit("alice", "Alice", 0, 1000, look.clone(), 0).unwrap();
    r.sit("bob", "Bob", 2, 1500, look, 0).unwrap();
    r.add_bot(3, Level::Regular, None, 0, &mut rng).unwrap();
    let (mut log, mut effects) = (Vec::new(), Vec::new());
    let mut choose = |r: &Room, uid: &str| {
        let l = r.table.legal(r.seat_of(uid)?)?;
        Some(if l.can_check { Action::Check } else { Action::Fold })
    };
    let rated = |effects: &[Effect], who: &str| effects.iter().filter(|e| matches!(e, Effect::RateHand { players } if players.iter().any(|p| p.0 == who))).count();
    let now = run(&mut r, &mut rng, 0, 120_000, &mut choose, &mut log, &mut effects);
    let played = effects.iter().filter(|e| matches!(e, Effect::Hand { uid, result, .. } if uid == "alice" && result.played)).count();
    assert!(played > 3 && rated(&effects, "alice") == played, "{played}");
    // (The hand she gets up in is still hers.)
    r.sit_out("alice", true).unwrap();
    let now = run(&mut r, &mut rng, now, now + 40_000, &mut choose, &mut log, &mut effects);
    effects.clear();
    run(&mut r, &mut rng, now, now + 120_000, &mut choose, &mut log, &mut effects);
    assert_eq!(rated(&effects, "alice"), 0);
    assert!(rated(&effects, "bob") > 3);
}

#[test]
fn a_seed_from_a_player_goes_into_the_shuffle() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(2));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    let mut now = 0;
    let mut hand = None;
    while hand.is_none() {
        for (_, m) in r.tick(now, &mut rng).msgs {
            if let ToApp::Shuffle { hand: h, .. } = m {
                hand = Some(h);
            }
        }
        now += 250;
    }
    let h = hand.unwrap();
    r.seed("alice", h, [1; 32]);
    r.seed("bob", h, [2; 32]);
    // Both in: dealt at once, without waiting out the shuffle time.
    let out = r.tick(now, &mut rng);
    let s = out.msgs.iter().find_map(|(_, m)| if let ToApp::Seeds { seeds, .. } = m { Some(seeds.clone()) } else { None }).unwrap();
    assert_eq!(s.len(), 2);
    assert!(s.contains(&[1; 32]) && s.contains(&[2; 32]));
    assert!(r.table.hand.is_some());
}

#[test]
fn time_runs_out_into_the_bank_then_checks_or_folds_and_sits_out() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(3));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    let mut log = Vec::new();
    let mut effects = Vec::new();
    // Bob never acts; Alice calls everything.
    let mut choose = |r: &Room, uid: &str| (uid == "alice").then(|| if r.table.legal(0).unwrap().can_check { Action::Check } else { Action::Call });
    run(&mut r, &mut rng, 0, 400_000, &mut choose, &mut log, &mut effects);
    let clocks: Vec<u64> = log.iter().filter_map(|(_, m)| if let ToApp::Clock { seat: 1, ms, .. } = m { Some(*ms) } else { None }).collect();
    assert!(clocks.contains(&TURN_MS) && clocks.contains(&BANK_START_MS), "his turn, then his bank: {clocks:?}");
    assert!(r.table.seats[1].as_ref().unwrap().sitting_out, "two missed turns: sat out");
    // With Bob sat out, no more hands.
    assert!(r.table.hand.is_none());
}

#[test]
fn standing_up_in_a_hand_folds_and_gives_the_chips_back_after() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(4));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    r.add_bot(2, Level::Regular, None, 0, &mut rng).unwrap();
    let mut now = 0;
    while r.table.hand.is_none() {
        r.tick(now, &mut rng);
        now += 250;
    }
    let out = r.stand("bob", now).unwrap();
    let mut effects = out.effects;
    let mut log = Vec::new();
    let mut choose = |_: &Room, _: &str| Some(Action::Fold);
    run(&mut r, &mut rng, now, now + 60_000, &mut choose, &mut log, &mut effects);
    let credit = effects.iter().find_map(|e| if let Effect::Credit { uid, chips } = e { (uid == "bob").then_some(*chips) } else { None });
    assert!(credit.is_some(), "Bob's chips back: {effects:?}");
    assert!(r.seat_of("bob").is_none());
}

#[test]
fn closing_gives_everyone_what_they_had() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(5));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 800, Look::default(), 0).unwrap();
    let mut now = 0;
    while r.table.hand.is_none() {
        r.tick(now, &mut rng);
        now += 250;
    }
    assert_eq!(r.chips_of("bob"), 800, "in a hand: what they started it with");
    let out = r.close();
    let mut credits: Vec<(String, u64)> = out.effects.iter().filter_map(|e| if let Effect::Credit { uid, chips } = e { Some((uid.clone(), *chips)) } else { None }).collect();
    credits.sort();
    assert_eq!(credits, vec![("alice".into(), 1000), ("bob".into(), 800)]);
}

#[test]
fn buy_ins_are_within_the_table_limits() {
    let mut r = room();
    assert!(r.sit("alice", "Alice", 0, 100, Look::default(), 0).is_err(), "below 40 big blinds");
    assert!(r.sit("alice", "Alice", 0, 5000, Look::default(), 0).is_err(), "above 200");
    r.sit("alice", "Alice", 0, 400, Look::default(), 0).unwrap();
    assert!(r.top_up("alice", 1700).is_err());
    r.top_up("alice", 1600).unwrap();
    assert_eq!(r.table.seats[0].as_ref().unwrap().stack, 2000);
}

#[test]
fn the_history_shows_only_what_each_person_saw() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(6));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    let mut log = Vec::new();
    let mut effects = Vec::new();
    // Bob folds at once: Alice's cards are never shown.
    let mut choose = |r: &Room, uid: &str| Some(if uid == "bob" { Action::Fold } else if r.table.legal(0).unwrap().can_check { Action::Check } else { Action::Call });
    run(&mut r, &mut rng, 0, 20_000, &mut choose, &mut log, &mut effects);
    let h = r.history.front().unwrap().0.number;
    let for_bob = r.history("bob", h).unwrap();
    let for_alice = r.history("alice", h).unwrap();
    let dealt = |hh: &HandHistory| hh.events.iter().filter(|e| matches!(e, Event::Dealt { .. })).map(|e| if let Event::Dealt { seat, .. } = e { *seat } else { 9 }).collect::<Vec<_>>();
    assert_eq!(dealt(&for_bob), vec![1]);
    assert_eq!(dealt(&for_alice), vec![0]);
}

/// A Bomb Pot's bomb going off in the middle of a hand: that hand plays out as it was (people
/// still choose), and from the very next hand everyone's all in: nobody can choose, every move
/// is an all-in (or a call of one), each push a moment after the last.
#[test]
fn the_bomb_makes_the_very_next_hand_all_in() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(5));
    let look = Look::default();
    r.sit("alice", "Alice", 0, 1000, look.clone(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, look.clone(), 0).unwrap();
    r.add_bot(2, Level::Rookie, None, 0, &mut rng).unwrap();
    r.add_bot(3, Level::Regular, None, 0, &mut rng).unwrap();
    // On till a hand's being played and it's a person's turn.
    let mut now = 0;
    loop {
        let _ = r.tick(now, &mut rng);
        if let Some(seat) = r.table.hand.as_ref().and_then(|h| h.to_act)
            && !r.is_bot(seat)
        {
            break;
        }
        now += 100;
        assert!(now < 120_000, "a hand was dealt");
    }
    let hand = r.table.hand.as_ref().unwrap().number;
    let mut out = Output::default();
    r.bomb_goes_off(&mut out);
    assert!(!r.bomb, "the hand being played isn't all in");
    // That hand plays on as it was: people still choose (here, check or fold).
    let mut acted: Vec<(u64, u64, Action)> = Vec::new();
    let mut next = None;
    while now < 300_000 {
        let o = r.tick(now, &mut rng);
        for (_, m) in o.msgs {
            if let ToApp::Event { hand: h, event: Event::Acted { action, .. }, .. } = m {
                acted.push((h, now, action));
            }
        }
        if let Some(h) = r.table.hand.as_ref() {
            if h.number == hand
                && let Some(seat) = h.to_act
                && let Some(uid) = r.uid_at(seat).map(|u| u.to_string())
                && !uid.starts_with("bot:")
            {
                let l = r.table.legal(seat).unwrap();
                let a = if l.can_check { Action::Check } else { Action::Fold };
                let o = r.act(&uid, hand, a, now).expect("people choose in the hand the bomb went off in");
                for (_, m) in o.msgs {
                    if let ToApp::Event { hand: h, event: Event::Acted { action, .. }, .. } = m {
                        acted.push((h, now, action));
                    }
                }
            } else if h.number > hand {
                next.get_or_insert(h.number);
                // The very next hand: all in, and nobody can choose.
                assert!(r.bomb, "the very next hand is all in");
                if let Some(seat) = h.to_act
                    && let Some(uid) = r.uid_at(seat).map(|u| u.to_string())
                    && !uid.starts_with("bot:")
                {
                    assert!(r.act(&uid, h.number, Action::Fold, now).is_err());
                }
            }
        }
        if next.is_some_and(|n| r.table.hand.as_ref().is_none_or(|h| h.number != n)) {
            break;
        }
        now += 100;
    }
    let next = next.expect("another hand was dealt");
    assert_eq!(next, hand + 1, "the very next hand");
    let pushes: Vec<&(u64, u64, Action)> = acted.iter().filter(|(h, ..)| *h == next).collect();
    assert!(pushes.len() >= 2, "{acted:?}");
    // (An all-in shows as a raise to everything, or a call of one.)
    assert!(pushes.iter().all(|(_, _, a)| matches!(a, Action::AllIn | Action::Raise { .. } | Action::Call)), "only all-ins: {pushes:?}");
    // A moment between pushes, and not always the same moment.
    let gaps: Vec<u64> = pushes.windows(2).map(|w| w[1].1 - w[0].1).collect();
    assert!(gaps.iter().all(|g| *g >= BOMB_PUSH_MS - 100), "{gaps:?}");
    assert!(gaps.windows(2).any(|w| w[0] != w[1]) || gaps.len() < 2, "{gaps:?}");
}

/// Everyone all in before the flop: the whole board comes at once from the table, and the next
/// hand waits while apps show it a street at a time, then as long as after any showdown.
#[test]
fn an_all_in_board_is_given_time_to_be_shown() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(9));
    let look = Look::default();
    r.sit("alice", "Alice", 0, 1000, look.clone(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, look.clone(), 0).unwrap();
    r.sit("carol", "Carol", 2, 2000, look, 0).unwrap();
    let mut now = 0;
    while r.table.hand.as_ref().and_then(|h| h.to_act).is_none() {
        let _ = r.tick(now, &mut rng);
        now += 100;
        assert!(now < 60_000, "a hand was dealt");
    }
    let hand = r.table.hand.as_ref().unwrap().number;
    // The first to act shoves, the next calls, the last folds.
    let mut moves = [Action::AllIn, Action::Call, Action::Fold].into_iter();
    let last = loop {
        let seat = r.table.hand.as_ref().and_then(|h| h.to_act).expect("someone to act");
        let uid = r.uid_at(seat).unwrap().to_string();
        let o = r.act(&uid, hand, moves.next().unwrap(), now).unwrap();
        if o.msgs.iter().any(|(_, m)| matches!(m, ToApp::Event { event: Event::HandEnded { .. }, .. })) {
            break o;
        }
    };
    let streets = last.msgs.iter().filter(|(_, m)| matches!(m, ToApp::Event { event: Event::Street { .. }, .. })).count();
    assert_eq!(streets, 3, "the flop, turn and river, all at once");
    let ended = now;
    let mut shuffled = None;
    while now < ended + 30_000 {
        let o = r.tick(now, &mut rng);
        if o.msgs.iter().any(|(_, m)| matches!(m, ToApp::Shuffle { .. })) {
            shuffled = Some(now);
            break;
        }
        now += 100;
    }
    let wait = shuffled.expect("the next hand came") - ended;
    let want = AFTER_SHOWDOWN_MS + runout_ms(3);
    assert!((want..want + 200).contains(&wait), "{wait} ms (want {want})");
    // A board that came with betting along the way waits only as long as any showdown.
    assert_eq!(runout_ms(0), 0);
    assert!(runout_ms(1) < runout_ms(2) && runout_ms(2) < runout_ms(3));
}

#[test]
fn a_prize_box_goes_to_whoever_wins_the_hand_a_bot_too() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(7));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.add_bot(2, Level::Rookie, None, 0, &mut rng).unwrap();
    r.add_bot(4, Level::Shark, None, 0, &mut rng).unwrap();
    let chips = |r: &Room| r.table.seats.iter().flatten().map(|s| s.stack).sum::<u64>();
    let before = chips(&r);
    let mut out = Output::default();
    r.drop_prize(PrizeView { chips: 500, item: Some("inferno".into()), from: "GM".into() }, &mut out).unwrap();
    assert!(r.drop_prize(PrizeView { chips: 1, item: None, from: "GM".into() }, &mut out).is_err(), "one box at a time");
    // Alice folds everything: a bot wins the first hand, and the box with it.
    let mut fold = |r: &Room, uid: &str| {
        let seat = r.seat_of(uid)?;
        let l = r.table.legal(seat)?;
        Some(if l.can_check { Action::Check } else { Action::Fold })
    };
    let (mut log, mut effects) = (Vec::new(), Vec::new());
    let mut now = 0;
    while r.prize.is_some() && now < 300_000 {
        now = run(&mut r, &mut rng, now, now + 5_000, &mut fold, &mut log, &mut effects);
    }
    assert!(r.prize.is_none(), "the box was opened");
    let won: Vec<usize> = log.iter().filter_map(|(_, m)| if let ToApp::PrizeWon { seat, .. } = m { Some(*seat) } else { None }).collect();
    assert_eq!(won.len(), 1);
    assert_ne!(won[0], 0, "a bot won it (alice folded)");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Prize { .. })), "no record for a bot");
    // Its chips went onto the table: every chip kept, plus the box's.
    // (A stack is only taken from at the hand's end: mid-hand the sum is the same.)
    let raked: u64 = effects.iter().map(|e| if let Effect::Raked { chips } = e { *chips } else { 0 }).sum();
    assert_eq!(chips(&r) + raked, before + 500);
}

#[test]
fn cards_can_be_shown_after_the_hand_and_not_once_the_next_starts() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(11));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    r.set_muck("alice", true).unwrap();
    assert!(r.set_muck("carol", true).is_err());
    // Bob folds whatever: alice wins without a showdown.
    let mut choose = |r: &Room, uid: &str| {
        let seat = r.seat_of(uid)?;
        let l = r.table.legal(seat)?;
        Some(if uid == "bob" { if l.can_check { Action::Check } else { Action::Fold } } else if l.can_check { Action::Check } else { Action::Call })
    };
    let (mut log, mut effects) = (Vec::new(), Vec::new());
    let mut now = 0;
    // Until the first hand's over (and the next not yet started).
    let mut first = None;
    while first.is_none() && now < 120_000 {
        now = run(&mut r, &mut rng, now, now + 250, &mut choose, &mut log, &mut effects);
        if matches!(r.phase, Phase::Idle { .. }) {
            first = r.history.back().map(|(h, _)| h.number);
        }
    }
    let hand = first.expect("a hand finished");
    let out = r.show_cards("alice", hand).unwrap();
    let shown: Vec<(Rcpt, ToApp)> = out.msgs;
    assert!(shown.iter().any(|(_, m)| matches!(m, ToApp::Event { event: Event::Shown { seat: 0, .. }, hand: h, .. } if *h == hand)), "{shown:?}");
    // Twice is once.
    assert!(r.show_cards("alice", hand).unwrap().msgs.is_empty());
    assert!(r.show_cards("carol", hand).is_err());
    // On to the next hand: too late.
    while matches!(r.phase, Phase::Idle { .. }) && now < 240_000 {
        now = run(&mut r, &mut rng, now, now + 250, &mut choose, &mut log, &mut effects);
    }
    assert!(r.show_cards("bob", hand).is_err());
}

/// Bots picked by name (0.13.4): that one sits, and it can't sit twice; anyone else is whoever
/// isn't sitting yet.
#[test]
fn a_bot_picked_by_name_sits_once() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(7));
    r.add_bot(1, Level::Hard, Some("Ace"), 0, &mut rng).unwrap();
    assert_eq!(r.table.seats[1].as_ref().map(|s| s.name.as_str()), Some("Ace"));
    assert_eq!(r.add_bot(2, Level::Regular, Some("ace"), 0, &mut rng).err().as_deref(), Some("Ace's at this table already"));
    for seat in 2..6 {
        r.add_bot(seat, Level::Genius, None, 0, &mut rng).unwrap();
    }
    let names: Vec<&str> = r.table.seats.iter().flatten().map(|s| s.name.as_str()).collect();
    assert_eq!(names.iter().filter(|n| **n == "Ace").count(), 1, "{names:?}");
}

fn unhex(s: &str) -> [u8; 32] {
    let mut b = [0u8; 32];
    for (i, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
    }
    b
}

/// The rabbit's board is the one 0.13.28's server turned over: two of its heads-up hands that
/// ended before the flop, their shuffles (the dealer's seed it revealed, the Pyr's seed) and the
/// boards it sent (`rabbit`), taken off it 2026-11-13.
#[test]
fn the_rabbit_is_the_board_0_13_28_turned_over() {
    let cases = [
        (2, "f79c2623dccc7bfc9ca6c9fba7b626c5e2a76a0ac76a5d9e04911e7132237585", "90787612841411dd5703e7c2c8e5866d20cab1038884cbd538f7b4a1a54a3b8a", "7d Ad 5s 2d 3d"),
        (3, "4ce549a97c76668160cebd15ddf568ac02f22d80dac55ebb7a637ad1cfb9fff6", "88361dea2bea798321c5ebf5a2eb54d43b23d59e538a68d1017a16288fa85b6d", "7h 7c Jh 7s Js"),
    ];
    for (hand, dealer, seed, board) in cases {
        let deck = fair::shuffle(fair::deck_seed(&unhex(dealer), &[unhex(seed)], hand));
        let want = crate::cards::parse_cards(board).unwrap();
        assert_eq!(rabbit_board(&deck, 4, &[]), Some(want.clone()), "hand {hand}");
        // Over on the flop or the turn: the same cards after those.
        assert_eq!(rabbit_board(&deck, 4, &want[..3]), Some(want.clone()));
        assert_eq!(rabbit_board(&deck, 4, &want[..4]), Some(want.clone()));
        assert_eq!(rabbit_board(&deck, 4, &want), None, "the whole board came: no rabbit");
    }
}

/// Hunting the rabbit: once, by someone at the table, between the hand it's from and the next,
/// which waits 7 s for it.
#[test]
fn a_rabbit_is_hunted_once_and_the_next_hand_waits_for_it() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(21));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    r.watch("carol");
    let mut now = 0;
    while r.table.hand.is_none() {
        r.tick(now, &mut rng);
        now += 250;
    }
    let hand = r.table.hand.as_ref().unwrap().number;
    assert!(r.hunt_rabbit("carol", "Carol", hand, now).is_err(), "not till it's over");
    let first = r.table.hand.as_ref().unwrap().to_act.unwrap();
    let uid = r.uid_at(first).unwrap().to_string();
    r.act(&uid, hand, Action::Fold, now).unwrap();
    assert!(r.table.hand.is_none());
    assert!(r.hunt_rabbit("dave", "Dave", hand, now).is_err(), "not at the table");
    assert!(r.hunt_rabbit("carol", "Carol", hand + 1, now).is_err(), "no such hand");
    let out = r.hunt_rabbit("carol", "Carol", hand, now + 500).unwrap();
    let Some(ToApp::Rabbit { by, board, had, .. }) = out.msgs.iter().map(|(_, m)| m.clone()).find(|m| matches!(m, ToApp::Rabbit { .. })) else { panic!() };
    assert_eq!((by.as_str(), board.len(), had), ("Carol", 5, 0));
    assert!(out.msgs.iter().all(|(to, _)| *to == Rcpt::All), "everyone sees it");
    assert!(r.hunt_rabbit("alice", "Alice", hand, now + 600).unwrap().msgs.is_empty(), "already hunted");
    // The next shuffle: 7 s after the rabbit (not the usual 3 after the hand).
    let mut t = now;
    while !matches!(r.phase, Phase::Shuffle { .. }) {
        r.tick(t, &mut rng);
        t += 50;
    }
    assert!(t - 50 >= now + 500 + RABBIT_MS, "{} after the rabbit", t - 50 - now - 500);
    assert!(r.hunt_rabbit("carol", "Carol", hand, t).is_err(), "too late");
}

/// Chips added during a hand (0.13.22): kept on the seat (everyone sees them waiting), on the
/// stack when it's over, as much as fits under the table's most (the rest back); held at the
/// table meanwhile.
#[test]
fn chips_added_in_a_hand_go_on_after_it() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(22));
    // The most: 200 big blinds, 2,000.
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    let mut now = 0;
    while r.table.hand.is_none() {
        r.tick(now, &mut rng);
        now += 250;
    }
    let hand = r.table.hand.as_ref().unwrap().number;
    let put = r.table.hand.as_ref().unwrap().player(0).unwrap().total;
    assert!(r.top_up("alice", 1001 + put).is_err(), "over the most with what's in front of her");
    r.top_up("alice", 600).unwrap();
    r.top_up("alice", 400 + put).unwrap();
    assert_eq!(r.view(Some("bob")).seats[0].as_ref().unwrap().pending, 1000 + put);
    assert_eq!(r.chips_of("alice"), 2000 + put, "held here");
    // Alice folds (or Bob does): the hand's over.
    let first = r.table.hand.as_ref().unwrap().to_act.unwrap();
    let uid = r.uid_at(first).unwrap().to_string();
    let out = r.act(&uid, hand, Action::Fold, now).unwrap();
    let stack = r.table.seats[0].as_ref().unwrap().stack;
    let back: u64 = out.effects.iter().filter_map(|e| if let Effect::Credit { uid, chips } = e { (uid == "alice").then_some(*chips) } else { None }).sum();
    assert_eq!(stack, 2000, "as much as fits");
    // (Her stack after the hand was 1,000 − what she put in + what she won; with the 1,000 +
    // that waiting: 2,000 + what she won, of which 2,000 stays.)
    assert_eq!(stack + back, 2000 + won_by(&out, 0), "nothing lost");
    assert_eq!(r.view(Some("bob")).seats[0].as_ref().unwrap().pending, 0);
}

fn won_by(out: &Output, seat: usize) -> u64 {
    out.msgs
        .iter()
        .filter_map(|(_, m)| if let ToApp::Event { event: Event::Won { seats, amounts, .. }, .. } = m { seats.iter().position(|&s| s == seat).map(|i| amounts[i]) } else { None })
        .max()
        .unwrap_or(0)
}

/// Folded and gone in the middle of a hand: what they put in stays in the pot (their chips
/// back were what they started the hand with: chips out of nowhere).
#[test]
fn leaving_after_folding_takes_what_is_left() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(23));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    r.add_bot(2, Level::Regular, None, 0, &mut rng).unwrap();
    let mut now = 0;
    // A hand where Alice has put chips in (a blind) and folds when her turn comes.
    loop {
        r.tick(now, &mut rng);
        now += 250;
        let Some(h) = r.table.hand.as_ref() else { continue };
        let (hand, to_act) = (h.number, h.to_act);
        let put = h.player(0).map(|p| p.total).unwrap_or(0);
        let Some(seat) = to_act else { continue };
        let Some(uid) = r.uid_at(seat).map(|u| u.to_string()) else { continue };
        if uid.starts_with("bot:") {
            continue;
        }
        if uid == "alice" && put > 0 {
            r.act("alice", hand, Action::Fold, now).unwrap();
            let start = r.table.seats[0].as_ref().unwrap().stack;
            let out = r.stand("alice", now).unwrap();
            let back: u64 = out.effects.iter().filter_map(|e| if let Effect::Credit { uid, chips } = e { (uid == "alice").then_some(*chips) } else { None }).sum();
            assert_eq!(back, start - put);
            return;
        }
        let a = if r.table.legal(seat).unwrap().can_check { Action::Check } else { Action::Call };
        r.act(&uid, hand, a, now).unwrap();
        assert!(now < 600_000);
    }
}

/// (0.16.31) A bot keeps a seat warm till somebody wants it. Between hands it's theirs at once; while it's in a hand they're down for it, their chips with them,
/// and they sit when that's over. Anybody can be shown they're coming; nobody else can take it; and they can think better of it.
#[test]
fn a_bot_gets_up_for_whoever_wants_its_seat() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(31));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    for seat in 1..6 {
        r.add_bot(seat, Level::Regular, None, 0, &mut rng).unwrap();
    }
    // (Nobody's dealt in yet.)
    r.sit("bob", "Bob", 1, 1500, Look::default(), 0).unwrap();
    assert_eq!((r.uid_at(1), r.chips_of("bob")), (Some("bob"), 1500));
    // Into a hand, till a bot's in it that hasn't folded and it's somebody's turn.
    let mut now = 0;
    let seat = loop {
        r.tick(now, &mut rng);
        now += 250;
        assert!(now < 600_000);
        let Some(h) = r.table.hand.as_ref().filter(|h| h.to_act.is_some()) else { continue };
        if let Some(p) = h.players.iter().find(|p| p.seat > 1 && !p.folded) {
            break p.seat;
        }
    };
    let bot = r.uid_at(seat).unwrap().to_string();
    let out = r.sit("carol", "Carol", seat, 1200, Look::default(), now).unwrap();
    assert!(out.effects.is_empty());
    assert_eq!((r.uid_at(seat).map(str::to_string), r.seat_of("carol"), r.chips_of("carol"), r.is_coming("carol")), (Some(bot.clone()), None, 1200, true));
    assert_eq!(r.view(None).seats[seat].as_ref().unwrap().coming, Some(("carol".into(), "Carol".into())));
    // Nobody else, and no other seat of hers meanwhile; and whoever made the table can't have it stay away either.
    assert!(r.sit("dan", "Dan", seat, 1000, Look::default(), now).err().unwrap().contains("Carol"));
    let another = (2..6).find(|s| *s != seat).unwrap();
    assert!(r.sit("carol", "Carol", another, 1000, Look::default(), now).is_err() && r.sit("alice", "Alice", another, 1000, Look::default(), now).is_err());
    // She thinks better of it: her chips are hers, and the bot stays.
    let out = r.stand("carol", now).unwrap();
    assert_eq!(out.effects, [Effect::Credit { uid: "carol".into(), chips: 1200 }]);
    assert!(!r.is_coming("carol") && r.view(None).seats[seat].as_ref().unwrap().coming.is_none() && !r.meta[&seat].leaving);
    // (One that was sent away before she asked goes all the same.)
    r.remove_bot(seat).unwrap();
    r.sit("carol", "Carol", seat, 1200, Look::default(), now).unwrap();
    r.stand("carol", now).unwrap();
    assert!(r.meta[&seat].leaving);
    // And asks again: when the hand's over she's sitting there, with all of it, and is dealt in.
    r.sit("carol", "Carol", seat, 1200, Look::default(), now).unwrap();
    let hand = r.table.hand.as_ref().unwrap().number;
    let mut choose = |r: &Room, uid: &str| {
        let l = r.table.legal(r.seat_of(uid)?)?;
        Some(if l.can_check { Action::Check } else { Action::Fold })
    };
    let (mut log, mut effects) = (Vec::new(), Vec::new());
    while r.is_coming("carol") {
        now = run(&mut r, &mut rng, now, now + 250, &mut choose, &mut log, &mut effects);
        assert!(now < 900_000 && r.table.hand.as_ref().is_none_or(|h| h.number == hand));
    }
    assert_eq!((r.uid_at(seat), r.chips_of("carol")), (Some("carol"), 1200));
    run(&mut r, &mut rng, now, now + 60_000, &mut choose, &mut log, &mut effects);
    assert!(effects.iter().any(|e| matches!(e, Effect::Hand { uid, result, .. } if uid == "carol" && result.played)));
}

/// A table that's closed while somebody's waiting for a bot's seat gives them back what they brought.
#[test]
fn whoever_was_coming_has_their_chips_when_the_table_closes() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(32));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.add_bot(1, Level::Regular, None, 0, &mut rng).unwrap();
    let mut now = 0;
    while r.table.hand.as_ref().is_none_or(|h| h.player(1).is_none_or(|p| p.folded)) {
        r.tick(now, &mut rng);
        now += 250;
        assert!(now < 600_000);
    }
    r.sit("carol", "Carol", 1, 1200, Look::default(), now).unwrap();
    assert!(r.is_coming("carol"));
    let back: Vec<(String, u64)> = r.close().effects.into_iter().filter_map(|e| if let Effect::Credit { uid, chips } = e { Some((uid, chips)) } else { None }).collect();
    assert_eq!(back, [("alice".to_string(), 1000), ("carol".to_string(), 1200)]);
}

/// Whoever sits down where somebody has just folded and left pays nothing for them: what those had put in is in the pot, and paid.
#[test]
fn a_seat_that_was_left_in_a_hand_costs_whoever_takes_it_nothing() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(23));
    r.sit("alice", "Alice", 0, 1000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 1000, Look::default(), 0).unwrap();
    r.add_bot(2, Level::Regular, None, 0, &mut rng).unwrap();
    r.add_bot(3, Level::Regular, None, 0, &mut rng).unwrap();
    let mut now = 0;
    loop {
        r.tick(now, &mut rng);
        now += 250;
        assert!(now < 600_000);
        let Some(h) = r.table.hand.as_ref() else { continue };
        let (hand, to_act) = (h.number, h.to_act);
        let put = h.player(0).map(|p| p.total).unwrap_or(0);
        let Some(uid) = to_act.and_then(|s| r.uid_at(s)).map(str::to_string).filter(|u| !u.starts_with("bot:")) else { continue };
        if uid == "alice" && put > 0 {
            r.act("alice", hand, Action::Fold, now).unwrap();
            if r.table.hand.as_ref().is_none_or(|h| h.number != hand) {
                continue;
            }
            r.stand("alice", now).unwrap();
            r.sit("carol", "Carol", 0, 1200, Look::default(), now).unwrap();
            assert_eq!((r.table.behind(0), r.view(Some("carol")).seats[0].as_ref().map(|s| (s.stack, s.in_hand))), (1200, Some((1200, false))));
            assert_eq!(r.chips_of("carol"), 1200, "she has them here from the moment she sits");
            let mut choose = |r: &Room, uid: &str| {
                let l = r.table.legal(r.seat_of(uid)?)?;
                Some(if l.can_check { Action::Check } else { Action::Fold })
            };
            let (mut log, mut effects) = (Vec::new(), Vec::new());
            while r.table.hand.as_ref().is_some_and(|h| h.number == hand) {
                now = run(&mut r, &mut rng, now, now + 250, &mut choose, &mut log, &mut effects);
                assert!(now < 900_000);
            }
            assert_eq!(r.chips_of("carol"), 1200, "she paid the {put} Alice had put in");
            return;
        }
        let a = if r.table.legal(to_act.unwrap()).unwrap().can_check { Action::Check } else { Action::Call };
        r.act(&uid, hand, a, now).unwrap();
    }
}

/// Folded, up, and sat down again in the same seat before the hand's over: it's what I sat down with that I have there, that I get back if the table's closed,
/// and that nobody takes for what the hand brought. (Up with 990 and down with 400, a table closed paid 1,000.)
#[test]
fn sat_down_again_in_the_same_hand() {
    for (again, close) in [(400, true), (1_200, true), (400, false), (1_200, false)] {
        let mut r = room();
        let mut rng = Stream::new(seed_from(29));
        r.sit("alice", "Alice", 0, 1_000, Look::default(), 0).unwrap();
        r.sit("bob", "Bob", 1, 1_000, Look::default(), 0).unwrap();
        r.add_bot(2, Level::Regular, None, 0, &mut rng).unwrap();
        r.add_bot(3, Level::Regular, None, 0, &mut rng).unwrap();
        let mut now = 0;
        let (hand, put) = loop {
            r.tick(now, &mut rng);
            now += 250;
            assert!(now < 600_000);
            let Some(h) = r.table.hand.as_ref() else { continue };
            let (hand, to_act) = (h.number, h.to_act);
            let put = h.player(0).map_or(0, |p| p.total);
            let Some(uid) = to_act.and_then(|s| r.uid_at(s)).map(str::to_string).filter(|u| !u.starts_with("bot:")) else { continue };
            if uid == "alice" && put > 0 {
                r.act("alice", hand, Action::Fold, now).unwrap();
                if r.table.hand.as_ref().is_none_or(|h| h.number != hand) {
                    continue;
                }
                let up = r.stand("alice", now).unwrap();
                assert!(up.effects.contains(&Effect::Credit { uid: "alice".into(), chips: 1_000 - put }), "{:?}", up.effects);
                r.sit("alice", "Alice", 0, again, Look::default(), now).unwrap();
                break (hand, put);
            }
            let a = if r.table.legal(to_act.unwrap()).unwrap().can_check { Action::Check } else { Action::Call };
            r.act(&uid, hand, a, now).unwrap();
        };
        assert_eq!((r.chips_of("alice"), r.chips_of("bob")), (again, 1_000));
        if close {
            let out = r.close();
            let back = |who: &str| out.effects.iter().filter_map(|e| if let Effect::Credit { uid, chips } = e { (uid == who).then_some(*chips) } else { None }).sum::<u64>();
            assert_eq!((back("alice"), back("bob")), (again, 1_000));
            continue;
        }
        let mut choose = |r: &Room, uid: &str| {
            let l = r.table.legal(r.seat_of(uid)?)?;
            Some(if l.can_check { Action::Check } else { Action::Fold })
        };
        let (mut log, mut effects) = (Vec::new(), Vec::new());
        while r.table.hand.as_ref().is_some_and(|h| h.number == hand) {
            now = run(&mut r, &mut rng, now, now + 250, &mut choose, &mut log, &mut effects);
            assert!(now < 900_000);
        }
        let rated = effects.iter().find_map(|e| if let Effect::RateHand { players } = e { players.iter().find(|p| p.1 == "Alice").map(|p| p.3) } else { None });
        assert_eq!(rated, Some(-(put as f64) / 10.0), "what it cost her was {put}");
    }
}

/// A bot that's getting up for somebody, sent away as well: it goes, whether they come or not.
#[test]
fn a_bot_sent_away_goes_whoever_was_coming() {
    let mut r = room();
    let mut rng = Stream::new(seed_from(31));
    r.sit("alice", "Alice", 0, 1_000, Look::default(), 0).unwrap();
    r.add_bot(1, Level::Regular, None, 0, &mut rng).unwrap();
    r.add_bot(2, Level::Regular, None, 0, &mut rng).unwrap();
    let mut now = 0;
    while !r.table.hand.as_ref().is_some_and(|h| h.player(1).is_some_and(|p| !p.folded)) {
        r.tick(now, &mut rng);
        now += 250;
        assert!(now < 600_000);
    }
    r.sit("carol", "Carol", 1, 1_000, Look::default(), now).unwrap();
    assert!(r.is_coming("carol"));
    r.remove_bot(1).unwrap();
    let back = r.stand("carol", now).unwrap();
    assert!(back.effects.contains(&Effect::Credit { uid: "carol".into(), chips: 1_000 }));
    assert!(r.meta[&1].leaving, "it was told to go before she changed her mind");
}

/// (0.16.31) Tables beside each other have a dealer each, and other bots, as long as there are enough of them; and which it is, is chance.
#[test]
fn tables_beside_each_other_have_people_of_their_own() {
    let mut rng = Stream::new(seed_from(34));
    let mut first = std::collections::BTreeSet::new();
    for day in 0..60u64 {
        let mut rooms: Vec<Room> = Vec::new();
        for id in 1..=6 {
            let mut r = Room::new(id, "Test", "alice", Rules::holdem(5, 10, 6), BuyIn::default()).unwrap();
            r.made_beside(rooms.iter(), 1_766_000_000_000 + day * 86_400_123);
            for seat in 1..4 {
                r.add_bot(seat, Level::Regular, None, 0, &mut rng).unwrap();
            }
            rooms.push(r);
        }
        first.insert(rooms[0].dealer);
        let dealers: std::collections::BTreeSet<&str> = rooms[..5].iter().map(|r| r.dealer).collect();
        assert_eq!(dealers.len(), 5, "one's at two tables on day {day}");
        // (Twenty names: six tables of three are eighteen of them.)
        let names: Vec<String> = rooms.iter().flat_map(|r| r.table.seats.iter().flatten().map(|s| s.name.clone())).collect();
        assert_eq!((names.len(), names.iter().collect::<std::collections::BTreeSet<_>>().len()), (18, 18), "day {day}: {names:?}");
    }
    assert_eq!(first.len(), 5, "only {first:?} ever deal at the first");
    // With nobody idle left there's still somebody to sit.
    let mut r = Room::new(9, "Test", "alice", Rules::holdem(5, 10, 9), BuyIn::default()).unwrap();
    r.busy = ["Ace", "Blaze", "Cinder", "Dusk", "Ember", "Flint", "Gale", "Hex", "Ivy", "Jinx", "Koda", "Lux", "Moss", "Nova", "Onyx", "Pike", "Quill", "Rook", "Sage", "Tarn"].map(String::from).to_vec();
    for seat in 0..9 {
        r.add_bot(seat, Level::Regular, None, 0, &mut rng).unwrap();
    }
    assert!(r.table.seats.iter().flatten().all(|s| s.name != "Bot"));
}

/// A flush that's made on the flop, bet, and everybody folds to it is a pot won with a flush (the words on the Four Houses are "win a pot with a flush in every
/// one of the four suits"); whoever folds one has none, and what's won before the flop is won with nothing.
#[test]
fn a_flush_nobody_calls_is_one_too() {
    let mut r = Room::new(1, "Test", "alice", Rules::holdem(5, 10, 2), BuyIn::default()).unwrap();
    let mut rng = Stream::new(seed_from(77));
    r.sit("alice", "Alice", 0, 2_000, Look::default(), 0).unwrap();
    r.sit("bob", "Bob", 1, 2_000, Look::default(), 0).unwrap();
    let (mut now, mut board, mut hole) = (0u64, Vec::new(), HashMap::new());
    let (mut won, mut folded, mut nothing) = (0, 0, 0);
    let one = |hole: &[Card], board: &[Card]| (0..4u8).find(|s| hole.iter().chain(board).filter(|c| c.suit() == *s).count() >= 5);
    while won < 4 || folded < 4 || nothing < 40 {
        assert!(now < 400_000_000, "{won} won, {folded} folded, {nothing} nothing");
        let mut outs = vec![r.tick(now, &mut rng)];
        if let Some(seat) = r.table.hand.as_ref().and_then(|h| h.to_act)
            && let Some(uid) = r.uid_at(seat).map(|s| s.to_string())
            && let Some(l) = r.table.legal(seat)
        {
            let h = r.table.hand.as_ref().unwrap();
            let number = h.number;
            // (Everybody sees the flop. There, whoever has a flush bets and the other folds; or, every other hand, the one who has it folds to a bet.)
            let mine = hole.get(&seat).is_some_and(|c: &Vec<Card>| one(c, &board).is_some());
            let somebody = hole.values().any(|c| one(c, &board).is_some());
            let brave = if somebody { mine == (number % 2 == 0) } else { seat == 0 };
            let a = match (board.len(), l.can_check) {
                (0, true) => Action::Check,
                (0, false) if number % 5 == 0 => Action::Fold,
                (0, false) => Action::Call,
                (_, true) if brave => Action::Raise { to: 20 },
                (_, true) => Action::Check,
                (_, false) if brave => Action::Call,
                (_, false) => Action::Fold,
            };
            outs.push(r.act(&uid, number, a, now).unwrap());
        }
        for out in outs {
            for (_, m) in &out.msgs {
                match m {
                    ToApp::Event { event: Event::HandStarted { .. }, .. } => (board, hole) = (Vec::new(), HashMap::new()),
                    ToApp::Event { event: Event::Street { board: b, .. }, .. } => board = b.clone(),
                    ToApp::Event { event: Event::Dealt { seat, cards }, .. } => {
                        hole.insert(*seat, cards.clone());
                    }
                    _ => {}
                }
            }
            for e in &out.effects {
                let Effect::Hand { uid, result, .. } = e else { continue };
                assert!(result.shown.is_none(), "nobody's ever called to the end here");
                let made = one(&hole[&usize::from(uid == "bob")], &board);
                match (result.won > 0, made) {
                    (true, Some(_)) => won += 1,
                    (false, Some(_)) => folded += 1,
                    _ => nothing += 1,
                }
                assert_eq!(result.flush, made.filter(|_| result.won > 0), "{uid}: {:?} on {board:?}", hole);
            }
        }
        for seat in [0, 1] {
            if let Some(Some(s)) = r.table.seats.get_mut(seat)
                && r.table.hand.is_none()
                && s.stack < 500
            {
                s.stack = 2_000;
            }
        }
        now += 250;
    }
}

/// Whoever has a flush at the end has the suit it's of beside it, whatever the rest of their cards are, and nobody else has any (the Four Houses' deck is won
/// with one in every suit): at Hold'em the best five of seven, at Omaha two of their own and three of the board's.
#[test]
fn a_flush_says_which_suit_it_is() {
    for rules in [Rules::holdem(5, 10, 6), Rules { variant: Variant::Omaha, ..Rules::holdem(5, 10, 6) }] {
        let omaha = matches!(rules.variant, Variant::Omaha);
        let mut r = Room::new(1, "Test", "alice", rules, BuyIn::default()).unwrap();
        let mut rng = Stream::new(seed_from(31));
        r.sit("alice", "Alice", 0, 2_000, Look::default(), 0).unwrap();
        r.sit("bob", "Bob", 2, 2_000, Look::default(), 0).unwrap();
        let (mut now, mut board, mut shown) = (0u64, Vec::new(), HashMap::new());
        let (mut suits, mut flushes, mut others) = (BTreeSet::new(), 0, 0);
        while suits.len() < 4 || flushes < 12 || others < 60 {
            assert!(now < 40_000_000, "{flushes} flushes in {suits:?}, {others} others");
            let mut outs = vec![r.tick(now, &mut rng)];
            // (Everybody stays to the end.)
            if let Some(seat) = r.table.hand.as_ref().and_then(|h| h.to_act)
                && let Some(uid) = r.uid_at(seat).map(|s| s.to_string())
                && let Some(l) = r.table.legal(seat)
            {
                let hand = r.table.hand.as_ref().unwrap().number;
                outs.push(r.act(&uid, hand, if l.can_check { Action::Check } else { Action::Call }, now).unwrap());
            }
            for out in outs {
                for (_, m) in &out.msgs {
                    match m {
                        ToApp::Event { event: Event::HandStarted { .. }, .. } => (board, shown) = (Vec::new(), HashMap::new()),
                        ToApp::Event { event: Event::Street { board: b, .. }, .. } => board = b.clone(),
                        ToApp::Event { event: Event::Shown { seat, cards, .. }, .. } => {
                            shown.insert(*seat, cards.clone());
                        }
                        _ => {}
                    }
                }
                for e in &out.effects {
                    let Effect::Hand { uid, result, .. } = e else { continue };
                    let Some((_, cat, _)) = &result.shown else { continue };
                    let hole = &shown[&if uid == "alice" { 0 } else { 2 }];
                    let of = |cards: &[Card], s: u8| cards.iter().filter(|c| c.suit() == s).count();
                    match result.flush {
                        Some(s) => {
                            assert!(matches!(cat, eval::Category::Flush | eval::Category::StraightFlush), "{cat:?}");
                            let there = if omaha { of(hole, s) >= 2 && of(&board, s) >= 3 } else { of(hole, s) + of(&board, s) >= 5 };
                            assert!(there, "{s}: {hole:?} on {board:?}");
                            suits.insert(s);
                            flushes += 1;
                        }
                        None => {
                            assert!(!matches!(cat, eval::Category::Flush | eval::Category::StraightFlush));
                            others += 1;
                        }
                    }
                }
            }
            // (Chips to go on with, whoever's had the luck.)
            for seat in [0, 2] {
                if let Some(Some(s)) = r.table.seats.get_mut(seat)
                    && r.table.hand.is_none()
                    && s.stack < 500
                {
                    s.stack = 2_000;
                }
            }
            now += 250;
        }
    }
}
