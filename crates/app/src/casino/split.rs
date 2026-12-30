//! Several of the casino's games at once (0.16.31). Blue, Dec 24, 2026, of four I'd set beside each other to compare them: "I like this, will I be
//! able to open 4 games at once?"
//!
//! The Split button makes two of the casino's page, or four, side by side: each has all a page has, its own lobby, game or table, its windows, its lists
//! and its size ([`size::page_at`]: a pass of egui's for each). One of them's the one I'm at, with gold round it: the one the pointer's on. The
//! keyboard's for that one, and it's the one that's heard; what's come for me (a level, an achievement, a gift) is told there, once.
//!
//! What a page keeps is a [`PokerUi`]. The one I'm at has Pyr's own (`PyrApp::poker`), so the rest of Pyr needn't know of any other; the others' are put
//! in its place for as long as they're drawn ([`PyrApp::lend`]).

use std::time::{Duration, Instant};

use eframe::egui::util::IdTypeMap;
use eframe::egui::{self, Align2, Color32, CornerRadius, Order, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::{AppState, ServerView};
use pyr_poker::casino::Game;
use pyr_poker::casino::blackjack::Phase;
use pyr_poker::casino::feature::Feature;
use pyr_poker::net::{BjStage, ToServer, TourneyId};

use super::{col, look, size};
use crate::app::{Act, PyrApp};
use crate::poker::{PokerUi, Tab};
use crate::theme;

/// How many pages there are to choose from.
pub const WAYS: [usize; 3] = [1, 2, 4];
/// The most there are.
pub const MOST: usize = eframe::inner::MOST;
/// The least room a page is any use in beside others: with less, what's on it is too small to read.
pub(super) const LEAST: Vec2 = vec2(600.0, 420.0);
/// The dark between them.
const GAP: f32 = 6.0;
/// How long an answer to a round that's been asked for is waited for, by whoever's next.
const WAITS: Duration = Duration::from_secs(3);
/// How high a game's controls are at its foot, with the air round them.
const CONTROLS: f32 = 84.0;
/// How high the strip is that says which there are, where there isn't room for all of them.
const STRIP: f32 = 36.0;

#[derive(Default)]
pub struct Split {
    /// How many there are: 2 or 4; or none beside the one there always is.
    n: usize,
    /// Which of them I'm at.
    on: usize,
    /// What the others keep, each in its place.
    kept: [Option<Box<PokerUi>>; MOST],
    /// What egui keeps for each of them: how far its lists are scrolled, what's open on it.
    memory: [IdTypeMap; MOST],
    /// One I'm not at is being drawn: nothing's told on it that's told once, and it isn't heard. And which.
    pub aside: bool,
    drawn: usize,
    /// The house's word the last round was asked for on (whoever's next waits for another), how many rounds had been answered then, and when that was.
    asked: Option<([u8; 32], u64, Instant)>,
    /// All there is for them, the last time they were drawn.
    area: Option<Rect>,
    /// My chips as they were then: what's bet on one page comes off on all of them.
    chips: Option<u64>,
    /// Those there's no room for that have rung for me, till it's not my turn there any more.
    rung: [bool; MOST],
    /// Which of them could be seen, the last time.
    seen: [bool; MOST],
}

/// A round that's to be asked for as soon as there's a word for it: a page beside this one had just asked for its own. (It's a moment; and a button that
/// does nothing once in a while is a button that doesn't work.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Soon {
    Slots(Feature),
    Dragon(Feature),
    Row(Feature),
    Show(u8),
    Reels(bool),
    Dice,
    Keno,
    Plinko,
}

impl Soon {
    /// The game it's a round of.
    fn game(self) -> Game {
        match self {
            Soon::Slots(_) => Game::Slots,
            Soon::Dragon(_) => Game::Dragon,
            Soon::Row(_) | Soon::Show(_) | Soon::Reels(_) => Game::Reels,
            Soon::Dice => Game::Dice,
            Soon::Keno => Game::Keno,
            Soon::Plinko => Game::Plinko,
        }
    }

    /// Whether that game's playing by itself on this page.
    pub(super) fn by_itself(self, c: &super::CasinoUi) -> bool {
        match self {
            Soon::Slots(_) => c.slots.auto.on(),
            Soon::Dragon(_) => c.dragon.auto.on(),
            Soon::Row(_) => c.row.auto.on(),
            Soon::Show(_) => c.show.auto.on(),
            Soon::Reels(_) => c.reels.auto.on(),
            Soon::Dice => c.dice.auto.on(),
            Soon::Keno => c.keno.auto.on(),
            Soon::Plinko => c.plinko.auto.on(),
        }
    }
}

/// One that waits: what it is, since when, and whether it's one of auto play's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waiting {
    what: Soon,
    since: Instant,
    auto: bool,
}

impl Waiting {
    /// What becomes of it, on a page at `game` with auto play `on` or not, `word` or no word for a round: played now, waited for still, or let go of. (Nobody wants
    /// one of a game that's been left, or of auto play that's been stopped. Auto play waits for as long as it's on: it said STOP, and nothing went round. A press
    /// is for a moment.)
    fn now(self, game: Game, on: bool, word: bool, waited: Duration) -> Option<bool> {
        let wanted = self.what.game() == game && if self.auto { on } else { waited < WAITS };
        wanted.then_some(word)
    }
}

impl Split {
    /// Whether there's more than one page.
    pub fn is_on(&self) -> bool {
        self.n > 1
    }

    /// The graphics card was opened again with nothing on it: what the pages keep of its pictures goes, to be made again as they're shown.
    pub fn forget_pictures(&mut self) {
        for memory in &mut self.memory {
            memory.remove_by_type::<egui::TextureHandle>();
        }
        for page in self.others_mut() {
            page.cloth = None;
            page.casino.show.forget_pictures();
        }
    }

    pub(super) fn others_mut(&mut self) -> impl Iterator<Item = &mut PokerUi> {
        self.kept.iter_mut().flatten().map(|b| &mut **b)
    }

    /// What the pages that aren't being drawn, or that I'm not at, keep.
    fn others(&self) -> impl Iterator<Item = &PokerUi> {
        self.kept.iter().flatten().map(|b| &**b)
    }
}

