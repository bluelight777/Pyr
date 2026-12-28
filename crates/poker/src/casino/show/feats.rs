//! What there is to be done on each of the machines that's an achievement of its own (`progress::ACHIEVEMENTS`): the thing that happens on no other, as far as it goes.
//! It's read out of what the machine tells of a round, so whoever plays the round again (my own Pyr does) finds the same.

use super::*;

/// The achievement of each, in the machines' order.
pub const FEATS: [&str; MACHINES.len()] = [
    "show_zeus", "show_candy", "show_mole", "show_fish", "show_ronin", "show_lives", "show_frost", "show_light", "show_double", "show_moon", "show_high", "show_grind", "show_sticky", "show_asgard",
    "show_garden", "show_ember", "show_bluff",
];

/// A machine's own.
pub fn of(machine: u8) -> Option<&'static str> {
    FEATS.get(machine.checked_sub(FIRST)? as usize).copied()
}

/// Whether it was done in a round that went like that. (One that's over: all that's been said had been asked.)
pub fn done(b: &Bet, seed: &[u8; 32], said: &[u8]) -> bool {
    let (mut s, first) = part(b, &part_seed(seed, 0), None);
    if its_in(b, &first, true) {
        return true;
    }
    for (i, way) in said.iter().enumerate() {
        let (then, more) = part(b, &part_seed(seed, i as u32 + 1), Some((s, *way)));
        if its_in(b, &more, false) {
            return true;
        }
        s = then;
    }
    false
}

/// Whether it's in what was told. (`spin`: that's the round's first part, and not the bonus.)
fn its_in(b: &Bet, told: &Beats, spin: bool) -> bool {
    match told {
        // He's lost it: about 1 spin in 200, with those in his seat.
        Beats::Zeus(t) => t.iter().any(|b| matches!(b, zeus::Beat::Storm { .. })),
        // On ground that's as hot as it gets: 1 in 740.
        Beats::Candy(t) => t.iter().any(|b| matches!(b, candy::Beat::Burst { ground, .. } if ground.contains(&candy::HOTTEST))),
        // The richest sort of chest: 1 in 140.
        Beats::Mole(t) => t.iter().any(|b| match b {
            mole::Beat::Dig { steps } | mole::Beat::Blast { steps, .. } => steps.iter().flatten().any(richest),
            mole::Beat::Drill { steps, .. } => steps.iter().any(richest),
            _ => false,
        }),
        // Gary's as big as he gets, by what he's eaten, or at low tide by how often: 1 in 145.
        Beats::Fish(t) => t.iter().any(|b| match b {
            fish::Beat::Fed { eaten, sleeps, .. } if spin => *sleeps || fish::size(*eaten) + 1 >= fish::SIZES.len(),
            fish::Beat::Fed { eaten, .. } => *eaten as usize + 1 >= fish::TIDE.len(),
            _ => false,
        }),
        // Seven duels in a row: 1 in 1,200.
        Beats::Ronin(t) => t.iter().any(|b| matches!(b, ronin::Beat::Duel { run, .. } if *run >= 7)),
        // Her last life fills four reels of the five, or all of them: 1 in 170.
        Beats::Lives(t) => t.iter().any(|b| matches!(b, lives::Beat::Wakes { reels, .. } if reels.count_ones() >= 4)),
        // The bridge: 1 in 140.
        Beats::Frost(t) => t.iter().any(|b| matches!(b, frost::Beat::Bridge)),
        // Every candle: 1 in 145.
        Beats::Light(t) => t.iter().any(|b| matches!(b, light::Beat::AllLit)),
        // Three different potions in one spin: 1 in 280.
        Beats::Double(t) => {
            let mut poured = 0u32;
            t.iter().any(|b| {
                match b {
                    double::Beat::Fresh { .. } => poured = 0,
                    double::Beat::Pour { potion, .. } => poured |= 1 << potion,
                    _ => {}
                }
                poured.count_ones() >= 3
            })
        }
        // Neptune, or further out: 1 spin in 660 for whoever flies on to the next stop every time.
        Beats::Moon(t) => t.iter().any(|b| matches!(b, moon::Beat::There { stop, .. } if *stop >= 6)),
        // The highest note she has: 1 in 460.
        Beats::High(t) => t.iter().any(|b| matches!(b, high::Beat::Climbs { note, .. } if *note >= high::TOP_C)),
        // The golden mug: 1 in 230.
        Beats::Grind(t) => t.iter().any(|b| matches!(b, grind::Beat::Golden { .. })),
        // Fifteen of the twenty boxes: 1 in 140.
        Beats::Sticky(t) => t.iter().any(|b| matches!(b, sticky::Beat::Grabs { n, .. } if *n >= 15)),
        // The bridge (it can't be bought): 1 in 250.
        Beats::Asgard(t) => t.iter().any(|b| matches!(b, asgard::Beat::Bridge)),
        // Twelve stones are home, and not because spring's been paid for: 1 in 270.
        Beats::Garden(t) => b.bought() == 0 && t.iter().any(|b| matches!(b, garden::Beat::Spring { .. })),
        // He's found the nine and counted it: 1 in 39.
        Beats::Ember(t) => t.iter().any(|b| matches!(b, ember::Beat::Counts { n: 9, .. })),
        // The whole table: 1 in 215.
        Beats::Bluff(t) => t.iter().any(|b| matches!(b, bluff::Beat::Whole { .. })),
        Beats::Nothing => false,
    }
}

