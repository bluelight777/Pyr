//! (0.18) The slots made anew, in the casino (Blue, Dec 26: "remake all Pyr Casino's slots so they are massively improved", "make it super fun and addictive"): a machine on
//! its stage (`pyr-stage`), its speakers, and the bar under it.
//!
//! What a round comes to is the house's, and my Pyr plays it again to be sure. Here it's asked for, told to the stage as it comes, and put on my chips once it's been seen. A round
//! that waits for me to say how it goes on is kept by the house: it's taken up where it was left, today or next week.

use std::cmp::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::clip::reel::Reel;
use pyr_engine::stage_sound::StageSound;
use pyr_engine::state::{ConnStatus, ServerView};
use pyr_poker::casino::show::{self as rules, Open};
use pyr_poker::casino::{self, Bet, Outcome};
use pyr_poker::net::RoundView;
use pyr_stage::{self as stage, Film, House, Is, Sound};

use super::auto::Auto;
use super::packs::{self, Seen};
use super::split::Soon;
use super::stake::{SlotKind, StakeUi};
use super::{col, look, mix, radial, vgrad};
use crate::app::PyrApp;
use crate::poker::cards::{chips_short, chips_text};
use crate::theme;

/// How loud the music is as it's made, under a machine's own sounds.
const MUSIC: f32 = 0.55;
/// And how much of that's left while somebody's talking.
const UNDER_VOICES: f32 = 0.30;
/// The house is given this long to say no before what's on the reels comes back.
const REFUSED: Duration = Duration::from_millis(300);
/// And this long to say what's become of a round of mine, before it's asked again.
const ASKED: Duration = Duration::from_secs(5);
/// Nobody's looked at a machine for this long: it's let go of, like the casino's other pictures (`sharp`). And one that's in the middle of a round, which is how long my chips wait for that too.
pub(super) const LEFT: Duration = Duration::from_secs(60);
const WAITS: Duration = Duration::from_secs(1_200);
/// The button's held down for this long (seconds), and it spins by itself till it's let go.
const HELD: f64 = 0.42;
/// The bar's as high as this at its full size (points), and all on it goes by that.
const BAR: f32 = 92.0;

/// A machine's speakers and films, as its stage asks for them.
#[derive(Default)]
struct Here {
    machine: u8,
    out: Option<StageSound>,
    music: Option<&'static str>,
}

struct Moves {
    reel: Reel,
    /// Since when a picture of it's been waited for, and how long they've been in coming: for the log of a development build (`PYR_DEV_TIMES`).
    #[cfg(debug_assertions)]
    waits: (Option<Instant>, u64, Vec<f32>),
}

impl Film for Moves {
    fn size(&self) -> [usize; 2] {
        self.reel.size()
    }
    fn pictures(&self) -> u64 {
        self.reel.pictures()
    }
    fn rate(&self) -> f64 {
        self.reel.pictures() as f64 / self.reel.long().max(0.001)
    }
    fn want(&mut self, n: u64) {
        self.reel.want(n);
        #[cfg(debug_assertions)]
        if n != self.waits.1 {
            self.waits.1 = n;
            self.waits.0.get_or_insert_with(Instant::now);
        }
    }
    fn take(&mut self, show: &mut dyn FnMut(&[u8])) -> Option<u64> {
        let made = self.reel.take(|b| show(b));
        // (How long the newest picture that's wanted has been behind: a hitch is one that took long.)
        #[cfg(debug_assertions)]
        if made == Some(self.waits.1)
            && let Some(since) = self.waits.0.take()
        {
            self.waits.2.push(since.elapsed().as_secs_f32() * 1000.0);
            if self.waits.2.len() == 600 {
                let mut all = std::mem::take(&mut self.waits.2);
                all.sort_by(f32::total_cmp);
                tracing::info!("reel: 600 pictures, each there {:.1} ms after it was wanted (median), {:.1} (99 of 100), {:.1} at the most; {} took over 34", all[300], all[594], all[599], all.iter().filter(|w| **w > 34.0).count());
            }
        }
        made
    }
}

/// (Debug builds only, `PYR_DEV_FILM`: what's heard while Pyr's own pictures are kept for a film goes on a list, to be mixed for it.)
fn heard_in_a_film(what: impl FnOnce() -> String) {
    #[cfg(debug_assertions)]
    if let Ok(dir) = std::env::var("PYR_DEV_FILM") {
        use std::io::Write as _;
        let ms = crate::dev_film::now_ms() as u64;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(std::path::Path::new(&dir).join("heard.txt")) {
            let _ = writeln!(f, "{ms} {}", what());
        }
        return;
    }
    let _ = what;
}

impl Here {
    fn plays_music(&self) {
        if let Some(o) = &self.out {
            o.music(self.music.and_then(|n| stage::heard(self.machine, &format!("music-{n}"), 0)).map(|(f, _)| (f, MUSIC)));
        }
    }
}

impl House for Here {
    fn film(&mut self, name: &'static str) -> Option<Box<dyn Film>> {
        match Reel::open(stage::film(self.machine, name)?) {
            Ok(reel) => Some(Box::new(Moves {
                reel,
                #[cfg(debug_assertions)]
                waits: (None, u64::MAX, Vec::new()),
            })),
            Err(e) => {
                tracing::warn!("{name} can't be shown: {}", e.words());
                None
            }
        }
    }

    fn sound(&mut self, s: Sound) {
        heard_in_a_film(|| format!("{} {} {} {}", s.name, s.loud, s.pan, s.cents));
        if let Some(o) = &self.out
            && let Some((file, cents)) = stage::heard(self.machine, s.name, s.cents)
        {
            o.sound(file, s.loud, s.pan, cents);
        }
    }

    fn music(&mut self, name: Option<&'static str>) {
        self.music = name;
        heard_in_a_film(|| format!("music:{} {MUSIC} 0 0", name.unwrap_or("none")));
        self.plays_music();
    }

    fn font(&self, size: f32, bold: bool) -> FontId {
        if bold { theme::bold_font(size) } else { theme::font(size) }
    }
}

/// Whether the older machine of that name (its pictures') was made anew, and that one's here.
pub(super) fn made_anew(s: &ServerView, id: &str) -> bool {
    known(s).any(|(_, m)| m.was == Some(id))
}

/// What the stage has been told of a round.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    /// Which one: its fingerprint.
    round: [u8; 32],
    /// How many of its parts; and that's all of them.
    parts: usize,
    all: bool,
}

/// What the page has.
pub struct ShowUi {
    /// Which one's open (as the rules number them; 0: none has been).
    machine: u8,
    on: Option<Box<dyn stage::Game>>,
    here: Here,
    pub bet: u64,
    /// The way every spin's played (0: a plain one), till another's picked.
    play: u8,
    pub quick: bool,
    pub auto: Auto,
    next_at: Option<Instant>,
    /// The house was asked, then.
    waiting: Option<Instant>,
    /// The last round I've asked for here: the house's word for it, its bet, and how it's played. (What comes may be another: one that was begun on another page of mine, or whose answer I'd given up on.)
    asked: Option<([u8; 32], u64, u8)>,
    /// The bet and the way to spin that were set here before a round that isn't of this page was taken up, till that's been seen.
    set: Option<(u64, u8)>,
    /// Which round's on the stage; and what it's played for, chips a spin (what's been won is counted by that, whatever I set for the next one meanwhile).
    told: Option<Told>,
    at: u64,
    /// It asks how that goes on, and the house has it waiting no longer: what's become of it was asked then, when I'd been told so many times how everything stands there.
    lost: Option<(Instant, u64)>,
    /// All of the round's here: once the stage is still, it's on my chips.
    ends: bool,
    /// What the last round paid, in chips.
    paid: u64,
    /// What the jackpots I've set out for had grown by as I did ([`Open::since`]); and what of that there still is (somebody else may take one while I'm on my way). That's what's on the
    /// machine till it's all been seen, whatever they stand at by then.
    since: Option<rules::Since>,
    mine: rules::Since,
    /// What the Phoenix Jackpot stood at as three phoenixes of mine won it: that's what's on the machine till it's all been seen. (At the house it's been paid by then, and it starts again.)
    pool: Option<u64>,
    pub stake: StakeUi,
    /// The panel with what's bought is up, since then; and the one that's been pressed once.
    buys: Option<f64>,
    sure: Option<(u8, Instant)>,
    /// The button's down, since then (or its key); and it's been that for so long that it spins by itself.
    held: Option<f64>,
    rushing: bool,
    /// There aren't the chips for it: said, since then.
    short: Option<Instant>,
    /// How far round the button's arrows are, how fast they go, and when that was last looked at.
    turn: (f32, f32, f64),
    /// It had to be fetched (`packs`): its poster's there till it's on.
    fetched: bool,
    /// When its page was last on the screen, and what time it was then for the machine.
    seen: Option<Instant>,
    clock: f64,
    /// What the time was as the machine was set up: its own begins there (`time`).
    began: Option<f64>,
}

impl Default for ShowUi {
    fn default() -> Self {
        ShowUi {
            machine: 0,
            on: None,
            here: Here::default(),
            bet: 100,
            play: 0,
            quick: false,
            auto: Auto::default(),
            next_at: None,
            waiting: None,
            asked: None,
            set: None,
            told: None,
            at: 100,
            lost: None,
            ends: false,
            paid: 0,
            since: None,
            mine: [0; 3],
            pool: None,
            stake: StakeUi::default(),
            buys: None,
            sure: None,
            held: None,
            rushing: false,
            short: None,
            turn: (0.0, 0.0, 0.0),
            fetched: false,
            seen: None,
            clock: 0.0,
            began: None,
        }
    }
}

impl ShowUi {
    /// Machine `n`'s on, with nothing begun; the bet and how fast it goes stay as they were.
    fn sets_up(&mut self, n: u8) {
        // (Not without its pictures: those may have to be fetched first.)
        let on = if stage::files::pack(n).is_none_or(|p| p.is_here()) { stage::open(n) } else { None };
        let (bet, play) = self.set.unwrap_or((self.bet, self.play));
        let (fetched, play) = if self.machine == n { (self.fetched, play) } else { (false, 0) };
        *self = ShowUi { machine: n, on, here: Here { machine: n, ..Here::default() }, bet, play, quick: self.quick, turn: self.turn, fetched, ..ShowUi::default() };
        self.here.music = self.on.as_ref().map(|g| g.music());
    }

    /// The graphics card was opened again with nothing on it: the machine's pictures are made again.
    pub(crate) fn forget_pictures(&mut self) {
        if let Some(on) = self.on.as_mut() {
            on.forgets();
        }
    }

    /// Asked now and then, whatever's on the screen: a machine that's been left goes after a while, with its pictures, its films and its speakers, and nothing plays on by itself once I'm back. In
    /// the middle of a round it's kept, for as long as my chips would wait for that: it goes on where it was.
    fn rests(&mut self, now: Instant) {
        let left = self.seen.map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        if self.on.is_some() && left > if self.is() == Is::Still { LEFT } else { WAITS } {
            let (bet, play) = self.set.unwrap_or((self.bet, self.play));
            *self = ShowUi { machine: self.machine, bet, play, quick: self.quick, turn: self.turn, ..ShowUi::default() };
            pyr_engine::rest::soon();
        }
    }

    /// The time for the machine, at `time` (`beat`: the one it's drawn on, sixty to the second). With nothing going on it's drawn no oftener than that, and it goes by those: whoever stands there is
    /// one picture further each time, however early or late in it that was. It never goes back.
    ///
    /// It's counted from when the machine was set up, not from when Pyr was opened: what drifts and turns on a machine goes by it in single precision, and with Pyr open for two days that's told no
    /// finer than a sixtieth of a second. Everything on it went in fits and starts then.
    fn time(&mut self, time: f64, beat: f64) -> f64 {
        let began = *self.began.get_or_insert(beat.floor());
        self.clock = (if self.is() == Is::Still { beat } else { time } - began).max(self.clock);
        self.clock
    }

    /// It's as if the button had been let go: what's come is to be looked at. (It has to be pressed anew.)
    fn lets_go(&mut self) {
        self.rushing = false;
        if self.held.is_some() {
            self.held = Some(f64::INFINITY);
        }
    }

    /// One of the machine's symbols by itself.
    pub fn symbol(&mut self, ctx: &egui::Context, cell: usize, dots: u32) -> Option<(egui::TextureId, Rect)> {
        self.on.as_mut()?.symbol(ctx, cell, dots)
    }

    /// What the jackpots are shown with, where they stand at `live`: those I'm on my way to are what there was when I set out, or what somebody else has left of it since. (Not once I've
    /// said my last word: what's there after that is the next one's.)
    fn jackpots(&mut self, live: rules::Since) -> rules::Since {
        let Some(since) = self.since else { return live };
        if self.waiting.is_none() && !self.ends {
            self.mine = std::array::from_fn(|i| since[i].min(live[i]));
        }
        self.mine
    }

    pub fn is(&self) -> Is {
        if self.waiting.is_some() { Is::Going } else { self.on.as_ref().map_or(Is::Still, |g| g.is()) }
    }

    /// Whether the stage is to be told of a round: it's had a part of that one, and there's more of it; or it's done with whatever it had before. (`parts`: as far as it's gone. None: to its end.)
    fn hears_of(&self, round: [u8; 32], parts: Option<usize>) -> bool {
        match self.told {
            Some(t) if t.round == round => !t.all && parts.is_none_or(|n| n > t.parts),
            Some(t) if !t.all && self.is() != Is::Still => false,
            _ => self.waiting.is_some() || self.is() == Is::Still,
        }
    }

    /// The round I've asked for here, if it's over and the stage hasn't been told of that.
    fn mine_among<'a>(&self, rounds: impl DoubleEndedIterator<Item = &'a RoundView>) -> Option<&'a RoundView> {
        let (word, bet, play) = self.asked.filter(|a| self.hears_of(a.0, None))?;
        rounds.rev().find(|r| r.commit == word && matches!(&r.outcome, Outcome::Show(o) if (o.bet.machine, o.bet.bet, o.bet.play) == (self.machine, bet, play)))
    }

    /// It's all been seen. (A round of another page's, or one from before, was here at the bet it was played for: what I'd set here is set again, or the next press would spend that.)
    fn seen_it_all(&mut self) {
        (self.ends, self.since, self.pool) = (false, None, None);
        if let Some((bet, play)) = self.set.take() {
            (self.bet, self.play) = (bet, play);
        }
    }

    /// What's come of a round, as far as it's gone (`all`: that's to its end): whatever of it the stage hasn't been told, it's told now. Whether it could be.
    fn tells(&mut self, open: &Open, all: bool) -> bool {
        let (Some((parts, _)), Some(on)) = (open.told(), self.on.as_mut()) else { return false };
        let had = self.told.filter(|t| t.round == open.commit).map_or(0, |t| t.parts);
        if had == 0 {
            (self.at, self.lost) = (open.bet.bet, None);
        }
        let mine = self.waiting.is_some() && self.asked == Some((open.commit, open.bet.bet, open.bet.play));
        let taken_up = had == 0 && !mine;
        if taken_up {
            // (One from before, or that's been begun on another page of mine: it's taken up where it was left. If I'd just asked for one of my own, that isn't it.)
            if self.waiting.is_some() {
                on.refused();
            }
            self.set.get_or_insert((self.bet, self.play));
            self.bet = open.bet.bet;
            if open.bet.bought() == 0 {
                self.play = open.bet.play;
            }
            on.sets(self.bet, open.bet.kept, self.play, self.quick);
            on.buys(open.bet.bought(), &mut self.here);
        }
        self.told = Some(Told { round: open.commit, parts: parts.len(), all });
        if all && self.asked.is_some_and(|a| a.0 == open.commit) {
            self.asked = None;
        }
        if let Some(since) = open.since.filter(|_| self.since.is_none()) {
            (self.since, self.mine) = (Some(since), since);
        }
        parts.into_iter().skip(had).for_each(|p| on.comes(p));
        self.waiting = None;
        if taken_up {
            // (And nothing goes on by itself after it: that'd be at its bet, which isn't what was set here. Nor does it say by itself how that goes on: somebody may be thinking about it on the other page.)
            self.auto.stop();
            (self.next_at, self.buys, self.sure) = (None, None, None);
            self.lets_go();
        }
        true
    }
}