/// Whether two pages go one over the other on `area`: where a game's a good deal bigger that way, or there's no room for them beside each other.
fn over(area: Rect) -> bool {
    // (How big a game is on a page so big: what it needs, for all of it to be there.)
    let big = |w: f32, h: f32| (w / 860.0).min(h / 640.0);
    let (beside, over) = (vec2((area.width() - GAP) / 2.0, area.height()), vec2(area.width(), (area.height() - GAP) / 2.0));
    let room = |s: Vec2| s.x >= LEAST.x && s.y >= LEAST.y;
    room(over) && (!room(beside) || big(over.x, over.y) > 1.15 * big(beside.x, beside.y))
}

/// Where `n` pages go on `area`: beside each other, or one over the other ([`over`]); four in two rows.
fn places(area: Rect, n: usize) -> Vec<Rect> {
    let (across, down) = match n {
        0 | 1 => (1, 1),
        2 if over(area) => (1, 2),
        2 => (2, 1),
        _ => (2, 2),
    };
    let each = vec2((area.width() - GAP * (across - 1) as f32) / across as f32, (area.height() - GAP * (down - 1) as f32) / down as f32);
    let at = |i: usize| Rect::from_min_size(area.min + vec2((i % across) as f32 * (each.x + GAP), (i / across) as f32 * (each.y + GAP)), each);
    (0..across * down).map(at).collect()
}

/// Whether so many can be seen on it at once.
fn fits(area: Rect, n: usize) -> bool {
    n <= 1 || places(area, n).iter().all(|r| r.width() >= LEAST.x && r.height() >= LEAST.y)
}

/// Which of `n` are seen on `area` and where, the one I'm at (`on`) among them; and the strip that says which there are, where that isn't all of them.
fn laid_out(area: Rect, n: usize, on: usize) -> (Vec<(usize, Rect)>, Option<Rect>) {
    if fits(area, n) {
        return (places(area, n).into_iter().enumerate().collect(), None);
    }
    let strip = Rect::from_min_size(area.min, vec2(area.width(), STRIP));
    let rest = Rect::from_min_max(pos2(area.left(), strip.bottom()), area.max);
    if n == 4 && fits(rest, 2) {
        let first = on / 2 * 2;
        return (places(rest, 2).into_iter().enumerate().map(|(i, r)| (first + i, r)).collect(), Some(strip));
    }
    (vec![(on, rest)], Some(strip))
}

/// The order pages are drawn in: first the one whose round's the last that was asked for (`word`; it puts what it's won aside till that's been seen, and drawn
/// before it, another's bar had the win on it already), then those at a table others are at too, whose results come by themselves, then the rest.
fn first(page: Option<&PokerUi>, word: Option<[u8; 32]>) -> u8 {
    match page {
        Some(p) if word.is_some() && p.casino.asked == word => 0,
        Some(p) if p.table.is_none() && p.casino.game.is_some_and(one_table) => 1,
        _ => 2,
    }
}

/// What I had before a win that's being shown still (`held`), once something's been bet on another page: my chips were `was` and are `now`, or, where that
/// page has just had a round of its own back, they were `bet_left` before its win.
fn less_the_bet(held: u64, was: u64, now: u64, bet_left: Option<u64>) -> u64 {
    held.saturating_sub(was.saturating_sub(bet_left.unwrap_or(now)))
}

/// What's one for the whole casino, however many pages it has, from the page I'm at to one that's about to be drawn: the server it's on, how I like my
/// cards and its sounds, and when the house was last asked what everybody asks it.
fn share(from: &PokerUi, to: &mut PokerUi) {
    to.open.clone_from(&from.open);
    to.whose.clone_from(&from.whose);
    (to.four_color, to.faces, to.bots_quiet, to.hide_odds) = (from.four_color, from.faces, from.bots_quiet, from.hide_odds);
    (to.lobby_asked, to.tourneys_asked) = (from.lobby_asked, from.tourneys_asked);
    let (a, b) = (&from.casino, &mut to.casino);
    b.opened.clone_from(&a.opened);
    (b.mute, b.games_volume, b.session_start) = (a.mute, a.games_volume, a.session_start);
    (b.fullscreen, b.fullscreen_on, b.stage_off) = (a.fullscreen, a.fullscreen_on, a.stage_off);
    (b.seen_big_win, b.seen_cheered, b.demo_cheer_shown) = (a.seen_big_win, a.seen_cheered, true);
    b.bonfire.shown_as(&a.bonfire);
}

/// And what's told once, or goes with me to the page I'm going to.
fn carry(from: &mut PokerUi, to: &mut PokerUi) {
    share(from, to);
    std::mem::swap(&mut from.told, &mut to.told);
    from.been_goes_to(to);
    std::mem::swap(&mut from.flushes, &mut to.flushes);
    std::mem::swap(&mut from.news, &mut to.news);
    std::mem::swap(&mut from.burst, &mut to.burst);
    std::mem::swap(&mut from.staff_asked, &mut to.staff_asked);
    std::mem::swap(&mut from.gift_box, &mut to.gift_box);
    std::mem::swap(&mut from.gift_sent, &mut to.gift_sent);
    std::mem::swap(&mut from.log_download, &mut to.log_download);
    std::mem::swap(&mut from.casino.win_banner, &mut to.casino.win_banner);
    std::mem::swap(&mut from.casino.owed, &mut to.casino.owed);
    to.error_shown = from.error_shown;
}

/// The games there's one table of at a time to be at: the house has me at one, whatever page I'm on.
pub(super) fn one_table(game: Game) -> bool {
    matches!(game, Game::Blackjack | Game::Roulette | Game::Baccarat | Game::Craps | Game::Domino)
}

/// Whether two pages are at the same place, where there's only the one of it for me.
fn same_place(a: &PokerUi, b: &PokerUi) -> bool {
    match (a.table, b.table) {
        (Some(x), Some(y)) => x == y,
        (None, None) => a.casino.game.is_some_and(one_table) && a.casino.game == b.casino.game && a.tourney.is_none() && b.tourney.is_none(),
        _ => false,
    }
}

impl PyrApp {
    /// How many pages the casino has.
    pub(crate) fn split_now(&self) -> usize {
        self.split.n.max(1)
    }