fn richest(s: &mole::Step) -> bool {
    matches!(s, mole::Step::Opens { kind, .. } if *kind as usize + 1 == mole::KINDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round of a machine as it's played for chips, gone on with till it's over: its bet, its seed, what was said, and what's kept after it.
    fn round_of(machine: u8, play: u8, kept: u64, d: &mut lab::Quick) -> (Bet, [u8; 32], Vec<u8>, u64) {
        let b = Bet { machine, bet: 100, play, kept };
        let seed: [u8; 32] = std::array::from_fn(|_| crate::casino::remaster::Draw::below(d, 256) as u8);
        let mut said = Vec::new();
        loop {
            let s = round(&b, &seed, &said).unwrap();
            if s.asks == 0 {
                return (b, seed, said, s.kept);
            }
            said.push(crate::casino::remaster::Draw::below(d, s.asks as u32) as u8);
        }
    }

    /// Every machine has one of its own, that says whose it is; and it can be done by whoever plays there for an evening or a few: how often is measured, and not guessed.
    #[test]
    fn every_machine_has_its_own() {
        for (i, m) in MACHINES.iter().enumerate() {
            let a = crate::progress::achievement(FEATS[i]).unwrap_or_else(|| panic!("{} has none", m.name));
            assert_eq!((of(FIRST + i as u8), FEATS[i]), (Some(a.id), format!("show_{}", m.id).as_str()), "{}", m.name);
            assert!(a.about.contains(m.name) && a.about.ends_with('.') && a.about.len() < 80, "{}: {}", m.name, a.about);
            assert!((150..=500).contains(&a.xp), "{}: {} XP", m.name, a.xp);
        }
        assert_eq!((of(FIRST - 1), of(FIRST + MACHINES.len() as u8)), (None, None));
        let all = crate::progress::ACHIEVEMENTS;
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| b.name != a.name && b.id != a.id), "two are called {}", a.name);
        }
    }

    /// They come in rounds as they're really played, and are the same for whoever plays that round again. (In 1,500 spins of each: those that come 1 in 300 spins or oftener are all there.)
    #[test]
    fn they_come() {
        for (i, m) in MACHINES.iter().enumerate().filter(|(_, m)| !["candy", "ronin", "moon", "high"].contains(&m.id)) {
            let (mut d, mut kept, mut n) = (lab::Quick(i as u64 * 977 + 5), 0, 0);
            for _ in 0..1_500 {
                let (b, seed, said, keeps) = round_of(FIRST + i as u8, 0, kept, &mut d);
                kept = keeps;
                let o = Outcome::of(&b, &seed, &said).unwrap().unwrap();
                assert_eq!(o.feat, done(&b, &seed, &said));
                n += u32::from(o.feat);
            }
            assert!(n > 0, "{}: not once", m.name);
            assert!(n < 120, "{}: {n} times is nothing to have done", m.name);
        }
    }

    /// Spring that's been paid for is nobody's doing; what's bought and still has to be done counts.
    #[test]
    fn whats_bought_isnt_done() {
        let spring = MACHINES[14].plays.iter().position(|p| p.name == "Spring").unwrap() as u8;
        let mut d = lab::Quick(3);
        assert!((0..20).all(|_| {
            let (b, seed, said, _) = round_of(FIRST + 14, spring, 0, &mut d);
            !Outcome::of(&b, &seed, &said).unwrap().unwrap().feat
        }));
        let party = MACHINES[16].plays.iter().position(|p| p.name == "The party").unwrap() as u8;
        assert!((0..80).any(|_| {
            let (b, seed, said, _) = round_of(BLUFF, party, 0, &mut d);
            Outcome::of(&b, &seed, &said).unwrap().unwrap().feat
        }));
    }

    /// How often it comes on each: `N=20000 ONLY=zeus,moon`. (`WAY`: always that way on, where it's asked; or any of them.)
    #[test]
    #[ignore]
    fn how_often() {
        let (n, only, way) = (lab::env("N", 20_000), std::env::var("ONLY").unwrap_or_default(), std::env::var("WAY").ok().and_then(|w| w.parse::<u8>().ok()));
        for (i, m) in MACHINES.iter().enumerate().filter(|(_, m)| only.is_empty() || only.split(',').any(|o| o == m.id)) {
            for (play, p) in m.plays.iter().enumerate() {
                let n = if p.spins { n } else { n / 40 };
                let mut got = 0u64;
                lab::many(8, move |k| {
                    let (mut d, mut kept, mut got) = (lab::Quick(k * 7_919 + 31 + play as u64), 0, 0u64);
                    for _ in 0..n {
                        let (b, seed, said, keeps) = match way {
                            None => round_of(FIRST + i as u8, play as u8, kept, &mut d),
                            Some(w) => {
                                let (b, seed, _, _) = round_of(FIRST + i as u8, play as u8, kept, &mut d);
                                let mut said = Vec::new();
                                let s = loop {
                                    let s = round(&b, &seed, &said).unwrap();
                                    if s.asks == 0 {
                                        break s;
                                    }
                                    said.push(w.min(s.asks - 1));
                                };
                                (b, seed, said, s.kept)
                            }
                        };
                        if p.spins {
                            kept = keeps;
                        }
                        got += u64::from(done(&b, &seed, &said));
                    }
                    got
                }, |g| got += g);
                println!("{} / {}: {}", m.name, p.name, if got == 0 { "never".to_owned() } else { format!("1 in {:.0}", (8 * n) as f64 / got as f64) });
            }
        }
    }
}