/// How loud a machine is, and its music of that. (Beside the one I'm at it goes on unheard, `hushed`: two of them at once were a din, and it's this one's button I press.)
fn loud(volume: f32, hushed: bool, no_music: bool, voices: bool) -> (f32, f32) {
    (if hushed { 0.0 } else { volume }, if no_music { 0.0 } else if voices { UNDER_VOICES } else { 1.0 })
}

/// What a machine's kept for me, where I play it so.
fn kept(s: &ServerView, machine: u8, bet: u64, play: u8) -> u64 {
    s.poker.casino.kept.get(&rules::Bet { machine, bet, play, kept: 0 }.keeps_at()).copied().unwrap_or(0)
}

/// The ways to spin that cost more than a plain one: those are chosen in the bar. (Whoever's to fight for me in Asgard is called on the machine itself, and costs nothing.)
fn dearer(m: &rules::Machine) -> impl Iterator<Item = (usize, &rules::Play)> {
    m.plays.iter().enumerate().filter(|(_, w)| w.spins && w.price > m.plays[0].price)
}

/// Whether the house plays a machine by the numbers this Pyr has for it, as far as it's said. (If it doesn't, what I'd see wouldn't be what I'm paid.)
fn as_here(s: &ServerView, machine: u8) -> bool {
    !s.poker.casino.open || s.poker.casino.plays_as_mine(machine) == Ordering::Equal
}

/// The ones there are to play: the server's, but for one whose host has been taken out of the cast (0.18.1: it's closed till they're put back).
pub(crate) fn here(s: &ServerView) -> impl Iterator<Item = (u8, &'static rules::Machine)> {
    known(s).filter(|(_, m)| !s.poker.cast.closed(m.id))
}

/// All the ones the server plays, closed or not.
fn known(s: &ServerView) -> impl Iterator<Item = (u8, &'static rules::Machine)> {
    rules::MACHINES[..how_many(&s.features)].iter().enumerate().map(|(i, m)| (rules::FIRST + i as u8, m))
}

/// Whether that's the statistics key of a slot that's closed here, or of the older one it was made from (two of those had the same name). Nothing's told of it then: who won on it, who's at it, that I
/// was at it last. (Blue, Dec 30, of whoever's taken out: "I want no evidence of them in Pyr Casino other than in the CMS". Their slot is a picture of them.)
pub(crate) fn closed(s: &ServerView, key: &str) -> bool {
    let shut = |m: &rules::Machine| s.poker.cast.closed(m.id);
    !s.poker.cast.cast().is_usual() && (super::lobby::machine_of(key).is_some_and(shut) || super::lobby::older(key).is_some_and(|was| known(s).any(|(_, m)| m.was == Some(was) && shut(m))))
}

/// How many of them a server has, by what it says it does (one from before this Pyr has fewer of them, or none).
fn how_many(features: &[String]) -> usize {
    features.iter().find_map(|f| f.strip_prefix(pyr_proto::control::SHOW_FEATURE)?.parse().ok()).map_or(0, |n: usize| n.min(rules::MACHINES.len()))
}

/// Whether a server has the game of that statistics key, as far as these go: what I played on another server may not be on this one.
pub(super) fn has(features: &[String], key: &str) -> bool {
    (0..rules::MACHINES.len()).find(|i| casino::reels_key(rules::FIRST + *i as u8) == key).is_none_or(|i| i < how_many(features))
}

/// What's to be had of one, for a badge: its jackpots, or how far a round can go.
pub(super) fn badge(m: &rules::Machine) -> &'static str {
    match m.id {
        "asgard" => "3 JACKPOTS",
        "bluff" => "JACKPOT",
        _ => reach(m),
    }
}

/// How far a round can go.
pub(super) fn reach(m: &rules::Machine) -> &'static str {
    match m.most {
        5_000 => "5,000×",
        10_000 => "10,000×",
        15_000 => "15,000×",
        20_000 => "20,000×",
        25_000 => "25,000×",
        50_000 => "50,000×",
        _ => "HUGE WINS",
    }
}

/// A round that's over, as one that's still going would have been told.
fn whole(r: &RoundView, o: &rules::Outcome) -> Open {
    let all = casino::round_seed(&r.server_seed, &r.client_seed, casino::Game::Reels, r.nonce);
    let seeds = (0..=o.said.len() as u32).map(|n| rules::to_hex(&rules::part_seed(&all, n))).collect();
    Open { bet: o.bet, nonce: r.nonce, commit: r.commit, client_seed: r.client_seed, seeds, said: o.said.clone(), since: None }
}

impl crate::poker::PokerUi {
    /// What there still was to be told of a slot that's closed, its host taken out of the cast, isn't told any more: a card that's waiting, or up, and the line of who's just won there. (By which slot it's
    /// about, and never by a name that's written in it: a player may be called what somebody who's out is called, and what's told of them is told as ever.)
    pub(crate) fn unsays_whats_closed(&mut self, s: &ServerView) {
        if s.poker.cast.cast().is_usual() || self.news.is_empty() && self.casino.win_banner.is_none() {
            return;
        }
        self.news.forgets(|n| n.slot.is_some_and(|m| s.poker.cast.closed(m)));
        self.casino.win_banner = self.casino.win_banner.take().filter(|w| !closed(s, &w.key));
    }
}

impl PyrApp {
    /// The slot I'm at has closed, its host taken out of the cast: back to the lobby, with a word on it. (What I had going on it the house plays out for me, as it's told to by `play_out`.)
    pub(crate) fn leaves_a_closed_slot(&mut self, s: &ServerView) {
        let c = &mut self.poker.casino;
        // (At the older one it was made from too: its sign says the same.)
        let at = c.game.map(|g| if g == casino::Game::Reels { casino::reels_key(c.reels.machine) } else { g.id().to_string() });
        if !at.is_some_and(|key| closed(s, &key)) {
            return;
        }
        (c.game, c.hold, c.soon) = (None, None, None);
        c.stops();
        self.poker.to_the_games();
        // (Not which, nor whose it was: there's nothing to be seen of them any more.)
        self.poker.news.tell(super::news::News::new(super::news::Kind::Note, "The slot you were on", "Closed for now: the others are open"), std::time::Duration::ZERO);
    }

    /// Opens one of them.
    pub fn show_open(&mut self, machine: u8) {
        let c = &mut self.poker.casino;
        if c.show.machine != machine {
            c.show.sets_up(machine);
        }
        c.reels.machine = machine;
        c.game = Some(casino::Game::Reels);
    }

    /// A round came back: what there is of it goes to the stage.
    pub(super) fn show_round(&mut self, r: &RoundView) {
        let Outcome::Show(o) = &r.outcome else { return };
        let c = &mut self.poker.casino;
        // (Another machine's, say, that I've left since: there's nothing of it to be seen here, so there's nothing to wait for either.)
        if c.show.machine != o.bet.machine || !c.show.hears_of(r.commit, None) || !c.show.tells(&whole(r, o), true) {
            return c.settle_balance();
        }
        // (What I've taken is what's counted: the house has the last word on what there still was.)
        if let Some(j) = o.jackpot().filter(|j| rules::chips(o.bet.bet, rules::asgard::grown(c.show.mine)[*j]) != o.pot) {
            c.show.mine = rules::asgard::since_for(o.bet.bet, j, o.pot);
        }
        c.show.pool = o.phoenix().then(|| rules::bluff::pool_of(o.bet.bet, o.pot));
        (c.show.ends, c.show.paid) = (true, o.paid);
        // (The balance waits as long as the bonus goes on: that can be minutes.)
        c.settle_at(Instant::now() + WAITS);
    }

    /// Plays one: `play` is which of the machine's ways.
    pub(super) fn show_play(&mut self, s: &ServerView, play: u8) {
        let n = self.poker.casino.show.machine;
        let Some(m) = rules::machine(n) else { return };
        let Some(way) = m.plays.get(play as usize) else { return };
        self.show_bet_fits(s);
        let u = &self.poker.casino.show;
        // (A round of mine that waits on it goes first: in this very frame it's on the stage, `show_heard`. The house would say no.)
        if !as_here(s, n) || s.poker.casino.shows.contains_key(&n) {
            return;
        }
        let bet = rules::Bet { machine: n, bet: u.bet, play, kept: kept(s, n, u.bet, play) };
        // (A bonus that's bought: what's seen is still the way's that's picked.)
        let seen = if way.spins { bet.kept } else { kept(s, n, u.bet, u.play) };
        if bet.total() > super::chips_now(s) {
            let u = &mut self.poker.casino.show;
            u.auto.stop();
            u.lets_go();
            u.short = Some(Instant::now());
            return;
        }
        if self.poker.casino.busy() || u.is() != Is::Still {
            return;
        }
        let Some(word) = self.next_round(s) else { return self.play_soon(Soon::Show(play)) };
        let c = &mut self.poker.casino;
        let u = &mut c.show;
        let Some(on) = u.on.as_mut() else { return };
        on.sets(u.bet, seen, u.play, u.quick);
        if way.spins { on.spins(&mut u.here) } else { on.buys(way.price, &mut u.here) }
        (u.waiting, u.ends, u.paid, u.next_at, u.buys, u.sure) = (Some(Instant::now()), false, 0, None, None, None);
        (u.since, u.pool, u.told, u.at) = (None, None, None, u.bet);
        u.asked = Some((word, bet.bet, play));
        u.turn.1 = 13.0;
        c.end_celebration();
        c.pending = Some(Instant::now());
        self.play_seeded(s, SlotKind::Show(n), Bet::Show(bet));
    }

    /// Its page: the stage, and the bar under that.
    pub(super) fn show_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let n = self.poker.casino.reels.machine;
        let Some(m) = rules::machine(n) else { return };
        let (now, ctx) = (Instant::now(), ui.ctx().clone());
        let time = ctx.input(|i| i.time);
        let (page, bar) = area.split_top_bottom_at_y(area.bottom() - high(area.size()));
        if !as_here(s, n) {
            // (Where its bar will be there's nothing yet.)
            ui.painter().rect_filled(bar, 0.0, Color32::from_rgb(10, 9, 22));
            // (A round that was just being shown isn't any more: what it paid is on my chips at once.)
            self.poker.casino.settle_balance();
            return elsewhere(ui, page, m, s.poker.casino.plays_as_mine(n) == Ordering::Greater);
        }
        if let Some(pack) = stage::files::pack(n)
            && let Some(seen) = packs::the(&self.engine.shared.config_dir).wants(pack, now)
        {
            if self.poker.casino.show.machine != n {
                self.poker.casino.show.sets_up(n);
            }
            self.poker.casino.show.fetched |= seen != Seen::Soon;
            // (Where its bar will be there's nothing yet.)
            ui.painter().rect_filled(bar, 0.0, Color32::from_rgb(10, 9, 22));
            if !self.poker.casino.show.fetched {
                comes(ui.painter(), page, m.name, time);
            } else if fetches(ui, page, m, seen) {
                packs::the(&self.engine.shared.config_dir).again(pack);
            }
            return;
        }
        if self.poker.casino.show.machine != n || self.poker.casino.show.on.is_none() {
            self.poker.casino.show.sets_up(n);
        }
        self.poker.casino.show.seen = Some(now);
        self.show_heard(s, now);
        self.show_speakers();