    /// Goes to another of them: what it keeps is Pyr's own from here on.
    fn go_to_page(&mut self, i: usize) {
        if !self.split.is_on() || i == self.split.on || i >= self.split.n || self.split.aside {
            return;
        }
        let mut to = self.split.kept[i].take().unwrap_or_default();
        carry(&mut self.poker, &mut to);
        std::mem::swap(&mut self.poker, &mut *to);
        self.split.kept[self.split.on] = Some(to);
        self.split.on = i;
    }

    /// One of the others in the place of the one I'm at, to be drawn; and back.
    fn lend(&mut self, i: usize) {
        let mut page = self.split.kept[i].take().unwrap_or_default();
        share(&self.poker, &mut page);
        std::mem::swap(&mut self.poker, &mut *page);
        self.split.kept[i] = Some(page);
        (self.split.aside, self.split.drawn) = (true, i);
    }

    fn give_back(&mut self, i: usize) {
        let Some(mut mine) = self.split.kept[i].take() else { return };
        // (Asked for by one of them, it's been asked for; and what I was last at is kept, whichever page it was on.)
        (mine.lobby_asked, mine.tourneys_asked) = (self.poker.lobby_asked, self.poker.tourneys_asked);
        mine.casino.opened.clone_from(&self.poker.casino.opened);
        // (As is what's been set on one of them, for all of them: a slider that's pulled past its page's edge is let go of on another.)
        let (from, to) = (&mut self.poker.casino, &mut mine.casino);
        to.recent_set = from.recent_set.take().or(to.recent_set.take());
        to.games_volume_set = from.games_volume_set.take().or(to.games_volume_set.take());
        to.size_set = from.size_set.take().or(to.size_set.take());
        to.deck_set = from.deck_set.take().or(to.deck_set.take());
        std::mem::swap(&mut self.poker, &mut *mine);
        self.split.kept[i] = Some(mine);
        self.split.aside = false;
    }

    /// Has the casino in so many pages. More: the new ones begin with the games to pick from. Fewer: the one I'm at stays, and those next to it.
    pub(crate) fn split_to(&mut self, n: usize) {
        let (now, n) = (self.split_now(), n.clamp(1, MOST));
        if n == now || self.split.aside {
            return;
        }
        self.split.chips = None;
        if n < now {
            // (The row I'm in, of two; the place I'm at, of one.)
            let first = if n == 1 { self.split.on } else { self.split.on / n * n };
            for i in (0..now).filter(|i| !(first..first + n).contains(i)) {
                self.shut_page(i);
            }
            for i in 0..n {
                if first > 0 {
                    self.split.kept[i] = self.split.kept[first + i].take();
                    self.split.memory[i] = std::mem::take(&mut self.split.memory[first + i]);
                }
            }
            self.split.on -= first;
        }
        for i in n.min(now)..MOST {
            if i != self.split.on || n == 1 {
                self.split.kept[i] = None;
            }
            self.split.memory[i] = IdTypeMap::default();
        }
        for i in (now..n).filter(|i| *i != self.split.on) {
            self.split.kept[i] = Some(Box::new(PokerUi { tab: Tab::Games, ..Default::default() }));
        }
        self.split.n = if n == 1 { 0 } else { n };
        if n == 1 {
            self.split.on = 0;
            self.split.kept = Default::default();
            self.split.memory = Default::default();
        }
    }

    /// Leaves what's on one of the others, as its way back does.
    fn shut_page(&mut self, i: usize) {
        if i == self.split.on || self.split.kept[i].is_none() {
            return;
        }
        self.lend(i);
        if let (Some(key), Some(table)) = (self.poker.open.clone(), self.poker.table.take()) {
            self.engine.poker(&key, ToServer::Unwatch { table });
        }
        self.bj_table_leave();
        self.craps_table_leave();
        self.bac_table_leave();
        self.rl_table_leave();
        self.dom_table_leave();
        self.give_back(i);
        self.split.kept[i] = None;
    }

    /// Whether what happens in a tournament is told on the page that's being drawn: where its table is, or its lobby; or, if it's on none, where I am.
    pub(crate) fn told_here(&self, tid: TourneyId) -> bool {
        !self.split.is_on() || at_tourney(&self.poker, tid) || !self.split.aside && !self.others_seen().any(|p| at_tourney(p, tid))
    }

    /// What the pages that can be seen keep, but the one that's being drawn. (Four picked in fullscreen and there may be room for one after: what happens on the
    /// others isn't left to them.)
    fn others_seen(&self) -> impl Iterator<Item = &PokerUi> {
        let drawn = if self.split.aside { self.split.drawn } else { self.split.on };
        (0..self.split.n).filter(move |i| *i != drawn && self.split.seen[*i]).filter_map(|i| self.page(i))
    }

    /// What the `i`th page keeps, whichever's being drawn (none: it's not been, and is as they begin).
    fn page(&self, i: usize) -> Option<&PokerUi> {
        let drawn = if self.split.aside { self.split.drawn } else { self.split.on };
        match i {
            _ if i == drawn => Some(&self.poker),
            _ if i == self.split.on => self.split.kept[drawn].as_deref(),
            _ => self.split.kept[i].as_deref(),
        }
    }

    /// A page that's only at the lobby: the one I'm at, or the first there is to be seen.
    fn free_page(&self) -> Option<usize> {
        let free = |i: &usize| self.page(*i).is_none_or(at_the_lobby);
        Some(self.split.on).filter(free).or_else(|| (0..self.split_now()).filter(|i| self.split.seen[*i]).find(free))
    }

    /// Whether a tournament's table opens on the page that's being drawn, as I'm sat at it: where that tournament is already, or on one that's only at the
    /// lobby, or, with a game on every one of them, where I am.
    pub(crate) fn opens_here(&self, tid: TourneyId) -> bool {
        if !self.split.is_on() || at_tourney(&self.poker, tid) {
            return true;
        }
        let drawn = if self.split.aside { self.split.drawn } else { self.split.on };
        !self.others_seen().any(|p| at_tourney(p, tid)) && self.free_page().unwrap_or(self.split.on) == drawn
    }

    /// Goes to a page there's nothing on but the lobby, if the one I'm at has something on it and there is one.
    pub(crate) fn go_where_its_free(&mut self) {
        if !at_the_lobby(&self.poker)
            && let Some(i) = self.free_page()
        {
            self.go_to_page(i);
        }
    }