        let u = &mut self.poker.casino.show;
        let time = u.time(time, super::pace::beat(time));
        let jackpots = if n == rules::BLUFF { [u.pool.unwrap_or(s.poker.casino.jackpot), 0, 0] } else { u.jackpots(s.poker.casino.pots.get(&(n, u.bet)).copied().unwrap_or_default()) };
        let (mut said, mut pulled) = (None, false);
        if let Some(on) = u.on.as_mut() {
            on.sets(u.bet, kept(s, n, u.bet, u.play), u.play, u.quick || u.rushing);
            on.alone(u.auto.on());
            on.pots(jackpots);
            on.away(s.poker.cast.away());
            if on.show(ui, page, time, &mut u.here) {
                said = on.said();
                u.fetched = false;
            } else if u.fetched {
                fetches(ui, page, m, Seen::Comes(1.0));
            } else {
                comes(ui.painter(), page, m.name, time);
            }
            // (Who's called on the machine is there for the next spin.)
            if let Some(way) = on.calls().filter(|w| m.plays.get(*w as usize).is_some_and(|p| p.spins)) {
                u.play = way;
            }
            pulled = on.pulled();
        }
        // (A machine with a lever: that's as good as the button. While they go by themselves it pulls it itself.)
        if pulled && u.is() == Is::Still && !u.auto.on() {
            self.show_pressed(s);
        }
        let u = &mut self.poker.casino.show;
        if let Some((way, t)) = said.zip(u.told) {
            u.waiting = Some(now);
            self.poker.casino.pending = Some(now);
            self.engine.casino_say(&s.key, n, t.round, t.parts as u32 - 1, way);
        }
        // It's been seen: it's on my chips, and the next one goes, if they go by themselves.
        let u = &mut self.poker.casino.show;
        if u.ends && u.is() == Is::Still {
            u.seen_it_all();
            let (paid, big) = (u.paid, u.paid >= u.at * 15);
            if big {
                u.lets_go();
            }
            if u.auto.spun(big) {
                u.next_at = Some(now + Duration::from_millis(match (paid > 0, u.quick) {
                    (false, _) => 60,
                    (true, false) => 420,
                    (true, true) => 180,
                }));
            }
            self.poker.casino.settle_balance();
        }
        self.show_bet_fits(s);
        let buys = self.show_buys(ui, s, m, page, time);
        self.show_bar(ui, s, m, bar, page, now, time);
        if let Some(play) = buys {
            self.show_play(s, play);
        }
        self.fairness_panel(&ctx, s, SlotKind::Show(n));
        // (Held down: the next one goes as soon as this one's over.)
        if self.poker.casino.show.rushing && self.poker.casino.show.is() == Is::Still {
            let play = self.poker.casino.show.play;
            self.show_play(s, play);
        }
        let u = &self.poker.casino.show;
        if u.auto.on() && u.next_at.is_some_and(|t| now >= t) && !self.poker.casino.busy() {
            let play = self.poker.casino.show.play;
            self.poker.casino.show.next_at = None;
            self.show_play(s, play);
        }
        // (While something's going on, as often as the screen can. At rest it's as `casino_game` asks for it.)
        let u = &self.poker.casino.show;
        if u.is() != Is::Still || u.auto.on() || u.held.is_some() {
            ctx.request_repaint();
        }
    }

    /// (0.18.1) What's bet is something this house takes, and mine to bet: where it's more than that (there are fewer chips than go with it, or it's another server's casino) it comes down to the most
    /// there is, and I'm told. Never in the middle of anything, nor while a round of mine waits there.
    fn show_bet_fits(&mut self, s: &ServerView) {
        let u = &self.poker.casino.show;
        if u.is() != Is::Still || u.ends || u.waiting.is_some() || s.poker.me.is_none() || s.poker.casino.shows.contains_key(&u.machine) {
            return;
        }
        let (all, top) = super::show_bets(s);
        let Some(&most) = all.iter().rfind(|b| **b <= top).filter(|b| **b < u.bet) else { return };
        let taken = all.contains(&u.bet);
        self.poker.casino.show.bet = most;
        self.casino_says(comes_down(taken.then(|| all.iter().copied().find(|b| *b > top)).flatten(), most));
    }

    /// The machines that have been left, on this page of the casino's and the others ([`ShowUi::rests`]).
    pub(crate) fn slots_rest(&mut self, now: Instant) {
        self.poker.casino.show.rests(now);
        self.split.others_mut().for_each(|p| p.casino.show.rests(now));
    }

    /// What the house has said since: the end of the round that's on the stage, or another part of it; one that waits for me; or a no.
    fn show_heard(&mut self, s: &ServerView, now: Instant) {
        let house = &s.poker.casino;
        // (It may have been said how it goes on by another page of mine, or by one of my other Pyrs, or its end came while I was in the lobby.)
        if let Some(t) = self.poker.casino.show.told.filter(|t| !t.all)
            && let Some(r) = house.rounds.iter().rev().find(|r| r.commit == t.round)
        {
            self.poker.casino.hold = Some((super::chips_now(s).saturating_sub(r.outcome.paid()), now + Duration::from_secs(40)));
            self.show_round(r);
        }
        // (And one I've asked for here is mine whoever has its word by now: it goes to another page of mine when the answer takes its time, and then nobody hands me this. It was on my chips and to be seen nowhere.)
        if let Some(r) = self.poker.casino.show.mine_among(house.rounds.iter()) {
            self.poker.casino.hold = Some((super::chips_now(s).saturating_sub(r.outcome.paid()), now + Duration::from_secs(40)));
            self.show_round(r);
        }
        let pending = self.poker.casino.pending.is_some();
        let u = &mut self.poker.casino.show;
        let waits = house.shows.get(&u.machine);
        if let Some(open) = waits.filter(|o| u.hears_of(o.commit, Some(o.seeds.len()))) {
            u.tells(open, false);
        }
        if !pending && u.waiting.is_some_and(|t| now.duration_since(t) > REFUSED) {
            u.waiting = None;
            u.auto.stop();
            if let Some(on) = u.on.as_mut() {
                on.refused();
            }
        }
        // It asks me how a round goes on that isn't waiting there any more: that was heard, and what came of it never got to me. It's asked for; and if there's nothing known of it any longer (whatever it
        // came to is on my chips), the machine's ready for the next one.
        let Some(t) = u.told.filter(|t| !t.all && !pending && u.is() == Is::Asks) else { return };
        if s.status != ConnStatus::Connected || waits.is_some_and(|o| o.commit == t.round) {
            return;
        }
        match u.lost {
            Some((_, views)) if house.views > views => u.sets_up(u.machine),
            Some((at, _)) if now.duration_since(at) < ASKED => {}
            _ => {
                u.lost = Some((now, house.views));
                let n = u.machine;
                self.poker.casino.pending = Some(now);
                self.engine.casino_stands(&s.key, n, t.round);
            }
        }
    }

    /// Its speakers, for as long as it's looked at.
    fn show_speakers(&mut self) {
        let c = &self.poker.casino;
        if c.mute {
            self.poker.casino.show.here.out = None;
            return;
        }
        let (volume, music) = loud(c.games_volume, self.engine.games_hushed(), c.no_music, c.voices);
        if c.show.here.out.is_none() {
            self.poker.casino.show.here.out = Some(self.engine.stage_sound());
            self.poker.casino.show.here.plays_music();
        }
        if let Some(o) = &self.poker.casino.show.here.out {
            o.here(volume, music);
        }
    }

    /// The button, or its key: a spin; faster, while one's going; or no more by themselves.
    fn show_pressed(&mut self, s: &ServerView) {
        let u = &mut self.poker.casino.show;
        if u.auto.on() {
            u.auto.stop();
            u.next_at = None;
            return;
        }
        match u.is() {
            Is::Still => {
                let play = u.play;
                self.show_play(s, play);
            }
            Is::Going => {
                if let Some(on) = u.on.as_mut() {
                    on.hurries();
                }
            }
            Is::Asks => {
                // (Where the machine has an answer for it: a flight lands.)
                if let Some(on) = u.on.as_mut()
                    && let Some((_, way)) = on.button()
                {
                    on.picks(way, &mut u.here);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn show_bar(&mut self, ui: &mut egui::Ui, s: &ServerView, m: &rules::Machine, bar: Rect, page: Rect, now: Instant, time: f64) {
        let p = ui.painter().clone();
        let accent = self.poker.casino.show.on.as_ref().map_or(col::GOLD, |g| g.accent());
        vgrad(&p, bar, mix(accent, Color32::from_rgb(12, 10, 22), 0.90), Color32::from_rgb(8, 7, 15));
        // (Its line along the top, lit from the middle.)
        let line = Rect::from_min_size(bar.min, vec2(bar.width(), 1.5));
        look::fill(&p, line, 0.0, 24, |x, _| mix(col::GOLD_DARK, col::GOLD2, 1.0 - (x - 0.5).abs() * 2.0));

        let fit = Fit::of(bar.size(), dearer(m).next().is_some(), m.plays.iter().any(|w| !w.spins));
        let k = fit.k;
        let cy = bar.center().y;
        let is = self.poker.casino.show.is();
        let free = is == Is::Still && !self.poker.casino.show.auto.on();
        let chips = super::chips_now(s);
        let mut x = bar.left() + 14.0 * k;
        let mut next = |w: f32, gap: f32| {
            let r = Rect::from_min_size(pos2(x, cy - 28.0 * k), vec2(w * k, 56.0 * k));
            x += (w + gap) * k;
            r
        };

        // What there is to know, in a square of four (or in one, where there's little room).
        let kind = SlotKind::Show(self.poker.casino.show.machine);
        let small = |r: Rect, i: usize| Rect::from_min_size(r.min + vec2((i % 2) as f32, (i / 2) as f32) * 29.0 * k, Vec2::splat(27.0 * k));
        let four = next(56.0, 14.0);
        let (resp, ink) = look::icon_button(ui, small(four, 0), "show-info", self.poker.casino.info.is_some(), "What it pays, how it goes, and its statistics");
        crate::icons::info(&p, small(four, 0).shrink(6.0 * k), ink);
        if resp.clicked() {
            self.info_toggle();
        }
        let fair = self.stake_ui(kind).fairness.is_some();
        let (resp, ink) = look::icon_button(ui, small(four, 1), "show-fair", fair, "Fairness: your seed, the house's, and every round played again");
        crate::icons::shield(&p, small(four, 1).shrink(6.0 * k), ink, Color32::BLACK, false, false);
        if resp.clicked() {
            let st = self.stake_ui_mut(kind);
            st.fairness = if st.fairness.is_some() { None } else { Some(Default::default()) };
            st.editing = false;
        }
        let no_music = self.poker.casino.no_music;
        let (resp, ink) = look::icon_button(ui, small(four, 2), "show-music", false, if no_music { "Music: off" } else { "Music: on" });
        note(&p, small(four, 2).shrink(6.0 * k), ink, no_music);
        if resp.clicked() {
            self.poker.casino.no_music = !no_music;
            self.poker.casino.no_music_set = Some(!no_music);
        }
        let quick = self.poker.casino.show.quick;
        let (resp, ink) = look::icon_button(ui, small(four, 3), "show-quick", quick, if quick { "Turbo: on" } else { "Turbo: quicker spins, every one of them" });
        lightning(&p, small(four, 3).shrink(5.0 * k), ink);
        if resp.clicked() {
            self.poker.casino.show.quick = !quick;
        }

        self.show_bet(ui, s, next(fit.bet, 12.0), k, free);

        // The way every spin's played.
        for (i, way) in dearer(m) {
            let r = next(fit.way, 12.0);
            let on = self.poker.casino.show.play == i as u8;
            let tip = format!("{} {}, every spin.", way.says, more_of(way.price));
            if self.show_way(ui, r, k, i as u8, way.name, &more_of(way.price), on, free || on, fit.badges, &tip) && (free || self.poker.casino.show.auto.on()) {
                self.poker.casino.show.play = if on { 0 } else { i as u8 };
            }
        }
        // What's bought.
        if let Some(way) = m.plays.iter().find(|w| !w.spins) {
            let i = m.plays.iter().position(|w| !w.spins).unwrap_or(0) as u8;
            let r = next(fit.buy, 14.0);
            let cost = casino::feature::cost(self.poker.casino.show.bet, way.price);
            let up = self.poker.casino.show.buys.is_some();
            // (On the picture alone there's little room for what it costs: "1M" there. In full it's on the card it opens.)
            let much = if fit.badges { chips_in(&p, cost, 12.0 * k, r.width() - 10.0 * k, 12.5) } else { chips_text(cost) };
            if self.show_way(ui, r, k, i, way.name, &much, up, free, fit.badges, "The bonus, right away") && free {
                let u = &mut self.poker.casino.show;
                u.buys = if up { None } else { Some(time) };
                u.sure = None;
            }
        }

        // From the other side: the button, and spins that go by themselves.
        let (c, rad) = button_at(bar, k);
        let auto = Rect::from_center_size(pos2(c.x - rad - 40.0 * k, cy), Vec2::splat(46.0 * k));
        self.show_auto(ui, auto, k, is);
        let middle = Rect::from_min_max(pos2(x, bar.top()), pos2(auto.left() - 14.0 * k, bar.bottom()));
        self.show_won(&p, middle, k, chips, now, time);
        self.show_button(ui, s, c, rad, is, time, page);
    }

    /// The bet: less, more, or any of them.
    fn show_bet(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, k: f32, free: bool) {
        let p = ui.painter().clone();
        let round = CornerRadius::same((14.0 * k) as u8);
        p.rect_filled(r, round, Color32::from_black_alpha(110));
        p.rect_stroke(r, round, Stroke::new(1.0f32, col::GOLD_DARK.gamma_multiply(0.8)), StrokeKind::Inside);
        let side = 40.0 * k;
        let less = Rect::from_center_size(pos2(r.left() + side / 2.0 + 8.0 * k, r.center().y), Vec2::splat(side));
        let more = Rect::from_center_size(pos2(r.right() - side / 2.0 - 8.0 * k, r.center().y), Vec2::splat(side));
        let keyed = if self.poker.casino.info.is_none() && self.poker.casino.show.buys.is_none() { super::keys::bet_step(ui.ctx()) } else { 0 };
        let (all, top) = super::show_bets(s);
        // (Those that are mine to make; and what the next one there is takes, for whoever's at the last of them.)
        let bets = &all[..all.partition_point(|b| *b <= top)];
        let next = all.get(bets.len()).filter(|_| bets.last() == Some(&self.poker.casino.show.bet)).map(|b| opens(*b));
        for (b, step, tip) in [(less, -1i32, "Bet less"), (more, 1, next.as_deref().unwrap_or("Bet more"))] {
            let resp = ui.interact(b, ui.id().with(("show-bet", step)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
            look::dark_face(&p, &resp, b, 11.0 * k);
            let ink = Stroke::new(2.6 * k, if free { col::GOLD2 } else { col::MUTED.gamma_multiply(0.6) });
            let d = 7.5 * k;
            p.line_segment([b.center() - vec2(d, 0.0), b.center() + vec2(d, 0.0)], ink);
            if step > 0 {
                p.line_segment([b.center() - vec2(0.0, d), b.center() + vec2(0.0, d)], ink);
            }
            if (resp.clicked() || keyed == step) && free {
                let at = bets.iter().position(|b| *b == self.poker.casino.show.bet).unwrap_or(2) as i32;
                self.poker.casino.show.bet = bets[(at + step).clamp(0, bets.len() as i32 - 1) as usize];
            }
        }
        let mid = Rect::from_min_max(pos2(less.right(), r.top()), pos2(more.left(), r.bottom()));
        let resp = ui.interact(mid, ui.id().with("show-bet-pick"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Choose the bet");
        let bet = self.poker.casino.show.bet;
        p.text(pos2(mid.center().x, r.top() + 14.0 * k), Align2::CENTER_CENTER, "BET", theme::bold_font(11.5 * k), col::MUTED);
        let room = bet_room(&p, bet, mid.width(), k);
        words(&p, pos2(mid.center().x, r.top() + 35.0 * k), &chips_in(&p, bet, 22.0 * k, room, 12.5), 22.0 * k, room, col::GOLD2);
        if free {
            super::menus::under(&resp, egui::RectAlign::TOP_START, |ui| {
                super::menus::title(ui, "Your bet");
                if all.len() > rules::FIRST_BETS {
                    if let Some(b) = super::menus::stakes(ui, all, bet, top) {
                        self.poker.casino.show.bet = b;
                        ui.close();
                    }
                    return;
                }
                for &b in bets {
                    if super::menus::bet(ui, b == bet, b, &format!("{} chips", chips_text(b))).clicked() {
                        self.poker.casino.show.bet = b;
                        ui.close();
                    }
                }
            });
        }
    }

    /// One of the machine's other ways to play, with its picture: whether it's been pressed.
    #[allow(clippy::too_many_arguments)]
    fn show_way(&mut self, ui: &mut egui::Ui, r: Rect, k: f32, way: u8, name: &str, much: &str, on: bool, can: bool, badges: bool, tip: &str) -> bool {
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let u = &mut self.poker.casino.show;
        let Some(game) = u.on.as_mut() else { return false };
        let accent = game.accent();
        let resp = ui.interact(r, ui.id().with(("show-way", way)), if can { Sense::click() } else { Sense::hover() });
        let round = r.height() * 0.32;
        if on {
            p.add(egui::epaint::RectShape::filled(r.expand(1.0), CornerRadius::same(round as u8), accent.gamma_multiply(0.55)).with_blur_width(16.0 * k));
        }
        look::dark_face(&p, &resp, r, round);
        if on {
            look::fill(&p, r, round, 1, |_, y| mix(mix(accent, Color32::BLACK, 0.45), mix(accent, Color32::BLACK, 0.72), y));
            look::rim(&p, r, round, 1.75, |_, _, _| mix(accent, Color32::WHITE, 0.35));
        }
        let hot = ctx.animate_bool_with_time(resp.id.with("up"), resp.hovered() && can, 0.12);
        let side = r.height() * (1.14 + 0.08 * hot);
        let at = pos2(if badges { r.center().x } else { r.left() + r.height() * 0.50 }, r.center().y - 3.0 * k);
        if let Some((tex, uv)) = game.badge(&ctx, way, (side * ctx.pixels_per_point() * 1.2) as u32) {
            p.add(egui::epaint::RectShape::filled(Rect::from_center_size(at, Vec2::splat(side)), CornerRadius::ZERO, Color32::from_white_alpha(if can { 255 } else { 120 })).with_texture(tex, uv));
        }
        let ink = if can { Color32::WHITE } else { col::MUTED };
        if badges {
            let tag = Rect::from_center_size(pos2(r.center().x, r.bottom() - 7.0 * k), vec2(r.width() - 4.0 * k, 17.0 * k));
            p.rect_filled(tag, CornerRadius::same((8.0 * k) as u8), Color32::from_black_alpha(190));
            words(&p, tag.center(), much, 12.0 * k, tag.width() - 6.0 * k, col::GOLD2);
        } else {
            // (From where the picture ends, as big as it gets: "AFTER THE RAIN" touched the watering can's spout.)
            let (from, to) = (r.left() + r.height() * 1.13, r.right() - 12.0 * k);
            let mid = (from + to) / 2.0;
            words(&p, pos2(mid, r.center().y - 10.0 * k), &name.to_uppercase(), 14.5 * k, to - from, ink);
            words(&p, pos2(mid, r.center().y + 11.0 * k), much, 15.0 * k, to - from, col::GOLD2);
        }
        let label = name.to_string();
        resp.widget_info(move || egui::WidgetInfo::selected(egui::WidgetType::Button, can, on, &label));
        let resp = resp.on_hover_text(tip);
        can && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// What's been won, or what there is to do.
    fn show_won(&mut self, p: &Painter, r: Rect, k: f32, chips: u64, now: Instant, time: f64) {
        if r.width() < WON * k {
            return;
        }
        let u = &self.poker.casino.show;
        let won = u.on.as_ref().map_or(0, |g| rules::chips(u.at, g.paid()));
        let c = r.center();
        if u.short.is_some_and(|t| now.duration_since(t) < Duration::from_secs(4)) {
            words(p, c - vec2(0.0, 10.0 * k), "That takes more chips", 18.0 * k, r.width(), col::LOSE);
            words(p, c + vec2(0.0, 13.0 * k), &format!("You have {}. Bet less, or take your daily chips in the lobby.", chips_text(chips)), 13.5 * k, r.width(), col::MUTED);
            return;
        }
        if won > 0 {
            p.text(pos2(c.x, r.top() + 19.0 * k), Align2::CENTER_CENTER, if u.is() == Is::Still { "YOU WON" } else { "WIN" }, theme::bold_font(12.5 * k), col::MUTED);
            let text = chips_text(won);
            let wide = p.layout_no_wrap(text.clone(), theme::bold_font(34.0 * k), col::GOLD2).size().x;
            let size = 34.0 * k * ((r.width() - 8.0 * k) / wide).min(1.0);
            look::metal(p, pos2(c.x, c.y + 9.0 * k), Align2::CENTER_CENTER, &text, theme::bold_font(size), &look::GOLD, 0.6, look::gleam(time, 3.6, 0.0));
            return;
        }
        let quip = u.on.as_ref().map_or("", |g| g.quip(time));
        remark(p, c, quip, 17.0 * k, r.width(), mix(col::MUTED, Color32::WHITE, 0.25));
    }

    /// Spins that go by themselves: how many are left, or how many there are to be.
    fn show_auto(&mut self, ui: &mut egui::Ui, r: Rect, k: f32, is: Is) {
        let p = ui.painter().clone();
        let auto = self.poker.casino.show.auto;
        let (resp, ink) = look::icon_button(ui, r, "show-auto", auto.on(), "");
        if auto.on() {
            words(&p, r.center(), &auto.left_text(), 17.0 * k, r.width() - 8.0 * k, ink);
            if resp.on_hover_text("Stop").clicked() {
                self.poker.casino.show.auto.stop();
                self.poker.casino.show.next_at = None;
            }
            return;
        }
        arrows(&p, r.center(), r.width() * 0.27, 0.6, 2.2 * k, ink);
        p.text(r.center(), Align2::CENTER_CENTER, "A", theme::bold_font(13.0 * k), ink);
        let resp = resp.on_hover_text("Spins that go by themselves");
        if let Some(n) = super::auto::menu(&resp, &mut self.poker.casino.show.auto) {
            let u = &mut self.poker.casino.show;
            u.auto.left = n;
            u.ends |= is == Is::Still;
            if is == Is::Still {
                u.ends = false;
                u.next_at = Some(Instant::now());
            }
        }
    }

    /// The one there is to press.
    #[allow(clippy::too_many_arguments)]
    fn show_button(&mut self, ui: &mut egui::Ui, s: &ServerView, c: Pos2, rad: f32, is: Is, time: f64, page: Rect) {
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(rad * 2.0)), ui.id().with("show-spin"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let busy = self.poker.casino.info.is_some() || self.poker.casino.show.buys.is_some();
        let keyed = !busy && super::keys::pressed(ui.ctx(), super::keys::Move::SlotsSpin);
        let u = &mut self.poker.casino.show;
        let accent = u.on.as_ref().map_or(col::GOLD, |g| g.accent());
        // The arrows go round fast as it's asked for, slower while it goes, and hardly at rest.
        let dt = (time - u.turn.2).clamp(0.0, 0.1) as f32;
        let calm = match is {
            Is::Going => 3.4,
            _ => 0.0,
        };
        u.turn.1 += (calm - u.turn.1) * (1.0 - (-3.0 * dt).exp());
        u.turn = ((u.turn.0 + u.turn.1 * dt) % std::f32::consts::TAU, u.turn.1, time);
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
        let holding = resp.is_pointer_button_down_on() || !busy && super::keys::held(ui.ctx(), super::keys::Move::SlotsSpin);
        // (Let go after that, it isn't a press of its own.)
        let rushed = u.rushing;
        match (holding, u.held) {
            (true, None) => u.held = Some(time),
            (true, Some(t)) if is == Is::Asks || u.auto.on() => u.held = Some(t.max(time)),
            (true, Some(t)) => u.rushing |= time - t > HELD,
            (false, _) => (u.held, u.rushing) = (None, false),
        }
        let down = holding || keyed;
        let r = rad * (1.0 + 0.03 * hot - if down { 0.05 } else { 0.0 });
        let auto = u.auto;
        // What it says while it's asked how it goes on, where the machine has something for it to say.
        let answer = u.on.as_ref().filter(|_| is == Is::Asks).and_then(|g| g.button()).map(|b| b.0);
        let can = is != Is::Asks || answer.is_some();
        // (It calls a little, when there's nothing on.)
        let rest = is == Is::Still && !auto.on() && u.buys.is_none();
        if rest {
            let t = ((time * 0.45) % 1.0) as f32;
            let a = (1.0 - t).powi(2) * (t / 0.12).min(1.0);
            p.circle_stroke(c, r * (1.0 + 0.36 * t), Stroke::new(3.0 * (1.0 - t) + 0.5, accent.gamma_multiply(0.75 * a)));
        }
        p.add(egui::epaint::RectShape::filled(Rect::from_center_size(c + vec2(0.0, r * 0.10), Vec2::splat(r * 2.04)), CornerRadius::same(r.min(250.0) as u8), Color32::from_black_alpha(190)).with_blur_width(r * 0.34));
        radial(&p, c, r * 1.55, accent.gamma_multiply(0.34 + 0.20 * hot), Color32::TRANSPARENT);
        button_face(&p, c, r, accent, if can { 1.0 } else { 0.45 }, hot);
        let ink = Color32::WHITE.gamma_multiply(if can { 1.0 } else { 0.45 });
        if auto.on() {
            let q = r * 0.30;
            p.rect_filled(Rect::from_center_size(c - vec2(0.0, r * 0.08), Vec2::splat(q * 2.0)), CornerRadius::same((q * 0.3) as u8), ink);
            words(&p, c + vec2(0.0, r * 0.46), &format!("{} left", auto.left_text()), r * 0.21, r * 1.2, ink);
        } else if is == Is::Going {
            // (What it does then: on, faster.)
            for d in [-0.24f32, 0.16] {
                let at = c + vec2(r * d, 0.0);
                p.add(Shape::convex_polygon(vec![at + vec2(-r * 0.17, -r * 0.26), at + vec2(r * 0.25, 0.0), at + vec2(-r * 0.17, r * 0.26)], ink, Stroke::NONE));
            }
            arrows(&p, c, r * 0.66, u.turn.0, r * 0.075, ink.gamma_multiply(0.55));
        } else if let Some(answer) = answer {
            // (Down, and onto the ground.)
            let (at, wide) = (c - vec2(0.0, r * 0.22), Stroke::new(r * 0.10, ink));
            p.line_segment([at - vec2(0.0, r * 0.34), at + vec2(0.0, r * 0.06)], wide);
            p.add(Shape::convex_polygon(vec![at + vec2(-r * 0.24, -r * 0.02), at + vec2(r * 0.24, -r * 0.02), at + vec2(0.0, r * 0.26)], ink, Stroke::NONE));
            p.line_segment([at + vec2(-r * 0.34, r * 0.38), at + vec2(r * 0.34, r * 0.38)], Stroke::new(r * 0.075, ink));
            words(&p, c + vec2(0.0, r * 0.46), answer, r * 0.34, r * 1.3, ink);
        } else {
            arrows(&p, c, r * 0.46, u.turn.0, r * 0.115, ink);
        }
        let tip = match (auto.on(), is) {
            (true, _) => "Stop",
            (_, Is::Going) => "Faster",
            (_, Is::Asks) => answer.unwrap_or("How it goes on is up to you"),
            _ => "Spin",
        };
        resp.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Button, can, tip));
        let more = if tip == "Spin" { ". Hold it, and it keeps spinning." } else { "" };
        let clicked = resp.on_hover_text(format!("{}{more}", super::keys::with_key(tip, super::keys::Move::SlotsSpin))).clicked() && !rushed;
        let _ = page;
        if clicked || keyed {
            self.show_pressed(s);
        }
    }

    /// What can be bought, over the stage: which was, if one was.
    fn show_buys(&mut self, ui: &mut egui::Ui, s: &ServerView, m: &rules::Machine, page: Rect, time: f64) -> Option<u8> {
        let since = self.poker.casino.show.buys?;
        if self.poker.casino.show.is() != Is::Still {
            self.poker.casino.show.buys = None;
            return None;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(page);
        let t = (time - since) as f32;
        let over = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0.0, 1.0);
        let dark = Color32::from_rgb(6, 5, 16);
        p.rect_filled(page, 0.0, dark.gamma_multiply(0.86 * over(0.0, 0.16)));
        let all: Vec<(u8, &rules::Play)> = m.plays.iter().enumerate().filter(|(_, w)| !w.spins).map(|(i, w)| (i as u8, w)).collect();
        let lies = wares(page, all.len());
        // (Behind the words over the cards nothing's to be seen of the machine: names on its reels showed through between them.)
        let under = lies.cards.first().map_or(page.top(), |r| r.top());
        let head = Rect::from_min_max(page.min, pos2(page.right(), page.top() + (under - page.top()) * 0.32 / 0.255));
        look::fill(&p, head, 0.0, 1, |_, y| dark.gamma_multiply(0.94 * over(0.0, 0.16) * (1.0 - ((y - 0.68) / 0.32).clamp(0.0, 1.0))));
        let aside = ui.interact(page, ui.id().with("show-buys-aside"), Sense::click());
        let (k, card) = (lies.k, CARD * lies.k);
        look::metal(&p, lies.title, Align2::CENTER_CENTER, "WHY WAIT?", theme::bold_font(54.0 * k), &look::GOLD, 0.7, look::gleam(time, 4.0, 0.0));
        words(&p, lies.line, "Each pays back what a spin does: about 99 of every 100, over time.", (20.0 * k).max(12.5), page.width() * 0.9, col::TEXT);
        let (bet, chips) = (self.poker.casino.show.bet, super::chips_now(s));
        let mut out = None;
        let mut on_card = false;
        for (i, (way, play)) in all.iter().enumerate() {
            let up = super::ease_back(over(0.05 + 0.08 * i as f32, 0.36 + 0.08 * i as f32));
            let r = lies.cards[i].translate(vec2(0.0, (1.0 - up) * 90.0 * k));
            let resp = ui.interact(r, ui.id().with(("show-buy", *way)), Sense::click());
            on_card |= resp.hovered();
            let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
            let u = &mut self.poker.casino.show;
            let Some(game) = u.on.as_mut() else { return None };
            let accent = game.accent();
            let round = 26.0 * k;
            radial(&p, r.center(), card.y * 0.78, accent.gamma_multiply((0.20 + 0.25 * hot) * up), Color32::TRANSPARENT);
            look::fill(&p, r, round, 1, |_, y| mix(Color32::from_rgb(40, 34, 84), Color32::from_rgb(16, 13, 36), y));
            look::gold_rim(&p, r, round, 2.0 + hot, 0.4 + 0.6 * hot);
            let side = card.x * (0.66 + 0.03 * hot);
            let at = pos2(r.center().x, r.top() + card.y * 0.29 + (time as f32 * 1.7 + i as f32).sin() * 3.0 * k);
            if let Some((tex, uv)) = game.badge(&ctx, *way, (side * ctx.pixels_per_point()) as u32) {
                p.add(egui::epaint::RectShape::filled(Rect::from_center_size(at, Vec2::splat(side)), CornerRadius::ZERO, Color32::WHITE).with_texture(tex, uv));
            }
            if !play.mark.is_empty() {
                flag(&p, r.center_top(), play.mark, k, time);
            }
            words(&p, pos2(r.center().x, r.top() + card.y * 0.600), play.name, 27.0 * k, card.x - 28.0 * k, Color32::WHITE);
            let g = tells(&ctx, play.says, k);
            p.galley(pos2(r.center().x, r.top() + card.y * 0.655), g, col::TEXT);
            let cost = casino::feature::cost(bet, play.price);
            let can = cost <= chips;
            let sure = u.sure.is_some_and(|(w, at)| w == *way && at.elapsed() < Duration::from_secs(3));
            let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 48.0 * k), vec2(card.x - 44.0 * k, 60.0 * k));
            let pressed = ui.interact(b, ui.id().with(("show-buy-go", *way)), if can { Sense::click() } else { Sense::hover() }).on_hover_cursor(egui::CursorIcon::PointingHand);
            on_card |= pressed.hovered();
            if can {
                look::gold_face(&p, &pressed, b, 14.0 * k);
                let text = if sure { format!("Sure? {}", chips_text(cost)) } else { chips_text(cost) };
                words(&p, b.center() + vec2(0.0, f32::from(u8::from(pressed.is_pointer_button_down_on()))), &text, 26.0 * k, b.width() - 16.0 * k, Color32::from_rgb(0x3a, 0x1c, 0x04));
            } else {
                let text = format!("{} · you have {}", chips_text(cost), chips_text(chips));
                let size = (15.0 * k).max(11.5);
                let wide = p.layout_no_wrap(text.clone(), theme::bold_font(size), col::MUTED).size().x;
                look::quiet_button(&p, b, &text, size * ((b.width() - 12.0 * k) / wide.max(1.0)).min(1.0));
            }
            let name = format!("{}: {} chips", play.name, chips_text(cost));
            pressed.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Button, can, &name));
            if can && pressed.clicked() {
                if sure {
                    out = Some(*way);
                } else {
                    u.sure = Some((*way, Instant::now()));
                }
            }
        }
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if esc || aside.clicked() && !on_card && t > 0.2 {
            self.poker.casino.show.buys = None;
        }
        out
    }
}

/// The least room what's won is said in (of the full size).
const WON: f32 = 120.0;

/// A card of what's bought, at its full size, and what's between two.
const CARD: Vec2 = vec2(360.0, 480.0);
const APART: f32 = 44.0;

/// Where what's bought goes on a page.
struct Wares {
    /// How big it all is, of its full size.
    k: f32,
    /// The middle of its title, and of the line under it.
    title: Pos2,
    line: Pos2,
    cards: Vec<Rect>,
}

/// So many cards on that page. On a wide one they stand side by side. On a narrow one (two games beside each other, or four) that made them so small that what
/// they say couldn't be read, or put them past its edges: there they go in rows, as big as the page lets them be.
fn wares(page: Rect, n: usize) -> Wares {
    let (w, h, c) = (page.width(), page.height(), page.center().x);
    let (n, wide) = (n.max(1), |across: usize| CARD.x * across as f32 + APART * (across as f32 - 1.0));
    let one = (w / 1500.0).min(h / 820.0).max(0.42);
    // (What's over the cards and under them, of the full size.)
    let (over, foot) = (209.0, 30.0);
    let (mut across, mut k) = (n, 0.0);
    for a in (1..=n).rev() {
        let down = n.div_ceil(a) as f32;
        let most = ((w - 40.0) / wide(a)).min(h / (over + CARD.y * down + APART * (down - 1.0) + foot)).min(one.max(0.86));
        if most > k + 0.001 {
            (across, k) = (a, most);
        }
    }
    if k <= one * 1.05 && wide(n) * one <= w - 12.0 {
        let left = c - wide(n) * one / 2.0;
        let cards = (0..n).map(|i| Rect::from_min_size(pos2(left + i as f32 * (CARD.x + APART) * one, page.top() + h * 0.255), CARD * one)).collect();
        return Wares { k: one, title: pos2(c, page.top() + h * 0.115), line: pos2(c, page.top() + h * 0.19), cards };
    }
    let down = n.div_ceil(across);
    let top = page.top() + (h - (over + CARD.y * down as f32 + APART * (down as f32 - 1.0) + foot) * k).max(0.0) * 0.42;
    let cards = (0..n)
        .map(|i| {
            // (A last row that isn't full is in the middle.)
            let here = across.min(n - i / across * across);
            let left = c - wide(here) * k / 2.0;
            Rect::from_min_size(pos2(left + (i % across) as f32 * (CARD.x + APART) * k, top + (over + (i / across) as f32 * (CARD.y + APART)) * k), CARD * k)
        })
        .collect();
    Wares { k, title: pos2(c, top + 94.0 * k), line: pos2(c, top + 156.0 * k), cards }
}

/// What one of them is, on its card under its name, as far as its button: to be read, so as big as it goes there where the card's a small one.
fn tells(ctx: &egui::Context, says: &str, k: f32) -> Arc<egui::Galley> {
    let lay = |size: f32| {
        let mut job = egui::text::LayoutJob::simple(says.to_string(), theme::font(size), col::TEXT, (CARD.x - 44.0) * k);
        job.halign = egui::Align::Center;
        ctx.fonts_mut(|f| f.layout_job(job))
    };
    let (own, room) = (17.0 * k, (CARD.y * (1.0 - 0.655) - 80.0) * k);
    let mut size = own.max(11.5);
    let mut g = lay(size);
    while size > own && g.size().y > room {
        size = (size - 0.25).max(own);
        g = lay(size);
    }
    g
}

/// How much more than a spin it is: "+25%".
fn more_of(price: u64) -> String {
    format!("+{}%", price.saturating_sub(100))
}

/// How high the bar is, under a page with which it's that big.
fn high(both: Vec2) -> f32 {
    (both.y * 0.115).clamp(66.0, 108.0).min(both.x * 0.115).max(52.0)
}

/// Where the button is, and how far round. (The stage knows it too: nothing that's to be read on a page lies under it.)
fn button_at(bar: Rect, k: f32) -> (Pos2, f32) {
    (pos2(bar.right() - 74.0 * k, bar.center().y - 15.0 * k), 58.0 * k)
}

/// How the bar's things go in its width.
#[derive(Clone, Copy, Debug)]
struct Fit {
    /// How big it all is, of its full size.
    k: f32,
    /// Its other ways to play are their pictures alone.
    badges: bool,
    /// How wide the bet is, those, and what's bought (of the full size).
    bet: f32,
    way: f32,
    buy: f32,
}

/// The least the bet's as wide as, and how much more the longest there is takes to be as big as the others.
const BET: f32 = 176.0;
const LONGER: f32 = 38.0;

/// What there is between the bet's number and the buttons beside it. (Ten million all but touched them.)
const BESIDE: f32 = 6.0;

impl Fit {
    fn of(bar: Vec2, ways: bool, buys: bool) -> Fit {
        // (What's always there: the four, the bet, spins by themselves, the button.)
        let always = 14.0 + 70.0 + BET + 12.0 + 14.0 + 46.0 + 14.0 + 116.0 + 16.0;
        let with = |way: f32, buy: f32| always + if ways { way + 12.0 } else { 0.0 } + if buys { buy + 14.0 } else { 0.0 };
        // (A bet's a longer number since it may be ten million: it has what's over, once there's room for what's won, or where that has none anyway. Everything else is where it was.)
        let fit = |k: f32, badges: bool, way: f32, buy: f32| {
            let left = bar.x / k - with(way, buy);
            let over = if left < WON { left } else { left - 170.0 };
            Fit { k, badges, bet: BET + over.clamp(0.0, LONGER), way, buy }
        };
        let k = bar.y / BAR;
        // (What's won is read best with some room round it.)
        if bar.x >= (with(190.0, 226.0) + 170.0) * k {
            return fit(k, false, 190.0, 226.0);
        }
        if bar.x >= (with(166.0, 196.0) + 20.0) * k {
            return fit(k, false, 166.0, 196.0);
        }
        fit(k.min(bar.x / with(66.0, 66.0)), true, 66.0, 66.0)
    }
}

/// So many chips, in full where that can be read (`size`, or as big as there's room for, but no less than `least` points), else in short: "10M".
fn chips_in(p: &Painter, n: u64, size: f32, room: f32, least: f32) -> String {
    let all = chips_text(n);
    let wide = p.layout_no_wrap(all.clone(), theme::bold_font(size), Color32::WHITE).size().x;
    if size * (room / wide.max(1.0)).min(1.0) >= least.min(size) { all } else { chips_short(n) }
}

/// The room the bet's number has of what's between its buttons: [`BESIDE`] is left at either side, or half of it where the number would get smaller than what's read about it.
fn bet_room(p: &Painter, bet: u64, between: f32, k: f32) -> f32 {
    let wide = p.layout_no_wrap(chips_text(bet), theme::bold_font(22.0 * k), Color32::WHITE).size().x;
    let room = between - 2.0 * BESIDE * k;
    if room >= wide || 22.0 * k * room / wide.max(1.0) >= 15.0 { room } else { between - BESIDE * k }
}

/// What a bet that's nobody's by itself takes.
fn opens(bet: u64) -> String {
    format!("{} a spin opens at {} chips", chips_text(bet), chips_text(rules::opens_at(bet)))
}

/// The word on a bet that's come down to the `most` there is: `next`, the one above that, where this house has one (else it's another house, which takes no more than that).
fn comes_down(next: Option<u64>, most: u64) -> super::news::News {
    use super::news::{Kind, News};
    match next {
        Some(b) => News::new(Kind::Note, "Your bet", format!("Back to {} a spin", chips_text(most))).about(format!("{}.", opens(b))),
        None => News::new(Kind::Note, "Your bet", format!("{} a spin is the most here", chips_text(most))),
    }
}

/// What a dearer play begins with, on a tag of its own over the middle of the card's upper edge. (On the card's picture it lay across what's to be seen there.)
fn flag(p: &Painter, at: Pos2, text: &str, k: f32, time: f64) {
    let (text, font) = (text.replace('x', "×"), theme::bold_font(24.0 * k));
    let wide = p.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE).size().x;
    let r = Rect::from_center_size(at, vec2(wide + 44.0 * k, 42.0 * k));
    let round = r.height() / 2.0;
    radial(p, at, r.width() * 0.95, Color32::from_rgb(255, 96, 24).gamma_multiply(0.36 + 0.10 * (time * 2.2).sin() as f32), Color32::TRANSPARENT);
    look::shadow(p, r, round, 0.8);
    look::fill(p, r, round, 1, |_, y| mix(Color32::from_rgb(255, 138, 42), Color32::from_rgb(190, 26, 16), y));
    look::gold_rim(p, r, round, (2.4 * k).max(1.5), 0.8);
    look::lettering(p, at, Align2::CENTER_CENTER, &text, font, &[(0.0, Color32::WHITE), (1.0, Color32::from_rgb(255, 238, 200))], Color32::from_rgb(112, 14, 6), Color32::WHITE, 0.0, look::gleam(time, 3.4, 0.4));
}

/// Words in the middle of `at`, as big as they fit.
fn words(p: &Painter, at: Pos2, text: &str, size: f32, room: f32, ink: Color32) {
    let wide = p.layout_no_wrap(text.to_string(), theme::bold_font(size), ink).size().x;
    p.text(at, Align2::CENTER_CENTER, text, theme::bold_font(size * (room / wide.max(1.0)).min(1.0)), ink);
}

/// Words in the middle of there: on one line where they fit, or else on two about as long as each other. (Smaller only where that's not enough: they're to be read.)
fn remark(p: &Painter, at: Pos2, text: &str, size: f32, room: f32, ink: Color32) {
    let g = in_two(|size, room| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), theme::bold_font(size), ink, room);
        job.halign = egui::Align::Center;
        p.layout_job(job)
    }, size, room);
    p.galley(pos2(at.x, at.y - g.size().y / 2.0), g, ink);
}

fn in_two(lay: impl Fn(f32, f32) -> Arc<egui::Galley>, size: f32, room: f32) -> Arc<egui::Galley> {
    let (mut size, mut g) = (size, lay(size, room));
    while g.rows.len() > 2 && size > 7.0 {
        size *= 0.93;
        g = lay(size, room);
    }
    if g.rows.len() == 2 {
        // (As narrow as two lines can be, so there's no word left on one by itself.)
        let (mut less, mut enough) = (room / 2.0, room);
        for _ in 0..6 {
            let mid = (less + enough) / 2.0;
            if lay(size, mid).rows.len() > 2 {
                less = mid;
            } else {
                enough = mid;
            }
        }
        g = lay(size, enough);
    }
    g
}

/// Two arrows after each other round a circle.
fn arrows(p: &Painter, c: Pos2, r: f32, turn: f32, wide: f32, ink: Color32) {
    for half in 0..2 {
        let from = turn + half as f32 * std::f32::consts::PI;
        let long = 2.20;
        let on = |a: f32, r: f32| c + vec2(a.cos(), a.sin()) * r;
        let arc: Vec<Pos2> = (0..=18).map(|i| on(from + long * i as f32 / 18.0, r)).collect();
        p.add(Shape::line(arc, Stroke::new(wide, ink)));
        let end = from + long;
        let (tip, out, inside) = (on(end + 0.62, r), on(end - 0.06, r + wide * 1.7), on(end - 0.06, r - wide * 1.7));
        p.add(Shape::convex_polygon(vec![tip, out, inside], ink, Stroke::NONE));
    }
}