    /// The house said no: a table that was asked for on any of the others isn't coming.
    pub(crate) fn nothing_new_is_coming(&mut self) {
        for page in self.split.kept.iter_mut().flatten() {
            (page.awaiting_new, page.sit_soon) = (None, false);
            page.casino.no_new_table();
        }
    }

    /// Whether one of the pages that aren't being drawn is `at` something.
    pub(crate) fn elsewhere(&self, at: impl Fn(&PokerUi) -> bool) -> bool {
        self.split.is_on() && self.split.others().any(at)
    }

    /// The page there's something on already, gone to; whether there's one.
    pub(crate) fn go_where(&mut self, at: impl Fn(&PokerUi) -> bool) -> bool {
        match (0..self.split.n).find(|i| self.split.kept[*i].as_ref().is_some_and(|p| at(p))) {
            Some(i) => {
                self.go_to_page(i);
                true
            }
            None => false,
        }
    }

    /// The house's word for my next round, if it's anybody's: a page beside this one may have just played on it.
    pub(crate) fn next_round(&self, s: &ServerView) -> Option<[u8; 32]> {
        let c = &s.poker.casino;
        c.commit.filter(|x| !self.split.is_on() || !gone(self.split.asked, x, c.turns))
    }

    /// It's been played on.
    pub(crate) fn played_on(&mut self, s: &ServerView, commit: [u8; 32]) {
        // (Asked on again by another page, after a while with no answer: whoever's it is now, it's one page's.)
        for page in self.split.kept.iter_mut().flatten().filter(|p| p.casino.asked == Some(commit)) {
            page.casino.asked = None;
        }
        self.poker.casino.asked = Some(commit);
        self.split.asked = Some((commit, s.poker.casino.turns, Instant::now()));
    }

    /// Whether the round the page that's being drawn asked for is still on its way. (An answer to something another page asked isn't its.)
    pub(super) fn on_its_way(&self, s: &ServerView) -> bool {
        self.split.is_on() && self.split.asked.is_some_and(|(word, turns, since)| self.poker.casino.asked == Some(word) && turns == s.poker.casino.turns && since.elapsed() < WAITS)
    }

    /// There's none yet: it's played as soon as there is.
    pub(super) fn play_soon(&mut self, what: Soon) {
        if self.split.is_on() {
            self.poker.casino.soon = Some(Waiting { what, since: Instant::now(), auto: what.by_itself(&self.poker.casino) });
        }
    }

    /// And that's now, if there's one.
    pub(super) fn play_what_waits(&mut self, s: &ServerView, game: Game) {
        let Some(w) = self.poker.casino.soon else { return };
        let go = w.now(game, w.what.by_itself(&self.poker.casino), self.next_round(s).is_some(), w.since.elapsed());
        if go == Some(false) {
            return;
        }
        self.poker.casino.soon = None;
        if go.is_none() {
            return;
        }
        match w.what {
            Soon::Slots(f) => self.slots_spin_with(s, f),
            Soon::Dragon(f) => self.dragon_spin_with(s, f),
            Soon::Row(f) => self.row_play(s, f),
            Soon::Show(way) => self.show_play(s, way),
            Soon::Reels(buy) => self.reels_spin(s, buy),
            Soon::Dice => self.dice_roll(s),
            Soon::Keno => self.keno_play(s),
            Soon::Plinko => self.plinko_drop(s),
        }
    }

    /// The least of my chips that any other page is showing while its round's still going: the win isn't given away on the page beside it. (`untold`: see
    /// [`PyrApp::not_told`].)
    pub(crate) fn held_elsewhere(&self, untold: u64) -> Option<u64> {
        let now = Instant::now();
        if !self.split.is_on() {
            return None;
        }
        let held = |p: &PokerUi| p.casino.hold.filter(|h| now < h.1).map(|h| super::without_its_win(h.0, p.casino.game.is_some_and(super::played_alone), untold));
        self.split.others().filter_map(held).min()
    }

    /// What's in my chips already that I've not been told of (a level's, a mission's), and what I'm just being told of, that goes on them when its moment's
    /// over: by the page I'm at, where that's told, whichever's being drawn.
    pub(super) fn not_told(&self, s: &ServerView) -> (u64, u64) {
        let here = self.page(self.split.on).unwrap_or(&self.poker);
        let mut told = here.told.get(&s.key).map_or(0, |t| t.0);
        let untold = s.poker.gains.new_since(&mut told).iter().map(|g| g.chips).sum();
        let later = here.burst.as_ref().map_or(0, |b| b.chips) + here.casino.owed.filter(|o| Instant::now() < o.1).map_or(0, |o| o.0);
        (untold, later)
    }

    /// My chips as the lobby has them: all of them, but what's still being won on a page beside it.
    pub(super) fn chips_in_the_lobby(&self, s: &ServerView, all: u64) -> u64 {
        let (untold, later) = self.not_told(s);
        self.held_elsewhere(untold).map_or(all, |held| held.min(all).saturating_sub(later))
    }