/// The button: a gold ring round a dome of the machine's colour.
fn button_face(p: &Painter, c: Pos2, r: f32, accent: Color32, lit: f32, hot: f32) {
    let ring = |a: f32| {
        // (Lit from over the left shoulder, with a second light from below.)
        let up = (a + 2.2).cos();
        let low = (a - 1.1).cos().max(0.0).powi(6);
        let base = mix(Color32::from_rgb(112, 70, 18), Color32::from_rgb(255, 226, 146), 0.5 + 0.5 * up);
        mix(base, Color32::from_rgb(255, 250, 226), 0.55 * low + 0.12 * hot)
    };
    let (deep, bright) = (mix(accent, Color32::from_rgb(8, 6, 30), 0.72), mix(accent, Color32::from_rgb(20, 40, 160), 0.30));
    let face = |k: f32, a: f32| {
        let top = 0.5 - 0.5 * a.sin();
        mix(mix(bright, deep, k * k), Color32::WHITE, 0.10 * top * k)
    };
    let dim = |x: Color32| mix(Color32::from_rgb(30, 28, 44), x, lit);
    const N: u32 = 72;
    let stops: [(f32, bool); 6] = [(1.0, true), (0.90, true), (0.885, false), (0.70, false), (0.40, false), (0.0, false)];
    let mut m = egui::Mesh::default();
    for (at, gold) in stops {
        for i in 0..=N {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            let x = if gold { mix(ring(a), Color32::BLACK, if at < 0.95 { 0.30 } else { 0.0 }) } else { face(at / 0.885, a) };
            m.colored_vertex(c + vec2(a.cos(), a.sin()) * r * at, dim(x));
        }
    }
    let row = N + 1;
    for s in 0..stops.len() as u32 - 1 {
        for i in 0..N {
            let (a, b) = (s * row + i, (s + 1) * row + i);
            m.add_triangle(a, a + 1, b);
            m.add_triangle(b, a + 1, b + 1);
        }
    }
    p.add(m);
    // (Soft at its edges, as anything drawn in lines is.)
    p.circle_stroke(c, r, Stroke::new(1.2f32, dim(Color32::from_rgb(120, 78, 22))));
    p.circle_stroke(c, r * 0.89, Stroke::new(1.6f32, dim(Color32::from_rgb(70, 42, 12))));
    // The light on the dome.
    let shine: Vec<Pos2> = (0..=28).map(|i| std::f32::consts::PI * (1.0 + i as f32 / 28.0)).map(|a| c + vec2(a.cos() * r * 0.70, a.sin() * r * 0.74 - r * 0.02)).collect();
    let low = (1..28).map(|i| std::f32::consts::PI * (2.0 - i as f32 / 28.0)).map(|a| c + vec2(a.cos() * r * 0.70, a.sin() * r * 0.36 - r * 0.02));
    let mut g = egui::Mesh::default();
    let low: Vec<Pos2> = std::iter::once(shine[28]).chain(low).chain(std::iter::once(shine[0])).rev().collect();
    for (a, b) in shine.iter().zip(&low) {
        g.colored_vertex(*a, Color32::from_white_alpha((70.0 * lit) as u8));
        g.colored_vertex(*b, Color32::from_white_alpha(0));
    }
    for i in 0..28u32 {
        g.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
        g.add_triangle(2 * i + 1, 2 * i + 3, 2 * i + 2);
    }
    p.add(g);
}

/// A note of music, crossed out where there's to be none.
fn note(p: &Painter, r: Rect, ink: Color32, off: bool) {
    let (w, h) = (r.width(), r.height());
    let s = Stroke::new((w * 0.11).max(1.2), ink);
    let (a, b) = (r.min + vec2(w * 0.32, h * 0.82), r.min + vec2(w * 0.84, h * 0.70));
    for x in [a, b] {
        p.circle_filled(x - vec2(w * 0.12, 0.0), w * 0.15, ink);
        p.line_segment([x, pos2(x.x, x.y - h * 0.62)], s);
    }
    p.line_segment([pos2(a.x, a.y - h * 0.62), pos2(b.x, b.y - h * 0.62)], Stroke::new((w * 0.2).max(2.0), ink));
    if off {
        p.line_segment([r.left_top(), r.right_bottom()], Stroke::new((w * 0.13).max(1.4), col::LOSE));
    }
}

fn lightning(p: &Painter, r: Rect, ink: Color32) {
    let at = |x: f32, y: f32| r.min + vec2(r.width() * x, r.height() * y);
    p.add(Shape::convex_polygon(vec![at(0.60, 0.02), at(0.20, 0.58), at(0.52, 0.56)], ink, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![at(0.40, 0.98), at(0.80, 0.42), at(0.48, 0.44)], ink, Stroke::NONE));
}

/// It's on its way: its name, and a light going along under that.
fn comes(p: &Painter, r: Rect, name: &str, time: f64) {
    p.rect_filled(r, 0.0, Color32::from_rgb(10, 9, 22));
    let k = (r.width() / 1500.0).clamp(0.4, 1.4);
    look::metal(p, r.center() - vec2(0.0, 20.0 * k), Align2::CENTER_CENTER, &name.to_uppercase(), theme::bold_font(46.0 * k), &look::GOLD, 0.6, look::gleam(time, 1.4, 0.0));
    let line = Rect::from_center_size(r.center() + vec2(0.0, 34.0 * k), vec2(260.0 * k, 4.0 * k));
    let at = (time * 0.9 % 1.0) as f32;
    look::fill(p, line, 2.0 * k, 40, |x, _| mix(Color32::from_rgb(40, 34, 60), col::GOLD2, (1.0 - (x - at).abs() * 5.0).max(0.0)));
}

/// Its poster with its name on it, in the middle of a page that has nothing else yet: what that's drawn with, how big it is, and where there's a line under it.
fn on_its_poster(ui: &mut egui::Ui, r: Rect, m: &rules::Machine) -> (Painter, f32, Rect) {
    let (p, ctx) = (ui.painter().with_clip_rect(r.intersect(ui.clip_rect())), ui.ctx().clone());
    p.rect_filled(r, 0.0, Color32::from_rgb(10, 9, 22));
    // (All of it goes by this: how big it is on a page of the usual size.)
    let k = (r.height() / 820.0).min(r.width() / 620.0).clamp(0.38, 1.3);
    let (high, under) = (500.0 * k, 96.0 * k);
    let card = Rect::from_center_size(r.center() - vec2(0.0, under / 2.0), vec2(high * 0.75, high));
    radial(&p, card.center(), high * 0.95, col::EMBER.gamma_multiply(0.20), Color32::TRANSPARENT);
    let art = super::floor::tile(m.id);
    let resp = ui.interact(card, ui.id().with(("fetched", m.id)), Sense::hover());
    let (shown, _) = super::lobby::poster(&p, &ctx, &resp, card, super::floor::poster(&art), col::GOLD);
    super::floor::name_on(&p, shown, &art, 18.0 * k);

    (p, k, Rect::from_min_size(pos2(card.left(), card.bottom() + 50.0 * k), vec2(card.width(), 12.0 * k)))
}

/// It's played there by other numbers than this Pyr has for it: newer ones, or older. Its poster, and when it's to be played again.
fn elsewhere(ui: &mut egui::Ui, r: Rect, m: &rules::Machine, newer: bool) {
    let (p, k, line) = on_its_poster(ui, r, m);
    let (what, when) = if newer { ("There's a newer one here", "It's yours to play once Pyr's updated") } else { ("Yours is newer than this one", "It's yours to play once the server's updated") };
    p.text(pos2(line.center().x, line.top() - 14.0 * k), Align2::CENTER_CENTER, what, theme::bold_font(19.0 * k), col::TEXT);
    p.text(pos2(line.center().x, line.top() + 13.0 * k), Align2::CENTER_CENTER, when, theme::font(15.5 * k), look::QUIET);
}