    /// The casino's page: the one, or all of them.
    pub(crate) fn casino_pages(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let area = ui.max_rect();
        self.split.area = Some(area);
        // (Picked the last time: nothing's being drawn now that'd be taken away.)
        if let Some(n) = self.poker.casino.split_set.take() {
            self.split_to(n);
        }
        if !self.split.is_on() {
            let by = self.casino_by(area.size());
            self.poker.foot = 0.0;
            size::page_at(ui, size::Place::ALONE, None, by, |ui| self.poker_page(ui, st, s, acts));
            // (Pyr's own notices stay over what I'm betting with, not on it.)
            self.ui.notices_over = self.poker.foot * by;
            return;
        }
        let (ctx, began) = (ui.ctx().clone(), Instant::now());
        // Which I'm at: the one the pointer's on. While I'm writing on one it's that one till I click on another; and nothing changes with a button down (a
        // slider's pulled past its page's edge), or under a window of Pyr's own.
        let (shown, _) = laid_out(area, self.split.n, self.split.on);
        let (at, pressed, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_pressed(), i.pointer.any_down()));
        let open = ctx.memory(|m| m.top_modal_layer()).is_none();
        if let Some(q) = at
            && open
            && (pressed || !down && !size::typing(&ctx))
            && let Some((i, _)) = shown.iter().find(|(_, r)| r.contains(q))
            && ctx.layer_id_at(q).is_none_or(|l| l == ui.layer_id() || l.order == Order::Background)
        {
            self.go_to_page(*i);
        }
        let (mut shown, strip) = laid_out(area, self.split.n, self.split.on);
        self.split.seen = std::array::from_fn(|i| shown.iter().any(|(j, _)| *j == i));
        let word = self.split.asked.map(|a| a.0);
        shown.sort_by_key(|(i, _)| first(self.page(*i), word));
        // (What's been won where nobody can see it isn't kept from anybody.)
        for i in (0..self.split.n).filter(|i| shown.iter().all(|(j, _)| j != i)) {
            if let Some(p) = &mut self.split.kept[i] {
                p.casino.hold = None;
            }
        }
        let was = self.split.chips.replace(super::chips_now(s));
        ui.painter().rect_filled(area, CornerRadius::ZERO, Color32::from_rgb(0x07, 0x05, 0x06));
        let on = self.split.on;
        let mut over = 0.0f32;
        // (How high what I'm betting with is, on each.)
        let mut feet = [0.0f32; MOST];
        for (drawn, (i, r)) in shown.iter().enumerate() {
            let (i, r) = (*i, *r);
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("casino page", i)).max_rect(r));
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            let mut memory = std::mem::take(&mut self.split.memory[i]);
            if i != on {
                self.lend(i);
                self.engine.hush_games(true);
            }
            // (A page with no game on it is told of no rounds: what's been played beside it isn't there to be played over again once it's by itself.)
            if self.poker.casino.game.is_none() || self.poker.table.is_some() || self.poker.tourney.is_some() {
                self.poker.casino.seen_round = s.poker.casino.round_seq;
            }
            let held = self.poker.casino.hold.map(|h| h.0);
            let by = self.casino_by(r.size());
            self.poker.foot = 0.0;
            size::page_at(&mut child, size::Place { n: i, beside: Some(began), hears: i == on }, Some(&mut memory), by, |ui| self.poker_page(ui, st, s, acts));
            feet[i] = by * if self.poker.table.is_none() && self.poker.casino.game.is_some() { CONTROLS } else { self.poker.foot };
            // (Pyr's notices are at the window's foot, over whichever page is there.)
            if r.bottom() > area.bottom() - 2.0 {
                over = over.max(self.poker.foot * by);
            }
            // What's been bet since the last frame comes off what the pages have aside too: my chips stood still till the win beside them was over. (The first
            // that's drawn is the one whose round has just come, if one has: what it has aside is without its bet already, and says how much that was.)
            if drawn == 0
                && let Some(was) = was
            {
                let round = self.poker.casino.hold.map(|h| h.0).filter(|h| held != Some(*h) && !self.poker.casino.game.is_some_and(one_table));
                self.bet_since(round.map(|_| i), |h| less_the_bet(h, was, super::chips_now(s), round));
            }
            if i != on {
                self.engine.hush_games(false);
                self.give_back(i);
            }
            self.split.memory[i] = memory;
        }
        self.ui.notices_over = over;
        // Come to where another page is already (a table there's one of, for me): that's where it is.
        if (0..self.split.n).any(|i| self.split.kept[i].as_ref().is_some_and(|p| same_place(p, &self.poker))) {
            let (table, game) = (self.poker.table.take(), self.poker.casino.game.take());
            self.go_where(|p| if table.is_some() { p.table == table } else { p.table.is_none() && p.casino.game == game });
        }
        // Round the one I'm at, gold; round one where it's my turn, a light that comes and goes, and a word over what I'd bet with. (Not on its bar: it lay on
        // the buttons there.)
        let p = ui.painter().clone();
        for (i, r) in &shown {
            let mine = *i == self.split.on;
            let turn = !mine && self.split.kept[*i].as_ref().is_some_and(|p| my_turn(p, s));
            if !turn {
                let (wide, ink) = if mine { (2.0f32, col::GOLD) } else { (1.0, col::GOLD_DARK.gamma_multiply(0.55)) };
                p.rect_stroke(*r, CornerRadius::ZERO, Stroke::new(wide, ink), StrokeKind::Inside);
                continue;
            }
            super::pace::ask(&ctx, super::pace::SIXTY);
            let beat = 0.5 + 0.5 * (ctx.input(|i| i.time) as f32 * 4.6).sin();
            for (wide, k) in [(16.0f32, 0.10), (10.0, 0.16), (6.0, 0.28), (3.0, 1.0)] {
                p.rect_stroke(*r, CornerRadius::ZERO, Stroke::new(wide, col::EMBER.gamma_multiply(k * (0.55 + 0.45 * beat))), StrokeKind::Inside);
            }
            let g = p.layout_no_wrap("YOUR TURN".into(), theme::display_font("bebas", 22.0), look::INK);
            let size = g.size() + vec2(28.0, 8.0);
            let tag = Rect::from_min_size(pos2(r.left() + 14.0, (r.bottom() - feet[*i] - 12.0 - size.y).max(r.top() + 14.0)), size);
            p.add(egui::epaint::RectShape::filled(tag.expand(2.0), CornerRadius::same(10), col::EMBER.gamma_multiply(0.35 + 0.45 * beat)).with_blur_width(18.0));
            super::vgrad_round(&p, tag, 8.0, col::GOLD2, col::GOLD);
            p.galley(tag.center() - g.size() / 2.0 + vec2(0.0, 1.0), g, look::INK);
        }
        if let Some(strip) = strip {
            self.split_strip(ui, s, strip);
        }
        // My turn on one there's no room for: it rings, once, as it would if it was there.
        for i in 0..self.split.n {
            let turn = shown.iter().all(|(j, _)| *j != i) && self.split.kept[i].as_ref().is_some_and(|p| my_turn(p, s));
            if turn && !std::mem::replace(&mut self.split.rung[i], turn) && !self.poker.casino.mute {
                self.engine.play_poker(Cue::Turn, 0.0, 0.8);
            }
            self.split.rung[i] = turn;
        }
    }

    /// What every page (but one) has aside while a win's being shown there, changed by `less`.
    fn bet_since(&mut self, but: Option<usize>, less: impl Fn(u64) -> u64) {
        let on = self.split.on;
        let drawn = if self.split.aside { self.split.drawn } else { on };
        for (j, page) in self.split.kept.iter_mut().enumerate() {
            // (While one of the others is being drawn, the place it's kept in has the page I'm at in it.)
            let j = if self.split.aside && j == drawn { on } else { j };
            if let Some(h) = page.as_mut().filter(|_| Some(j) != but).and_then(|p| p.casino.hold.as_mut()) {
                h.0 = less(h.0);
            }
        }
        if Some(drawn) != but
            && let Some(h) = &mut self.poker.casino.hold
        {
            h.0 = less(h.0);
        }
    }

    /// Which pages there are, where there isn't room to see them all: what's on each, and the way to it.
    fn split_strip(&mut self, ui: &mut egui::Ui, s: &ServerView, strip: Rect) {
        let p = ui.painter().clone();
        super::vgrad(&p, strip, Color32::from_rgb(28, 16, 16), Color32::from_rgb(14, 8, 10));
        let n = self.split.n;
        let wide = ((strip.width() - 16.0 - 6.0 * (n - 1) as f32) / n as f32).min(260.0);
        let mut to = None;
        for i in 0..n {
            let r = Rect::from_min_size(pos2(strip.left() + 8.0 + i as f32 * (wide + 6.0), strip.top() + 4.0), vec2(wide, STRIP - 8.0));
            let mine = i == self.split.on;
            let page = if mine { Some(&self.poker) } else { self.split.kept[i].as_deref() };
            let turn = !mine && page.is_some_and(|p| my_turn(p, s));
            let name = page.map_or("Lobby".to_string(), |p| name_of(p, s));
            let resp = ui.interact(r, ui.id().with(("casino strip", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if mine {
                look::gold_face(&p, &resp, r, 7.0);
            } else {
                look::dark_face(&p, &resp, r, 7.0);
            }
            let words = if turn { format!("{name} · your turn") } else { name };
            let ink = if mine { look::INK } else if turn { col::GOLD2 } else { col::TEXT };
            let g = super::lobby::fitted(&p, &words, theme::bold_font(14.0), ink, r.width() - 18.0, 1);
            p.galley(r.center() - g.size() / 2.0, g, ink);
            if resp.clicked() {
                to = Some(i);
            }
        }
        if let Some(i) = to {
            self.go_to_page(i);
        }
    }

    /// Whether there's any use in the way to more of them: there's room for two, or there are some.
    pub(crate) fn can_split(&self) -> bool {
        self.split.is_on() || self.split.area.is_some_and(|a| fits(a, 2))
    }

    /// The way to choose how many, under the button at `under`. (Drawn each frame it's open, by whoever has the button.)
    pub(crate) fn split_menu(&mut self, ctx: &egui::Context, under: Rect) {
        if !self.poker.casino.split_menu {
            return;
        }
        let (picked, shut) = menu(ctx, under, self.split_now(), self.split.area.is_some_and(over), |n| self.split.area.is_some_and(|a| fits(a, n)));
        if let Some(n) = picked {
            self.poker.casino.split_set = Some(n);
        }
        if shut || picked.is_some() {
            self.poker.casino.split_menu = false;
        }
    }
}

/// Whether a page is at a tournament: its table, or its lobby. (What a page was last at a table of isn't where it is.)
fn at_tourney(p: &PokerUi, tid: TourneyId) -> bool {
    p.table.is_some() && p.table_tourney == Some(tid) || p.tourney == Some(tid)
}

/// Whether there's nothing on a page but the lobby.
fn at_the_lobby(p: &PokerUi) -> bool {
    p.table.is_none() && p.tourney.is_none() && p.casino.game.is_none()
}

/// Whether it's my turn at the table a page is at, with the others there (or the house) waiting for me: at poker, at blackjack, at dominó.
fn my_turn(page: &PokerUi, s: &ServerView) -> bool {
    if let Some(id) = page.table {
        return s.poker.table(id).is_some_and(|t| t.view.my_seat.is_some() && t.view.to_act == t.view.my_seat);
    }
    match page.casino.game {
        Some(Game::Blackjack) => s.poker.bj.as_ref().is_some_and(|b| {
            let v = &b.view;
            v.my_seat.is_some() && v.stage == BjStage::Playing && v.round.as_ref().is_some_and(|r| r.to_act == v.my_seat && r.phase != Phase::Over)
        }),
        Some(Game::Domino) => s.poker.dom.as_ref().is_some_and(|d| d.view.my_seat.is_some() && d.view.hand.as_ref().is_some_and(|h| h.to_act == d.view.my_seat && h.over.is_none())),
        _ => false,
    }
}

/// What's on a page, in a word or two.
fn name_of(page: &PokerUi, s: &ServerView) -> String {
    if let Some(id) = page.table {
        return s.poker.table(id).map_or("Poker".to_string(), |t| t.view.name.clone());
    }
    match page.casino.game {
        Some(Game::Reels) => pyr_poker::casino::show::machine(page.casino.reels.machine).map_or_else(|| super::reel_themes::theme(page.casino.reels.machine).name, |m| m.name).to_string(),
        Some(g) => g.name().to_string(),
        None if page.tourney.is_some() => "A tournament".to_string(),
        None => "Lobby".to_string(),
    }
}

/// How many to choose from, under the button at `under`: a picture of each as they'd be here (`over`: two go one over the other), the one there is `now` lit;
/// `room` says whether there's any for so many. The one that's pressed, and whether it's to be shut.
fn menu(ctx: &egui::Context, under: Rect, now: usize, over: bool, room: impl Fn(usize) -> bool) -> (Option<usize>, bool) {
    let screen = ctx.content_rect();
    let enough = WAYS.iter().all(|n| room(*n));
    let (w, h) = (300.0f32.min(screen.width() - 16.0), if enough { 146.0 } else { 172.0 });
    let at = pos2(theme::within(under.center().x - w / 2.0, screen.left() + 8.0, screen.right() - w - 8.0), under.bottom() + 10.0);
    let r = Rect::from_min_size(at, vec2(w, h));
    let mut picked = None;
    egui::Area::new(egui::Id::new("casino-split")).order(Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        // (A click beside it, on the page, shuts it and presses nothing there: as the sizes'.)
        ui.interact(Rect::from_min_max(pos2(screen.left(), under.bottom()), screen.max), ui.id().with("beside"), Sense::click());
        ui.allocate_rect(r, Sense::click());
        let p = ui.painter().clone();
        look::panel(&p, r, 14.0, col::GOLD, 0.35);
        p.text(pos2(r.center().x, r.top() + 24.0), Align2::CENTER_CENTER, "How many games at once", theme::bold_font(16.0), col::TEXT);
        let cw = (w - 28.0 - 8.0 * (WAYS.len() - 1) as f32) / WAYS.len() as f32;
        for (i, n) in WAYS.into_iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + 14.0 + i as f32 * (cw + 8.0), r.top() + 44.0), vec2(cw, 88.0));
            let (on, can) = (now == n, room(n) || now == n);
            let resp = ui.interact(c, ui.id().with(("ways", n)), if can { Sense::click() } else { Sense::hover() });
            let resp = if can { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
            if on {
                look::gold_face(&p, &resp, c, 9.0);
            } else {
                look::dark_face(&p, &resp, c, 9.0);
            }
            let ink = if on { look::INK } else { col::TEXT }.gamma_multiply(if can { 1.0 } else { 0.35 });
            panes(&p, Rect::from_center_size(pos2(c.center().x, c.top() + 34.0), vec2(44.0, 30.0)), n, over, ink);
            p.text(pos2(c.center().x, c.bottom() - 17.0), Align2::CENTER_CENTER, if n == 1 { "One".to_string() } else { format!("{n} at once") }, theme::bold_font(13.5), ink);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, can, on, format!("{n} at once")));
            if resp.clicked() && can {
                picked = Some(n);
            }
        }
        if !enough {
            p.text(pos2(r.center().x, r.bottom() - 20.0), Align2::CENTER_CENTER, "More fit in a bigger window, or fullscreen", theme::font(13.0), col::MUTED);
        }
    });
    let away = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| !r.contains(q) && !under.contains(q)));
    (picked, away || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
}