/// It's being fetched, which it is once: its poster with its name, and under that how much of it has come; or that it couldn't be had, and a button to ask for it again. Whether that was
/// pressed.
fn fetches(ui: &mut egui::Ui, r: Rect, m: &rules::Machine, seen: Seen) -> bool {
    let (p, k, line) = on_its_poster(ui, r, m);
    let words = line.top() - 17.0 * k;
    if let Seen::No(secs) = seen {
        p.text(pos2(line.center().x, words), Align2::CENTER_CENTER, "The download stopped.", theme::bold_font(17.0 * k), col::TEXT);
        let b = Rect::from_center_size(pos2(line.center().x, line.top() + 22.0 * k), vec2(150.0, 42.0) * k);
        let pressed = look::gold_button(ui, b, ("again", m.id), "Try again", 17.0 * k).clicked();
        p.text(pos2(line.center().x, b.bottom() + 16.0 * k), Align2::CENTER_CENTER, format!("Trying by itself in {secs} s"), theme::font(14.0 * k), look::QUIET);
        return pressed;
    }
    let come = if let Seen::Comes(c) = seen { c.clamp(0.0, 1.0) } else { 0.0 };
    // (It comes in pieces: the bar goes on smoothly between them.)
    let come = ui.ctx().animate_value_with_time(ui.id().with(("come", m.id)), come, 0.25);
    p.text(pos2(line.left(), words), Align2::LEFT_CENTER, "Getting it ready", theme::bold_font(17.0 * k), col::TEXT);
    p.text(pos2(line.right(), words), Align2::RIGHT_CENTER, format!("{:.0}%", come * 100.0), theme::bold_font(17.0 * k), col::GOLD2);
    look::progress(&p, line, come, col::GOLD);
    p.text(pos2(line.center().x, line.bottom() + 20.0 * k), Align2::CENTER_CENTER, "Only the first time you play it", theme::font(14.0 * k), look::QUIET);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.18) A machine that's being fetched: its poster, how far it is, and what's said under it are all on the page and clear of one another, however big that is; and a button to ask for
    /// it again only where it couldn't be had.
    #[test]
    fn what_comes_is_all_on_its_page() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let m = rules::machine(rules::FIRST).unwrap();
        for size in [vec2(1288.0, 813.0), vec2(640.0, 420.0), vec2(420.0, 900.0), vec2(2560.0, 1300.0), vec2(340.0, 360.0)] {
            for seen in [Seen::Comes(0.54), Seen::Comes(1.0), Seen::No(12)] {
                let mut words = Vec::new();
                for _ in 0..2 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), max_texture_side: Some(8192), ..Default::default() };
                    let out = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| assert!(!fetches(ui, ui.max_rect(), m, seen)));
                    });
                    words = out.shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
                }
                let page = Rect::from_min_size(Pos2::ZERO, size);
                assert!(words.iter().all(|w| page.contains_rect(w.1)), "{size}: {words:?}");
                let said = |t: &str| words.iter().find(|w| w.0 == t).map(|w| w.1);
                let all: Vec<Rect> = match seen {
                    Seen::No(_) => ["The download stopped.", "Try again", "Trying by itself in 12 s"].map(|t| said(t).expect(t)).to_vec(),
                    _ => ["Getting it ready", "Only the first time you play it"].map(|t| said(t).expect(t)).into_iter().chain(words.iter().find(|w| w.0.ends_with('%')).map(|w| w.1)).collect(),
                };
                assert_eq!(all.len(), 3);
                assert!(all.iter().enumerate().all(|(i, a)| all[..i].iter().all(|b| !a.intersects(*b))), "{size}: {words:?}");
                assert_eq!(said("Try again").is_some(), matches!(seen, Seen::No(_)));
            }
        }
    }

    /// (Dec 29) A machine that's been left goes after a while, with all it has; it plays no more by itself then, and it's set up as I had it when I'm back. In the middle of a round it waits for
    /// me, as long as my chips do.
    #[test]
    fn a_machine_thats_left_is_let_go_of() {
        let (n, t) = (rules::FIRST, Instant::now());
        let sat = || {
            let mut u = ShowUi { bet: 500, quick: true, ..Default::default() };
            u.sets_up(n);
            (u.play, u.auto.left, u.seen) = (1, 50, Some(t));
            u
        };
        let after = |u: &mut ShowUi, wait: Duration| {
            u.rests(t + wait);
            u.on.is_some()
        };
        let second = Duration::from_secs(1);
        let mut u = sat();
        assert!(after(&mut u, LEFT) && u.auto.on(), "a look at the chat is no leaving");
        assert!(!after(&mut u, LEFT + second) && !u.auto.on());
        u.sets_up(n);
        assert_eq!((u.on.is_some(), u.bet, u.play, u.quick, u.auto.on()), (true, 500, 1, true, false));
        u.sets_up(n + 1);
        assert_eq!((u.bet, u.play), (500, 0), "another machine has other ways to play");
        // A round that's still going on.
        let mut u = sat();
        u.waiting = Some(t);
        assert!(after(&mut u, LEFT * 5) && after(&mut u, WAITS) && !after(&mut u, WAITS + second));
        // One that nobody's seen yet.
        let mut u = sat();
        u.seen = None;
        assert!(after(&mut u, WAITS * 2));
    }

    /// (Dec 29) A game that's been left has stopped, whichever way it was left and whichever game it was: it began again as its page was there again, with my chips. As long as its page is there it goes on,
    /// and over a look elsewhere too.
    #[test]
    fn a_game_thats_left_has_stopped() {
        use super::super::CasinoUi;
        use pyr_poker::casino::Game;
        let (t, second) = (Instant::now(), Duration::from_secs(1));
        let all = [Soon::Slots(Default::default()), Soon::Dragon(Default::default()), Soon::Row(Default::default()), Soon::Show(0), Soon::Reels(false), Soon::Dice, Soon::Keno, Soon::Plinko];
        let sat = |game: Game, machine: u8| {
            let mut c = CasinoUi { game: Some(game), ..Default::default() };
            c.reels.machine = machine;
            c.plays_here(false, t);
            for a in [&mut c.slots.auto, &mut c.dragon.auto, &mut c.row.auto, &mut c.show.auto, &mut c.reels.auto, &mut c.dice.auto, &mut c.keno.auto, &mut c.plinko.auto] {
                a.left = super::super::auto::FOREVER;
            }
            c
        };
        let on = |c: &CasinoUi| {
            let many = all.iter().filter(|g| g.by_itself(c)).count();
            assert!(many == 0 || many == all.len(), "some of them have stopped and others haven't");
            many > 0
        };
        for (game, machine) in [(Game::Dice, 0), (Game::Keno, 0), (Game::Plinko, 0), (Game::Slots, 0), (Game::Dragon, 0), (Game::Reels, 3), (Game::Reels, rules::FIRST)] {
            // An hour of it, looking elsewhere for most of a minute each time.
            let mut c = sat(game, machine);
            (1..=80u32).for_each(|i| c.plays_here(false, t + second * 45 * i));
            assert!(on(&c), "{game:?}");
            // A minute on Home, or with Pyr down in the taskbar.
            c.plays_here(false, t + second * (45 * 80 + 61));
            assert!(!on(&c), "{game:?}: it was left for more than a minute");
            // The lobby (that's where I'm back to from a channel too), a poker table or a tournament, another game, and another machine.
            for left in 0..4 {
                let mut c = sat(game, machine);
                match left {
                    0 => c.game = None,
                    1 => {}
                    2 => c.game = Some(Game::Blackjack),
                    _ if game == Game::Reels => c.reels.machine += 1,
                    _ => c.game = Some(Game::Reels),
                }
                c.plays_here(left == 1, t + second);
                assert!(!on(&c), "{game:?}, left as {left}");
                // (And back at it at once.)
                (c.game, c.reels.machine) = (Some(game), machine);
                c.plays_here(false, t + second * 2);
                assert!(!on(&c), "{game:?}, left as {left}: it began again");
            }
        }
        // Every page there is says so as it's drawn, before anything on it can play.
        let code = include_str!("../poker/mod.rs");
        let page = &code[code.find("pub fn poker_page(").expect("the page they all go through")..];
        assert!(page[..page.find("self.poker_page_inner(").unwrap()].contains("self.poker.casino.plays_here("));
    }

    /// (Dec 29) The same machine is open on two pages of mine. A round that's begun on the other, at its own bet, is on this one as well: nothing goes on by itself here after it (it went on at the other
    /// page's bet, a hundred thousand chips a spin where a hundred was set). And when I'd just asked for one of my own as it came, it isn't taken for that.
    #[test]
    fn a_round_of_another_page_stops_what_goes_by_itself() {
        // (A bonus that's bought, of a house whose seed was `word`: it waits to hear how it goes on.)
        let bought = |word: u8, bet: u64| {
            let (bet, all) = (rules::Bet { machine: rules::FIRST, bet, play: 2, kept: 0 }, [word; 32]);
            Open { bet, nonce: 0, commit: [word; 32], client_seed: [0; 32], seeds: vec![rules::to_hex(&rules::part_seed(&all, 0))], said: Vec::new(), since: None }
        };
        let now = Instant::now();
        let sat = || {
            let mut u = ShowUi { bet: 100, ..Default::default() };
            u.sets_up(rules::FIRST);
            (u.auto.left, u.next_at, u.held) = (super::super::auto::FOREVER, Some(now), Some(1.0));
            u
        };
        let stopped = |u: &ShowUi, bet: u64| {
            assert_eq!((u.auto.on(), u.next_at, u.held), (false, None, Some(f64::INFINITY)));
            assert_eq!((u.bet, u.at, u.waiting, u.is()), (bet, bet, None, Is::Going));
        };
        // Between two spins of its own.
        let mut u = sat();
        assert!(u.hears_of([2; 32], Some(1)) && u.tells(&bought(2, 100_000), false));
        stopped(&u, 100_000);
        // With a spin of its own on its way: that one if it's that, whatever else comes if it isn't. (The same word and another bet: I'd given up on the first, and asked again.)
        for (word, bet) in [(1, 100), (2, 100_000), (2, 100), (1, 500)] {
            let mut u = sat();
            (u.waiting, u.asked) = (Some(now), Some(([1; 32], 100, 2)));
            u.on.as_mut().unwrap().buys(100, &mut u.here);
            assert!(u.hears_of([word; 32], Some(1)) && u.tells(&bought(word, bet), false));
            if (word, bet) == (1, 100) {
                assert_eq!((u.auto.on(), u.next_at, u.bet, u.at, u.waiting), (true, Some(now), 100, 100, None), "it's what I've asked for");
            } else {
                stopped(&u, bet);
            }
        }
        // And once that's been seen, what I'd set here is what the next one goes for. (It stayed at the other page's hundred thousand.)
        let mut u = sat();
        u.play = 1;
        assert!(u.tells(&bought(2, 100_000), false) && u.bet == 100_000);
        u.seen_it_all();
        assert_eq!((u.bet, u.play, u.set), (100, 1, None));
        assert!(u.tells(&bought(3, 5_000), false));
        u.sets_up(rules::FIRST);
        assert_eq!((u.bet, u.play, u.set), (100, 1, None), "nor if it's lost in the middle of it");
        // And what's more of a round that's on both of them goes on on both.
        let mut u = sat();
        assert!(u.tells(&bought(2, 100), false));
        u.auto.left = 10;
        let more = Open { said: vec![1], seeds: (0..2).map(|n| rules::to_hex(&rules::part_seed(&[2; 32], n))).collect(), ..bought(2, 100) };
        assert!(u.hears_of([2; 32], Some(2)) && u.tells(&more, false) && u.auto.on());
    }

    /// (Dec 29) A machine beside the one I'm at is unheard and goes on; and its time never goes back, whether it goes by the screen's or by the beat.
    #[test]
    fn a_machine_beside_mine_is_unheard() {
        assert_eq!(loud(0.8, false, false, false), (0.8, 1.0));
        assert_eq!(loud(0.8, true, false, false).0, 0.0);
        assert_eq!((loud(0.8, false, true, true).1, loud(0.8, false, false, true).1), (0.0, UNDER_VOICES));
        let mut u = ShowUi::default();
        let mut last = 0.0;
        for i in 0..240 {
            // (At rest, then something goes on, then it's at rest again.)
            u.waiting = (80..160).contains(&i).then(Instant::now);
            let time = 7.0 + i as f64 / 119.0;
            let (now, beat) = (time, (time * 60.0).round() / 60.0);
            let t = u.time(now, beat);
            assert!(t >= last && (t - (time - 7.0)).abs() < 0.0085, "{i}: {last} to {t} at {time}");
            last = t;
        }
    }

    /// (0.18.1) However long Pyr's been open, a machine goes as evenly as on the first day: its own time is one that single precision has room for, a sixtieth of a second and much less.
    #[test]
    fn its_time_is_as_fine_after_a_month() {
        for open in [5.0, 3_600.0, 200_000.0, 2_600_000.0] {
            let mut u = ShowUi::default();
            let steps: Vec<f32> = (0..7_200).map(|i| open + i as f64 / 60.0).map(|t| u.time(t, (t * 60.0).round() / 60.0) as f32).collect();
            assert!(steps[0] < 1.0 && steps.windows(2).all(|w| (w[1] - w[0] - 1.0 / 60.0).abs() < 1e-3), "open for {open} s");
        }
        // (As it was: every step a whole picture or two, or none.)
        assert_eq!((2_600_000.0f64 + 1.0 / 60.0) as f32, 2_600_000.0);
    }

    /// (Dec 29) A machine that's played by other numbers there: its poster, and when it's back, all of it on the page and to be read.
    #[test]
    fn what_plays_elsewhere_is_said_on_its_page() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for m in &rules::MACHINES {
            for size in [vec2(1288.0, 813.0), vec2(640.0, 420.0), vec2(420.0, 900.0), vec2(2560.0, 1300.0), vec2(340.0, 360.0)] {
                for newer in [true, false] {
                    let mut out = None;
                    for _ in 0..2 {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), max_texture_side: Some(8192), ..Default::default() };
                        out = Some(ctx.run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| elsewhere(ui, ui.max_rect(), m, newer));
                        }));
                    }
                    let words: Vec<(String, Rect)> = out.unwrap().shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
                    let page = Rect::from_min_size(Pos2::ZERO, size);
                    assert!(words.len() >= 2 && words.iter().all(|w| page.contains_rect(w.1)), "{}, {size}: {words:?}", m.name);
                    assert!(words.iter().enumerate().all(|(i, a)| words[..i].iter().all(|b| !a.1.intersects(b.1))), "{}, {size}: {words:?}", m.name);
                    assert_eq!(words.iter().any(|w| w.0.contains("once Pyr's updated")), newer);
                }
            }
        }
    }

    /// (Dec 26) Every machine has a tile, a poster, its name in letters, and says how far it goes; and it's found again by its key.
    #[test]
    fn every_machine_is_in_the_lobby() {
        for (i, m) in rules::MACHINES.iter().enumerate() {
            let art = format!("tile-{}", m.id);
            let poster = super::super::floor::poster(&art);
            assert!(poster != art && super::super::pics::there(&art) && super::super::pics::there(poster), "{}", m.name);
            // (On one line it's written as it's called.)
            assert_eq!(super::super::floor::named(&art), m.name.to_uppercase());
            assert!(reach(m).starts_with(&chips_text(m.most)), "{}: {}", m.name, reach(m));
            assert!(casino::slot_rtp_bp(&casino::reels_key(rules::FIRST + i as u8)).is_some());
        }
    }

    /// (Dec 27) A server from before this Pyr has fewer machines, or none: no others are shown, nor offered to go on with. (One from after it has more: those it's got.)
    #[test]
    fn only_what_the_server_has() {
        let says = |f: &str| vec!["poker".to_string(), f.to_string()];
        let (all, third) = (rules::MACHINES.len(), casino::reels_key(rules::FIRST + 3));
        for (f, n) in [("casino_show:3", 3), ("casino_show:200", all), ("casino_show:0", 0), ("casino_show", 0), ("casino_show:x", 0), ("casino_store", 0)] {
            assert_eq!(how_many(&says(f)), n, "{f}");
            assert_eq!(has(&says(f), &third), n > 3, "{f}");
            assert!(has(&says(f), "keno") && has(&says(f), &casino::reels_key(3)), "{f}");
        }
    }

    /// (Dec 30) A slot closes with its host: it's not among those there are to play, nothing's told of it, and what was there before it was made anew stays put away. With them back it's all there again.
    #[test]
    fn a_slot_closes_with_its_host() {
        use pyr_poker::roster::{Cast, HOSTS, Roster};
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        s.features = vec![format!("{}{}", pyr_proto::control::SHOW_FEATURE, rules::MACHINES.len())];
        let keys: Vec<String> = known(&s).map(|(n, _)| casino::reels_key(n)).collect();
        assert!(here(&s).count() == rules::MACHINES.len() && !keys.iter().any(|k| closed(&s, k)));
        for (machine, who) in HOSTS {
            s.poker.cast = std::sync::Arc::new(Roster::of(&Cast::without([who])));
            assert!(here(&s).count() == rules::MACHINES.len() - 1 && !here(&s).any(|(_, m)| m.id == machine), "{who} is out, and {machine} is there to play");
            let of = rules::MACHINES.iter().position(|m| m.id == machine).unwrap();
            assert_eq!(keys.iter().enumerate().filter(|(_, k)| closed(&s, k)).map(|(i, _)| i).collect::<Vec<_>>(), [of], "{who}");
            // (And the older one it was made from is gone with it, by whichever key: what was won there, say, was won "on Pyr Sevens" too.)
            let old: Vec<&str> = ["slots".to_string(), "ember_dragon".into()].into_iter().chain((0..12).map(casino::reels_key)).filter(|k| closed(&s, k)).filter_map(|k| super::super::lobby::older(&k)).collect();
            assert_eq!(old, rules::MACHINES[of].was.into_iter().collect::<Vec<_>>(), "{who}");
            for m in &rules::MACHINES {
                assert!(m.was.is_none_or(|was| made_anew(&s, was)), "{who} is out, and the first {} is back", m.name);
            }
        }
        assert!(!closed(&s, "keno") && !closed(&s, &casino::reels_key(3)) && !closed(&s, "reels:x"));
    }

    /// (Dec 30) With a slot closed, nothing's told of it any more: what was earned on it, and who's just won there. And what only has its name in it, or that of whoever's out, is told as ever: a player's called what they
    /// like, blackjack has a "Double Trouble" too, and somebody of the casino's own may be called Al, which "All three of today's missions" begins with.
    #[test]
    fn only_whats_told_of_a_closed_slot_is_unsaid() {
        use super::super::cheer::WinBanner;
        use super::super::news::{News, of_gains, of_notice};
        use pyr_engine::poker::Notice;
        use pyr_poker::net::GainsView;
        use pyr_poker::roster::{Cast, HOSTS, Own, Roster};
        let earned = |id: &str| of_gains(&GainsView { achievements: vec![id.into()], ..Default::default() }, &[]).remove(0);
        // (Each slot's own is about it. Pyr Sevens has two more, which the first one gave too, and Ember Dragon the three that only the first one gave. The rest are about none.)
        let about: Vec<(&str, &str)> = pyr_poker::progress::ACHIEVEMENTS.iter().filter_map(|a| Some((a.id, earned(a.id).slot?))).collect();
        assert_eq!(about.len(), rules::MACHINES.len() + 5, "{about:?}");
        assert!([("free_spins", "bluff"), ("jackpot", "bluff"), ("elder", "ember"), ("full_board", "ember"), ("dragon_jackpot", "ember")].iter().all(|a| about.contains(a)), "{about:?}");
        assert!(rules::MACHINES.iter().enumerate().all(|(i, m)| about.contains(&(rules::feats::of(rules::FIRST + i as u8).unwrap(), m.id))) && earned("split_sweep").slot.is_none());
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        s.features = vec![format!("{}{}", pyr_proto::control::SHOW_FEATURE, rules::MACHINES.len())];
        for (machine, who) in HOSTS {
            let i = rules::MACHINES.iter().position(|m| m.id == machine).unwrap();
            let (key, on) = (casino::reels_key(rules::FIRST + i as u8), rules::MACHINES[i].name);
            let mut cast = Cast::without([who]);
            cast.adds(Own { key: "own0123abcd".into(), set: 3, name: "Al".into(), line: "Hm.".into(), story: "He came in.".into(), pic: "ab".into(), face: [0, 0, 1_000, 1_000], ..Default::default() }).unwrap();
            assert_eq!(cast.puts("own0123abcd", false), Ok(true));
            s.poker.cast = std::sync::Arc::new(Roster::of(&cast));
            let name = Roster::default().playable(who).unwrap().name;
            let gift = |from: &str| of_notice(&Notice::Gift { from: from.into(), what: "25,000 chips".into(), note: format!("for the last one on {on}") });
            let said = of_notice(&Notice::Said { from: name.into(), text: format!("Meet me at {on}, Al.") });
            let mut stays: Vec<News> = vec![gift(name), gift("Al"), gift(on), said, earned("split_sweep")];
            stays.extend(of_gains(&GainsView { missions: vec!["Win 3 pots".into()], all_missions: true, ..Default::default() }, &[]));
            let mut u = crate::poker::PokerUi::default();
            for n in stays.iter().cloned().chain([earned(rules::feats::of(rules::FIRST + i as u8).unwrap())]) {
                u.news.tell(n, Duration::ZERO);
            }
            u.unsays_whats_closed(&s);
            assert_eq!(u.news.told().collect::<Vec<_>>(), stays.iter().collect::<Vec<_>>(), "{who} is out");
            // The banner: gone if it was won there, or on the older one it was made from; and nobody else's.
            let mut up = |key: &str, text: String| {
                u.casino.win_banner = Some(WinBanner { since: Instant::now(), text, key: key.into(), cheer: 0 });
                u.unsays_whats_closed(&s);
                u.casino.win_banner.is_some()
            };
            assert!(!up(&key, format!("Theo just won 91,250 on {on}")), "{on} is closed");
            assert!(up("dice", format!("{name} just won 91,250 on Dice (49.5x)")) && up("dice", format!("{on} just won 91,250 on Dice (49.5x)")), "{who} is out, and so is whoever has the same name");
            for old in ["slots".to_string(), "ember_dragon".into()].into_iter().chain((0..12).map(casino::reels_key)) {
                assert_eq!(up(&old, format!("Theo just won 91,250 on {old}")), !closed(&s, &old), "{who}: {old}");
            }
        }
    }

    /// (Dec 26) At every size a page of it can be, all that's on the bar is on it, and nothing's over anything else.
    #[test]
    fn the_bar_holds_what_is_on_it() {
        for (w, h) in [(2_560.0, 108.0), (1_900.0, 108.0), (1_400.0, 100.0), (1_100.0, 92.0), (900.0, 88.0), (700.0, 80.0), (560.0, 64.0), (430.0, 52.0)] {
            let f = Fit::of(vec2(w, h), true, true);
            let left = 14.0 + 70.0 + f.bet + 12.0 + f.way + 12.0 + f.buy + 14.0;
            let right = 116.0 + 16.0 + 14.0 + 46.0;
            assert!((left + right) * f.k <= w + 1.0, "{w}: {f:?} takes {}", (left + right) * f.k);
            assert!(f.k > 0.5 && f.k <= 1.2, "{w}: {f:?}");
        }
        // (On his screen the names are there, with room for what's won.)
        assert!(!Fit::of(vec2(2_300.0, 108.0), true, true).badges && Fit::of(vec2(620.0, 80.0), true, true).badges);
    }

    /// (Dec 30) "make the stakes go higher in Pyr Casino slots all the way up to 10 million spins", and he reads by his own word: "make it easier to read, everything is so small". Whatever's bet is
    /// read in its box, at every size a page of it can be: in full, but where that'd be too small.
    #[test]
    fn every_bet_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let wide = |text: &str, size: f32| p.layout_no_wrap(text.to_string(), theme::bold_font(size), col::GOLD2).size().x;
            // (His whole screen; his window; two that aren't as big; the smallest there is.)
            for (w, h) in [(2_248.0, 1_368.0), (1_290.0, 976.0), (968.0, 664.0), (648.0, 576.0), (560.0, 520.0), (430.0, 480.0)] {
                let fit = Fit::of(vec2(w, high(vec2(w, h))), true, true);
                // (As `show_bet` has it: a button and the room round it at either side.)
                let (k, between) = (fit.k, (fit.bet - 96.0) * fit.k);
                for bet in rules::BETS {
                    let room = bet_room(&p, bet, between, k);
                    // (What everybody may bet has its air on every page that has the room for it.)
                    assert!(w < 1_200.0 || bet > rules::FOR_ALL || room < between - 1.9 * BESIDE * k, "{bet} on a page of {w} is close to its buttons");
                    let text = chips_in(&p, bet, 22.0 * k, room, 12.5);
                    let size = 22.0 * k * (room / wide(&text, 22.0 * k)).min(1.0);
                    assert!(size >= 12.0f32.min(22.0 * k * 0.9), "{bet} on a page of {w}: \"{text}\" at {size}");
                    assert!(w < 640.0 || bet > 1_000_000 || text == chips_text(bet), "{bet} on a page of {w}: \"{text}\"");
                    assert!(w < 1_200.0 || text == chips_text(bet) && size > 15.0, "{bet} on a page of {w}: \"{text}\" at {size}");
                }
            }
        });
    }

    /// (Dec 30, his "A") Ten million for everybody, and three bigger ones for whoever has the chips to go with them; nothing above 100,000 at a house from before.
    #[test]
    fn a_bigger_bet_is_there_with_the_chips_for_it() {
        const M: u64 = 1_000_000;
        let view = |chips: u64, held: u64, new: bool| {
            let mut s = ServerView::new("k".into(), "S".into(), String::new());
            s.features = [pyr_proto::control::SLOTS_100K_FEATURE, pyr_proto::control::BIG_SLOT_BETS_FEATURE, pyr_proto::control::SLOTS_10M_FEATURE].iter().take(if new { 3 } else { 2 }).map(|f| f.to_string()).collect();
            let mut me = pyr_poker::net::RecordView::default();
            (me.chips, me.top_bet) = (chips, held);
            s.poker.me = Some(me);
            super::super::show_bets(&s)
        };
        for (chips, held, top) in [(0, 0, 10 * M), (49 * M, 0, 10 * M), (199 * M, 0, 10 * M), (200 * M, 0, 20 * M), (150 * M, 20 * M, 20 * M), (2_140 * M, 0, 100 * M)] {
            assert_eq!(view(chips, held, true), (&rules::BETS[..], top), "{chips} chips");
            assert_eq!(view(chips, held, false), (&rules::BETS[..12], 100_000), "{chips} chips, at an older house");
        }
        assert_eq!(opens(20 * M), "20,000,000 a spin opens at 200,000,000 chips");
        let n = comes_down(Some(20 * M), 10 * M);
        assert_eq!((n.name.as_str(), n.about.as_str()), ("Back to 10,000,000 a spin", "20,000,000 a spin opens at 200,000,000 chips."));
        assert_eq!(comes_down(None, 100_000).name, "100,000 a spin is the most here");
    }

    /// (Dec 28) The button stands up into the page, and lay on Pyr Sevens' seventh name: a machine lays itself out beside it, so where the stage takes it to be is where it's drawn.
    #[test]
    fn the_stage_knows_where_the_button_is() {
        for (w, h) in [(2_560.0, 1_400.0), (1_900.0, 1_000.0), (1_288.0, 918.0), (1_100.0, 700.0), (866.0, 570.0), (640.0, 780.0), (500.0, 460.0), (430.0, 700.0)] {
            let area = Rect::from_min_size(pos2(292.0, 74.0), vec2(w, h));
            let (page, bar) = area.split_top_bottom_at_y(area.bottom() - high(area.size()));
            let (c, r) = button_at(bar, Fit::of(bar.size(), true, true).k);
            let (at, round) = pyr_stage::button(page);
            assert!((c - at).length() < 0.6 && (r - round).abs() < 0.3, "{w} by {h}: it's at {c:?} and {r}, and the stage has it at {at:?} and {round}");
        }
    }

    /// (Dec 28) To the Moon's flights have names of their own, and its badge took them for jackpots. A badge promises jackpots only where a round can win one.
    #[test]
    fn a_badge_promises_only_what_there_is() {
        for (i, m) in rules::MACHINES.iter().enumerate() {
            let o = rules::Outcome { bet: rules::Bet { machine: rules::FIRST + i as u8, bet: 100, play: 0, kept: 0 }, said: vec![0], paid: 1_000, keeps: 0, tale: 1, pot: 0, feat: false };
            assert_eq!(badge(m).contains("JACKPOT"), o.jackpot().is_some() || o.phoenix(), "{}", m.name);
        }
    }

    /// (Dec 27) What a machine has to say between spins is as big as it's meant to be, on two lines if one's not enough: it used to be made small enough for one, and nobody could read it.
    #[test]
    fn every_remark_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            // (The room there is on a page as wide as his window has it, with a second way to spin and one to buy.)
            let (size, room) = (17.0, 226.0);
            let mut no = Vec::new();
            for m in 0..rules::MACHINES.len() as u8 {
                let game = pyr_stage::open(rules::FIRST + m).expect(rules::MACHINES[m as usize].name);
                let mut all: Vec<&str> = (0..40).map(|i| game.quip(i as f64 * 9.0 + 1.0)).collect();
                all.sort();
                all.dedup();
                assert!(all.len() > 3, "{}", rules::MACHINES[m as usize].name);
                for text in all {
                    let lay = |size: f32, room: f32| {
                        let job = egui::text::LayoutJob::simple(text.to_string(), theme::bold_font(size), Color32::WHITE, room);
                        ctx.fonts_mut(|f| f.layout_job(job))
                    };
                    let g = in_two(lay, size, room);
                    let (lines, size) = (g.rows.len(), g.job.sections[0].format.font_id.size);
                    let wide = |i: usize| g.rows[i].rect().width();
                    if lines > 2 || size < 15.0 {
                        no.push(format!("{}: {text}: {lines} lines of {size}", rules::MACHINES[m as usize].name));
                    } else if lines == 2 && wide(1) <= wide(0) * 0.35 {
                        no.push(format!("{}: {text}: a word by itself", rules::MACHINES[m as usize].name));
                    }
                }
            }
            assert!(no.is_empty(), "{no:#?}");
        });
    }

    /// (Dec 29, a reader) With two games beside each other what's bought was told on its cards in letters 7 points high, and three cards went past the edges of the smallest
    /// page. On a page as narrow as that they go in rows; all of it's on the page, nothing's over anything else, and it can be read. On a wide page it's all where it was.
    #[test]
    fn what_can_be_bought_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            for size in [vec2(1288.0, 940.0), vec2(1288.0, 980.0), vec2(2328.0, 1400.0), vec2(1860.0, 1300.0), vec2(960.0, 1000.0), vec2(800.0, 1000.0), vec2(640.0, 980.0), vec2(640.0, 870.0), vec2(640.0, 480.0), vec2(520.0, 470.0), vec2(430.0, 700.0)] {
                let page = Rect::from_min_size(pos2(300.0, 90.0), size);
                for n in 1..=3 {
                    let lies = wares(page, n);
                    let case = format!("{n} on {size:?}, at {:.3}", lies.k);
                    let one = (size.x / 1500.0).min(size.y / 820.0).max(0.42);
                    if size.x >= 1200.0 {
                        assert!(lies.k == one && lies.cards.iter().all(|r| r.top() == lies.cards[0].top()), "{case}");
                    }
                    assert!(lies.k >= one * 0.999 || size.x < 500.0, "smaller than it was: {case}");
                    assert_eq!(lies.cards.len(), n, "{case}");
                    let title = Rect::from_center_size(lies.title, vec2(330.0, 62.0) * lies.k);
                    let line = Rect::from_center_size(lies.line, vec2(size.x * 0.9, (20.0 * lies.k).max(12.5) * 1.25));
                    // (Each with the flag that's half over its upper edge.)
                    let cards: Vec<Rect> = lies.cards.iter().map(|r| Rect::from_min_max(r.min - vec2(0.0, 22.0 * lies.k), r.max)).collect();
                    let whole: Vec<Rect> = [title, line].into_iter().chain(cards).collect();
                    for (i, a) in whole.iter().enumerate() {
                        assert!(page.contains_rect(*a), "{i} is past the edge: {case}");
                        for b in &whole[i + 1..] {
                            assert!(!a.intersects(*b), "{a:?} and {b:?}: {case}");
                        }
                    }
                    // (What's on each side is as much as on the other.)
                    let all = lies.cards.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
                    assert!((all.center().x - page.center().x).abs() < 0.6, "{case}");
                }
                for m in &rules::MACHINES {
                    let all: Vec<_> = m.plays.iter().filter(|w| !w.spins).collect();
                    let k = wares(page, all.len()).k;
                    for play in all {
                        let g = tells(ctx, play.says, k);
                        let (high, letters) = (g.size().y, g.job.sections[0].format.font_id.size);
                        let case = format!("{}: {}: {} at {letters:.1}, on {size:?} ({k:.3})", m.name, play.name, play.says);
                        assert!(high <= (CARD.y * (1.0 - 0.655) - 78.0) * k + 0.5, "over its button: {case}");
                        assert!(g.size().x <= CARD.x * k, "past its card: {case}");
                        if size.x >= 600.0 {
                            assert!(letters >= 11.0, "nobody can read it: {case}");
                        }
                        // (Its name's whole on one line, and big enough.)
                        let wide = ctx.fonts_mut(|f| f.layout_no_wrap(play.name.to_string(), theme::bold_font(27.0 * k), Color32::WHITE)).size().x;
                        let name = 27.0 * k * ((CARD.x - 28.0) * k / wide).min(1.0);
                        assert!(name >= if size.x >= 600.0 { 12.0 } else { 9.5 }, "its name's {name:.1} high: {case}");
                    }
                }
            }
        });
    }

    /// (Dec 27) The astronaut's line on her page was "…lifts off with as much again. Land it": where there's no room for all of a line it's cut at its last
    /// comma or dot, so what comes after any comma of a machine's has to be something that can be left out.
    #[test]
    fn a_machines_line_can_end_at_any_of_its_commas() {
        for m in &rules::MACHINES {
            for way in super::super::lobby::clauses(m.pitch) {
                assert!(way.ends_with('.'), "{}: \"{way}\"", m.name);
                let rest = &m.pitch[way.trim_end_matches('.').len()..];
                assert!(!rest.starts_with(',') || rest.starts_with(", and ") || rest.starts_with(", even "), "{}: \"{way}\"", m.name);
            }
        }
    }

    /// (Dec 28) Asgard's jackpots, on the way to one: what there was as I set out stays on the machine, whoever plays meanwhile; if somebody takes one before me, that's seen; and once I've
    /// said my last word it's what I'm paid, whatever's there for the next one by then.
    #[test]
    fn what_i_set_out_for_is_shown_till_its_seen() {
        let mut u = ShowUi::default();
        assert_eq!(u.jackpots([5, 6, 7]), [5, 6, 7], "nobody's on their way: what there is");
        (u.since, u.mine) = (Some([500, 900, 2_000]), [500, 900, 2_000]);
        assert_eq!(u.jackpots([510, 910, 2_010]), [500, 900, 2_000]);
        assert_eq!(u.jackpots([3, 913, 2_013]), [3, 900, 2_000], "somebody's taken the Mini");
        u.waiting = Some(Instant::now());
        assert_eq!(u.jackpots([0, 0, 2_014]), [3, 900, 2_000], "that's mine: I've taken it");
        (u.waiting, u.ends) = (None, true);
        assert_eq!(u.jackpots([1, 1, 2_015]), [3, 900, 2_000]);
        // (What it came to can always be shown to the chip.)
        for &bet in rules::BETS.iter() {
            for (j, chips) in (0..3).flat_map(|j| (0..900u64).map(move |n| (j, n))) {
                // (Nothing but what so many hundredths of the bet come to is ever paid; and the Mini grows by two of them.)
                let chips = rules::chips(bet, chips * if j == 0 { 2 } else { 1 });
                assert_eq!(rules::chips(bet, rules::asgard::grown(rules::asgard::since_for(bet, j, chips))[j]), chips, "{bet} {j}");
            }
        }
    }

    /// Whoever's to fight in Asgard is called on the machine itself, and costs nothing: there's nothing to choose for it in the bar. Every other machine's second way to spin is there.
    #[test]
    fn the_bar_has_the_ways_that_cost_more() {
        for m in &rules::MACHINES {
            let there: Vec<&str> = dearer(m).map(|(_, w)| w.name).collect();
            assert_eq!(there.is_empty(), m.id == "asgard", "{}: {there:?}", m.name);
            assert!(m.plays[0].spins && there.len() <= 1, "{}: {there:?}", m.name);
        }
    }

    fn bet() -> rules::Bet {
        rules::Bet { machine: rules::FIRST, bet: 100, play: 0, kept: 0 }
    }

    /// A round as the house sends it once it's over: what the stage is told is all of what happened, once, whether it had been told a part of it or not.
    #[test]
    fn a_round_is_told_once() {
        use pyr_poker::fair::seed_from;
        let (mut asked, mut plain) = (0, 0);
        for n in 0..900u64 {
            let (house, mine) = (seed_from(n), seed_from(n + 5_000));
            let all = casino::round_seed(&house, &mine, casino::Game::Reels, n);
            let mut said = vec![];
            let o = loop {
                match rules::Outcome::of(&bet(), &all, &said).unwrap() {
                    Ok(o) => break o,
                    Err(_) => said.push((n % 3) as u8),
                }
            };
            let r = RoundView { nonce: n, commit: casino::commit(&house), server_seed: house, client_seed: mine, chips: 10_000, outcome: Outcome::Show(o.clone()), ..some_round() };
            let open = whole(&r, &o);
            let (parts, stand) = open.told().expect("it's told");
            assert_eq!((parts.len(), rules::chips(100, stand.paid)), (o.said.len() + 1, o.paid), "{n}");
            if said.is_empty() {
                plain += 1;
                continue;
            }
            asked += 1;
            let mut u = ShowUi::default();
            u.sets_up(rules::FIRST);
            u.waiting = Some(Instant::now());
            let first = Open { seeds: open.seeds[..1].to_vec(), said: vec![], ..open.clone() };
            assert!(u.hears_of(r.commit, Some(1)) && u.tells(&first, false));
            let told = |parts, all| Some(Told { round: r.commit, parts, all });
            assert_eq!((u.told, u.waiting.is_none(), u.is(), u.at), (told(1, false), true, Is::Going, 100));
            // (No more than once; and another one isn't put on top of it, whether that waits or it's over.)
            assert!(!u.hears_of(r.commit, Some(1)) && u.hears_of(r.commit, Some(2)) && u.hears_of(r.commit, None));
            assert!(!u.hears_of([9; 32], Some(1)) && !u.hears_of([9; 32], None));
            u.bet = 5_000;
            assert!(u.tells(&open, true));
            assert_eq!((u.told, u.at), (told(2, true), 100), "it's still what it was played for");
            assert!(!u.hears_of(r.commit, None) && !u.hears_of(r.commit, Some(2)));
            assert!(!u.hears_of([9; 32], Some(1)), "this one's to be seen first");
            // The next one that's asked for is; and one that waited is taken up where nothing's going on, for what it's played for.
            (u.told, u.waiting) = (None, Some(Instant::now()));
            assert!(u.hears_of([9; 32], Some(1)) && u.hears_of([9; 32], None));
            let mut u = ShowUi::default();
            u.sets_up(rules::FIRST);
            u.bet = 5_000;
            assert!(u.hears_of(r.commit, Some(1)) && u.tells(&first, false));
            assert_eq!((u.bet, u.at), (100, 100));
        }
        assert!(asked >= 2 && plain > 800, "{asked} {plain}");
    }

    /// (Dec 29) With several games open a spin's word may be another page's by the time its round is there: the page that asked for it knows it by that, and shows it once. It was paid, and seen nowhere.
    #[test]
    fn a_round_is_shown_where_it_was_asked_for() {
        let round = |word: u8, bet: rules::Bet| {
            // (What's come of it is nothing to which page it's for.)
            let outcome = Outcome::Show(rules::Outcome { bet, said: vec![], paid: 300, keeps: 0, tale: 0, pot: 0, feat: false });
            RoundView { commit: [word; 32], outcome, ..some_round() }
        };
        let (mine, more) = (bet(), rules::Bet { bet: 200, ..bet() });
        let other = rules::Bet { machine: rules::FIRST + 1, ..bet() };
        let mut u = ShowUi::default();
        u.sets_up(rules::FIRST);
        // Others have come on that word and before it: another machine's, another bet's, and mine of a while ago.
        let mut rounds = vec![round(6, mine), round(7, other), round(7, more)];
        assert!(u.mine_among(rounds.iter()).is_none(), "nothing's been asked for");
        (u.waiting, u.asked) = (Some(Instant::now()), Some(([7; 32], 100, 0)));
        assert!(u.mine_among(rounds.iter()).is_none());
        rounds.push(round(7, mine));
        rounds.push(round(8, other));
        assert!(matches!(u.mine_among(rounds.iter()), Some(r) if r.commit == [7; 32] && matches!(&r.outcome, Outcome::Show(o) if o.bet == mine)));
        // The page had taken it for refused by then: it's shown for all that.
        u.waiting = None;
        assert!(u.mine_among(rounds.iter()).is_some());
        // Told of it, it isn't again: not in the middle of it, not once it's over, and not after another one.
        let all = Open { bet: mine, nonce: 0, commit: [7; 32], client_seed: [0; 32], seeds: vec![rules::to_hex(&rules::part_seed(&[3; 32], 0))], said: Vec::new(), since: None };
        assert!(u.tells(&all, true) && u.mine_among(rounds.iter()).is_none());
        u.told = Some(Told { round: [9; 32], parts: 1, all: true });
        assert!(u.mine_among(rounds.iter()).is_none());
    }

    fn some_round() -> RoundView {
        serde_json::from_value(serde_json::json!({
            "nonce": 0, "commit": "00".repeat(32), "server_seed": "00".repeat(32), "client_seed": "00".repeat(32), "chips": 0, "jackpot": 0,
            "outcome": Outcome::Show(rules::Outcome { bet: bet(), said: vec![], paid: 0, keeps: 0, tale: 0, pot: 0, feat: false }), "next_commit": "00".repeat(32), "next_nonce": 1
        }))
        .expect("a round")
    }
}