/// The button's face: so many panes, in `r` (two of them one `over` the other, or beside each other).
pub fn panes(p: &egui::Painter, r: Rect, n: usize, over: bool, ink: Color32) {
    let line = Stroke::new((r.height() / 13.0).max(1.4), ink);
    p.rect_stroke(r, CornerRadius::same(3), line, StrokeKind::Inside);
    if n > 2 || n == 2 && !over {
        p.line_segment([pos2(r.center().x, r.top()), pos2(r.center().x, r.bottom())], line);
    }
    if n > 2 || n == 2 && over {
        p.line_segment([pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)], line);
    }
}

/// Whether a page of mine has just played on that word of the house's, and what's come of it isn't here yet. (`asked`: the last one that was played on, when so many `turns` had come back, and since when that is.)
fn gone(asked: Option<([u8; 32], u64, Instant)>, word: &[u8; 32], turns: u64) -> bool {
    asked.is_some_and(|(x, had, since)| x == *word && had == turns && since.elapsed() < WAITS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(312.0, 24.0), vec2(w, h))
    }

    /// However many there are they're all on the page, none over another, all as big; and there's never one too small to read.
    #[test]
    fn they_all_have_their_place() {
        for (w, h) in [(968.0, 776.0), (1_224.0, 808.0), (1_608.0, 1_016.0), (2_248.0, 1_404.0), (2_560.0, 1_440.0), (900.0, 1_500.0), (300.0, 200.0)] {
            let a = area(w, h);
            for n in WAYS {
                for on in 0..n {
                    let (shown, strip) = laid_out(a, n, on);
                    assert!(shown.iter().any(|(i, _)| *i == on), "{n} on {w} by {h}: the one I'm at isn't there");
                    assert_eq!(strip.is_none(), shown.len() == n, "{n} on {w} by {h}");
                    for (k, (i, r)) in shown.iter().enumerate() {
                        assert!(*i < n && a.expand(0.1).contains_rect(*r), "{n} on {w} by {h}: {r:?}");
                        assert!(shown.len() == 1 || r.width() >= LEAST.x && r.height() >= LEAST.y, "{n} on {w} by {h}: {r:?}");
                        assert!(strip.is_none_or(|s| !s.shrink(0.5).intersects(*r)), "{n} on {w} by {h}: under the strip");
                        assert!(shown[..k].iter().all(|(j, o)| j != i && !o.shrink(0.1).intersects(*r) && (o.size() - r.size()).length() < 0.1), "{n} on {w} by {h}");
                    }
                }
            }
        }
        // A window as it first opens has room for the one; a common screen for two, and four with it maximized; one that's higher than it's wide, one over the other.
        assert_eq!([1, 2, 4].map(|n| fits(area(968.0, 776.0), n)), [true, false, false]);
        assert_eq!([1, 2, 4].map(|n| fits(area(1_224.0, 808.0), n)), [true, true, false]);
        assert_eq!([1, 2, 4].map(|n| fits(area(1_608.0, 1_016.0), n)), [true, true, true]);
        assert!(places(area(900.0, 1_500.0), 2)[1].top() > places(area(900.0, 1_500.0), 2)[0].bottom());
        // Beside each other as their picture has them, where that's as good (a window 2400 by 1500 at his scale: one over the other was a hundredth bigger).
        assert_eq!([(1_288.0, 976.0), (1_608.0, 1_016.0), (2_248.0, 1_404.0), (900.0, 1_500.0), (1_224.0, 808.0)].map(|(w, h)| over(area(w, h))), [false, false, false, true, false]);
    }

    /// Two pages can't both be at a table there's one of for me; they can at two poker tables, or at two machines.
    #[test]
    fn one_place_at_a_time_where_there_is_one() {
        let page = |table: Option<u64>, game: Option<Game>| {
            let mut p = PokerUi { table, ..Default::default() };
            p.casino.game = game;
            p
        };
        assert!(same_place(&page(Some(4), None), &page(Some(4), None)));
        assert!(!same_place(&page(Some(4), None), &page(Some(5), None)));
        assert!(same_place(&page(None, Some(Game::Blackjack)), &page(None, Some(Game::Blackjack))));
        assert!(!same_place(&page(None, Some(Game::Blackjack)), &page(None, Some(Game::Roulette))));
        assert!(!same_place(&page(None, Some(Game::Reels)), &page(None, Some(Game::Reels))));
        assert!(!same_place(&page(None, None), &page(None, None)));
        assert!(!same_place(&page(Some(4), Some(Game::Blackjack)), &page(None, Some(Game::Blackjack))));
    }

    /// The page whose round it is comes first, then the tables others are at too, then the rest: what it's won is put aside before anybody says what I have.
    #[test]
    fn whose_round_it_is_comes_first() {
        let page = |game: Option<Game>, asked: Option<u8>, table: Option<u64>| {
            let mut p = PokerUi { table, ..Default::default() };
            (p.casino.game, p.casino.asked) = (game, asked.map(|a| [a; 32]));
            p
        };
        let pages = [page(None, None, None), page(Some(Game::Dragon), Some(3), None), page(Some(Game::Baccarat), None, None), page(Some(Game::Reels), Some(9), None), page(Some(Game::Baccarat), None, Some(4))];
        let order = |word: Option<u8>| {
            let mut all: Vec<usize> = (0..pages.len()).collect();
            all.sort_by_key(|i| first(Some(&pages[*i]), word.map(|w| [w; 32])));
            all
        };
        assert_eq!(order(Some(9)), [3, 2, 0, 1, 4]);
        assert_eq!(order(Some(3)), [1, 2, 0, 3, 4]);
        // (Nothing's been asked for yet: nobody's is.)
        assert_eq!(order(None), [2, 0, 1, 3, 4]);
        assert_eq!(first(None, Some([9; 32])), 2);
    }

    /// While a win's being shown on one page, what's bet on another comes off what everybody says I have, and a loss there isn't a gain once it's over.
    #[test]
    fn a_bet_comes_off_while_a_win_is_shown() {
        // 10,000: a machine takes 100 and its reels turn (9,900 aside, and 500 on its way). Dice beside it take 100 and lose.
        let (machine, after_the_spin) = (9_900, 10_400);
        let (dice, now) = (10_300, 10_300);
        let machine = less_the_bet(machine, after_the_spin, now, Some(dice));
        assert_eq!(machine, 9_800);
        // The dice are over first: 9,800 till the reels stop, and 10,300 then. (It went up by 100, for a bet that was lost.)
        assert_eq!([Some(machine), Some(dice)].into_iter().flatten().min(), Some(9_800));
        // The dice won 300: that's the same till it's been seen.
        assert_eq!(less_the_bet(9_900, 10_400, 10_600, Some(10_300)), 9_800);
        // A bet that goes down on a table's cloth: my chips are less by that, and nothing's on its way.
        assert_eq!(less_the_bet(9_900, 10_400, 10_150, None), 9_650);
        // Something came: it's not said before the win is, and nothing's lost.
        assert_eq!(less_the_bet(9_900, 10_400, 12_000, None), 9_900);
        assert_eq!(less_the_bet(50, 10_400, 200, None), 0);
    }

    /// One that waits for the house's word is played as soon as there's one, by the game it's of; a press is let go of after a moment, auto play when it's
    /// stopped and not before; and nobody wants one of a game that's been left.
    #[test]
    fn what_waits_is_played_or_let_go_of() {
        let (soon, long) = (Duration::from_millis(200), Duration::from_secs(9));
        let w = |what: Soon, auto: bool| Waiting { what, since: Instant::now(), auto };
        for (what, game) in [(Soon::Slots(Feature::default()), Game::Slots), (Soon::Reels(true), Game::Reels), (Soon::Dice, Game::Dice), (Soon::Plinko, Game::Plinko)] {
            assert_eq!(w(what, false).now(game, false, true, soon), Some(true));
            assert_eq!(w(what, false).now(game, false, false, soon), Some(false), "not yet");
            assert_eq!(w(what, false).now(game, false, true, long), None, "a press is for a moment");
            assert_eq!(w(what, true).now(game, true, false, long), Some(false), "auto play waits for as long as it's on");
            assert_eq!(w(what, true).now(game, true, true, long), Some(true));
            assert_eq!(w(what, true).now(game, false, true, soon), None, "stopped");
            assert_eq!(w(what, false).now(Game::Keno, false, true, soon), None, "at another game");
        }
    }

    /// (Dec 29) A word that's been played on is nobody else's till that round is back, whatever else the house answers meanwhile, with the same word in it: what I say in the middle of another page's bonus, a look at
    /// how the casino is. (Both pages played on the one word, and the second was refused.)
    #[test]
    fn a_word_is_played_on_once() {
        use pyr_engine::casino::CasinoLive;
        let (now, word) = (Instant::now(), [7; 32]);
        let mut c = CasinoLive { turns: 5, commit: Some(word), ..Default::default() };
        let asked = Some((word, c.turns, now));
        assert!(!gone(None, &word, c.turns) && gone(asked, &word, c.turns));
        c.answers += 3;
        assert!(gone(asked, &word, c.turns), "those answers are to something else");
        assert!(!gone(asked, &[8; 32], c.turns), "the next word's anybody's");
        assert!(!gone(asked, &word, c.turns + 1), "and so is this one when that round's been refused");
        assert!(!gone(Some((word, c.turns, now.checked_sub(WAITS + Duration::from_millis(1)).unwrap())), &word, c.turns), "or when nobody answers");
    }

    /// At a tournament's when its table or its lobby is on it; not for having been at one.
    #[test]
    fn a_table_thats_been_left_isnt_where_i_am() {
        let page = |table: Option<u64>, was: Option<TourneyId>, tourney: Option<TourneyId>| PokerUi { table, table_tourney: was, tourney, ..Default::default() };
        assert!(at_tourney(&page(Some(3), Some(8), None), 8) && at_tourney(&page(None, None, Some(8)), 8));
        assert!(!at_tourney(&page(None, Some(8), None), 8) && !at_tourney(&page(Some(3), Some(8), None), 9));
    }

    /// What's told once goes with me from page to page, and how I like my cards is the same on all of them; what each is at stays where it is.
    #[test]
    fn what_goes_with_me() {
        let (mut from, mut to) = (PokerUi { open: Some("a server".into()), four_color: true, table: Some(3), ..Default::default() }, PokerUi { table: Some(9), ..Default::default() });
        from.told.insert("a server".into(), (7, 2));
        from.casino.opened = Some(("a server".into(), 2));
        carry(&mut from, &mut to);
        assert_eq!((to.told.get("a server"), to.four_color, to.table, to.open.as_deref()), (Some(&(7, 2)), true, Some(9), Some("a server")));
        assert_eq!((from.table, from.told.is_empty(), to.casino.opened.as_ref()), (Some(3), true, Some(&("a server".to_string(), 2))));
    }
}
