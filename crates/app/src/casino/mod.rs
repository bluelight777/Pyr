//! Pyr Casino in the app: the floor (every game, the Phoenix Jackpot, big wins as they happen,
//! Pyr Friday Night) and a table for each game against the house. Poker (tables and
//! tournaments) is in `crate::poker`; this is everything else.
//!
//! The server plays every round; this draws it, animates it, and checks it: the engine plays
//! each round again from its seeds (see `pyr_engine::casino`), and the count of rounds checked
//! is on every table's top bar.

pub mod album;
pub mod art;
pub mod auto;
pub mod baccarat;
pub mod bactable;
pub mod bigwin;
pub mod rise;
pub mod rltable;
pub mod minis;
pub mod news;
pub mod opening;
pub mod row;
pub mod row_styles;
pub mod stake;
pub mod bjtable;
pub mod blackjack;
pub mod bonfire;
pub mod chat;
pub mod chips;
pub mod cheer;
pub mod craps;
pub mod crapstable;
pub mod cube;
pub mod curtain;
pub mod dice;
pub mod domtable;
pub mod dragon;
pub mod emotes;
pub mod floor;
pub mod games_menu;
pub mod humor;
pub mod info;
pub mod invite;
pub mod keno;
pub mod levels;
pub mod keys;
pub mod lobby;
pub mod look;
pub(crate) mod menus;
pub(crate) mod pages;
pub mod pick;
pub(crate) mod pokerroom;
pub mod picker;
pub mod menubar;
pub mod packs;
pub mod plinko;
pub mod pics;
pub mod pace;
pub mod reel_themes;
pub mod reels;
pub mod rmshow;
pub mod show;
pub mod roulette;
pub mod scene;
pub mod size;
pub mod sharp;
pub mod slots;
pub mod spin;
pub mod split;
pub mod store;
#[cfg(all(test, target_os = "linux"))]
mod traces;
#[cfg(all(test, target_os = "linux"))]
mod whale;

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::Game;
use pyr_poker::net::RoundView;

use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

/// The casino's own colors (it looks like a casino whatever skin Pyr wears).
pub mod col {
    use eframe::egui::Color32;
    pub const NIGHT: Color32 = Color32::from_rgb(0x0b, 0x0c, 0x14);
    pub const GOLD: Color32 = Color32::from_rgb(0xf5, 0xc4, 0x51);
    pub const GOLD2: Color32 = Color32::from_rgb(0xff, 0xe2, 0x9a);
    pub const GOLD_DARK: Color32 = Color32::from_rgb(0x8a, 0x64, 0x1c);
    pub const EMBER: Color32 = Color32::from_rgb(0xff, 0x7a, 0x1a);
    pub const RED: Color32 = Color32::from_rgb(0xd2, 0x2f, 0x3c);
    pub const BLUE: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xe0);
    pub const GREEN: Color32 = Color32::from_rgb(0x2f, 0xb8, 0x6a);
    pub const FELT: Color32 = Color32::from_rgb(0x0f, 0x5a, 0x3a);
    pub const FELT_DARK: Color32 = Color32::from_rgb(0x05, 0x26, 0x18);
    pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xee, 0xe2);
    pub const MUTED: Color32 = Color32::from_rgb(0xb8, 0xab, 0x96);
    pub const WIN: Color32 = Color32::from_rgb(0x6a, 0xe8, 0x8a);
    pub const LOSE: Color32 = Color32::from_rgb(0xf0, 0x7a, 0x6a);
}

/// Chip values on the rack.
pub const CHIPS: [u64; 12] = [1, 5, 25, 100, 500, 1_000, 5_000, 25_000, 100_000, 500_000, 1_000_000, 5_000_000];

/// A table's rack (0.13.28's): from the biggest chip not over its least bet to the biggest not
/// over its most (the Crown Room's 5K to 5,000K, Hearth's 5 to 1K).
pub fn table_chips(min_bet: u64, max_bet: u64) -> (u64, u64) {
    let below = |n: u64| CHIPS.iter().copied().filter(|c| *c <= n).last().unwrap_or(1);
    (below(min_bet), below(max_bet))
}
/// A chip's cell on the rack at full size (22 a side and 8 between), and the least it may be
/// (10 a side), as 0.13.28's.
const CELL: f32 = 52.0;
const MIN_CELL: f32 = 10.0 * CELL / 22.0;

/// How big the bet's words are under the chips, on a bar with no room for them beside those.
const BELOW: f32 = 16.0;

/// `n` chips with the bet's words (`words` big) under them, in `room` along a bar: how wide a chip's cell is, how far the chips go up from where they'd be by
/// themselves, and how far under the bar's middle the words begin. `None` where the chips would be too small to press, or the words don't fit.
fn rack_over_words(room: f32, n: f32, words: egui::Vec2) -> Option<(f32, f32, f32)> {
    let cell = (room / n).min(40.0);
    (cell >= MIN_CELL && words.x <= room).then(|| {
        // (A chip by itself has its middle 4 over the bar's; and the one that's picked is 6 higher than the rest.)
        let r = cell * 22.0 / CELL;
        let top = -(2.0 * r + 3.0 + words.y) / 2.0 + 2.0;
        (cell, -(top + r) - 4.0, top + 2.0 * r + 3.0)
    })
}

/// Where a bar's chips go: beside the bet's words, each in a cell so wide; over them (as `rack_over_words` has it); or where there's room for neither, apart.
enum Rack {
    Beside(f32),
    Over(f32, f32, f32),
    Apart,
}

/// With `room` along the bar for `n` chips and the bet's words, `beside` them so wide or `under` them so big.
fn rack_in(room: f32, n: f32, beside: f32, under: egui::Vec2) -> Rack {
    let cell = ((room - 18.0 - beside) / n).min(CELL);
    if cell >= 33.0 {
        return Rack::Beside(cell);
    }
    rack_over_words(room, n, under).map_or(Rack::Apart, |(cell, up, down)| Rack::Over(cell, up, down))
}

/// How wide a table's buttons are, of how wide they'd be (`wide`, all there are at once on a bar `bar` across): less on a narrow page, by a fifth at the most, so that
/// its `n` chips are big enough to read. (Dec 29: blackjack's five were 26 dots across in a small window, "100" on them two high.)
fn squeezed(bar: f32, wide: &[f32], n: usize) -> f32 {
    let between = 16.0 + 14.0 + 12.0 * (wide.len() + 1) as f32;
    ((bar - between - 40.0 * n as f32) / wide.iter().sum::<f32>()).clamp(0.8, 1.0)
}

/// How many chips there are on a rack from `range.0` to `range.1`.
fn chips_in(range: (u64, u64)) -> usize {
    CHIPS.iter().filter(|v| (range.0..=range.1).contains(*v)).count().max(1)
}

/// Whether a rack of these chips has no place along a bar up to `right`, whatever's bet (`most`: the longest its words get). A page that has a place of its own for
/// them then asks before it's laid out; on the others they're on a tray over the bar.
fn rack_is_apart(p: &egui::Painter, bar: Rect, right: f32, range: (u64, u64), most: &str) -> bool {
    let big = |size: f32| p.layout_no_wrap(most.to_string(), theme::bold_font(size), Color32::WHITE).size();
    matches!(rack_in(right - 10.0 - bar.left() - 16.0, chips_in(range) as f32, big(16.0).x, big(BELOW)), Rack::Apart)
}

/// The bets Reel Row's and Ember Dragon's spins can be at this house: to 100,000 where it takes
/// them (`big_slot_bets`, 0.13.4), else to 10,000.
pub fn slot_bets(s: &ServerView) -> &'static [u64] {
    let all = &pyr_poker::casino::reels::BETS;
    if s.has(pyr_proto::control::BIG_SLOT_BETS_FEATURE) { all } else { &all[..9] }
}

/// What a spin may cost on the slots made anew, at this house, and the most of it that's mine to spin for (0.18.1; Blue, Dec 30: "make the stakes go higher in Pyr Casino slots all the way up to
/// 10 million spins"). A house from before that takes up to 100,000, from anybody.
pub fn show_bets(s: &ServerView) -> (&'static [u64], u64) {
    use pyr_poker::casino::show::{BETS, FIRST_BETS, top_bet};
    let all = &BETS;
    if s.has(pyr_proto::control::SLOTS_10M_FEATURE) {
        (all, top_bet(chips_now(s), s.poker.me.as_ref().map_or(0, |m| m.top_bet)))
    } else {
        (&all[..FIRST_BETS], all[FIRST_BETS - 1])
    }
}

/// The rack's next chip down (`step` −1) or up (+1) from `chip`, among those from `range.0` to
/// `range.1` (from a chip not on this rack: the nearest one that way).
fn next_chip(chip: u64, range: (u64, u64), step: i32) -> u64 {
    let rack: Vec<u64> = CHIPS.iter().copied().filter(|v| (range.0..=range.1).contains(v)).collect();
    if rack.is_empty() {
        return chip;
    }
    let below = rack.iter().filter(|v| **v < chip).count() as i32;
    let at = if rack.contains(&chip) { below + step } else if step < 0 { below - 1 } else { below };
    rack[at.clamp(0, rack.len() as i32 - 1) as usize]
}

/// A win shown big over the table (0.13.28's big win, `bigwin`): its amount counts up through
/// the levels it reaches (Big, Mega, Epic, Legendary, Mythic; a jackpot ends on the crown), each
/// landing on its plaque with a hit and a fountain of coins; a click jumps to the total, another
/// carries on.
pub struct Celebration {
    pub amount: u64,
    pub since: Instant,
    /// The count's moments (see `bigwin::Plan`), and when a click jumped to the total.
    pub plan: bigwin::Plan,
    pub skipped: Option<Instant>,
    /// At a slot (its sounds are the slots'), and how far into it its sounds have played.
    pub slot: bool,
    pub heard: f32,
    /// Fading out since (the next round's begun: 0.13.28's goes the same way).
    pub closing: Option<Instant>,
}

/// A round's result called out big over its table (the size a stream's viewers can read):
/// what, a line under it, its color, where (a fraction of the table's area across and down),
/// and from when.
pub struct Announcement {
    pub title: String,
    pub sub: String,
    pub color: Color32,
    pub at: (f32, f32),
    pub since: Instant,
}

/// The casino's screens' state.
pub struct CasinoUi {
    /// The game open (none: the floor, in the lobby).
    pub game: Option<Game>,
    /// The server the casino was opened on (its state asked for), and at which of my logins there (`ServerView::logins`).
    pub opened: Option<(String, u64)>,
    /// The chip picked on the rack.
    pub chip: u64,
    /// When I last sent an emote at a table (they're a moment apart at least).
    pub emote_last: Option<std::time::Instant>,
    pub fullscreen: bool,
    pub fullscreen_on: bool,
    /// Streamer mode's stage put away (Esc) until the game or table is left.
    pub stage_off: bool,
    /// The stream layout's menu, open under this button.
    pub stream_menu: Option<Rect>,
    /// Streamer mode: my chips when it came on (the session's up or down from there).
    pub session_start: Option<u64>,
    /// Every game's sounds off, poker's too (the games' volume's Sound off; not kept).
    pub mute: bool,
    /// What's typed in "+ Invite"'s Look for someone.
    pub invite_query: String,
    /// The games' volume as the settings have it, this frame, and as it's just been moved (and
    /// whether to keep it), to be set after the frame (see `games_volume_menu`).
    pub games_volume: f32,
    pub games_volume_set: Option<(f32, bool)>,
    /// Rounds and big wins already shown, and answers already had.
    pub seen_round: u64,
    pub seen_answers: u64,
    pub seen_big_win: u64,
    /// The big win on the banner at the top (someone else's), Congrats! and drinks for mine
    /// already told, and whether 0.13.28's demo banner has shown (`PYR_DEMO_CHEER`).
    pub win_banner: Option<cheer::WinBanner>,
    pub seen_cheered: u64,
    pub demo_cheer_shown: bool,
    /// A request on its way, since when.
    pub pending: Option<Instant>,
    pub celebration: Option<Celebration>,
    /// A big win waiting for its moment while another shows (it takes its place then: Plinko's
    /// balls keep landing under one, as 0.13.28's).
    pub celebration_next: Option<Celebration>,
    pub announcement: Option<Announcement>,
    /// Sounds to play later (animations land on them).
    pub sounds: Vec<(Instant, Cue, f32, f32)>,
    pub fairness_open: bool,
    /// The Games menu (0.13.6), open under the casino bar's Games button.
    pub games_menu: bool,
    /// Where the lobby's to go when it's next drawn (the Games menu's "See all", its way back).
    pub jump: Option<games_menu::Jump>,
    /// When the floor was last drawn, and last asked the casino's state again (who's playing
    /// what): on coming back to it, and every 45 seconds on it, as 0.13.28.
    pub floor_drawn: f64,
    pub floor_asked: f64,
    /// The balance while a round plays out on screen: the chips with the bet taken but not yet
    /// the win, until the round settles there (or the time given, at the latest).
    pub hold: Option<(u64, Instant)>,
    /// What came besides a round's win (a mission done, an achievement), till it's told of: it goes on the balance then.
    pub owed: Option<(u64, Instant)>,
    /// The balance as shown (it counts up to a win), what it last counted to, and the last
    /// gain, since when (it floats up from the balance).
    pub shown_chips: Option<f64>,
    pub last_target: u64,
    pub gain: Option<(u64, Instant)>,
    pub slots: slots::SlotsUi,
    pub bj: blackjack::BjUi,
    /// Blackjack at a table of seven (0.12.0 servers).
    pub bjt: bjtable::BjTableUi,
    /// Craps and baccarat at tables of five (0.12.0 servers).
    pub crt: crapstable::CrapsTableUi,
    pub bact: bactable::BacTableUi,
    /// Roulette at a table of five (0.13.0 servers).
    pub rlt: rltable::RlTableUi,
    /// Dominó Cubano at tables of four (0.13.11 servers).
    pub domt: domtable::DomTableUi,
    /// The Bonfire: its card, my embers, and the show when it's lit.
    pub bonfire: bonfire::BonfireUi,
    pub roulette: roulette::RouletteUi,
    pub baccarat: baccarat::BacUi,
    pub craps: craps::CrapsUi,
    pub dice: dice::DiceUi,
    pub keno: keno::KenoUi,
    /// Plinko (0.13.5).
    pub plinko: plinko::PlinkoUi,
    /// Reel Row's machines (the one open, and its reels); from 0.13.0, with their mini games and
    /// Play Feature.
    pub reels: reels::ReelsUi,
    pub row: row::RowUi,
    /// The slots made anew (0.18): the one that's open.
    pub show: show::ShowUi,
    /// Those play no music here; that's just been changed, to be kept after the frame; and somebody's talking to me just now.
    pub no_music: bool,
    pub no_music_set: Option<bool>,
    pub voices: bool,
    /// Ember Dragon.
    pub dragon: dragon::DragonUi,
    /// A slot's Info panel, open on this tab; Game Statistics' own tab; and the statistics last
    /// asked for (whose, when).
    pub info: Option<info::InfoTab>,
    /// How many times it's been opened: each time it starts at its top.
    pub info_opens: u32,
    pub info_stats: info::StatsTab,
    pub info_asked: Option<(String, Instant)>,
    /// The game that's open, by its statistics key, and since when; and what I was last at, to be kept after the frame.
    pub at: Option<(String, Instant)>,
    pub recent_set: Option<Vec<String>>,
    /// The size picked for it, to be kept once the frame's over; and whether the way to pick one is open.
    pub size_set: Option<u16>,
    /// The deck I see, picked just now (the four-color one, its faces): kept in the settings once the frame's over.
    pub deck_set: Option<(bool, crate::poker::cards::Faces)>,
    pub size_menu: bool,
    /// The way to pick how many games there are at once is open; how many were picked, till the frame's over; the house's word for the round this page last
    /// asked for; and one it's to ask for as soon as there's a word for it (`split`).
    pub split_menu: bool,
    pub split_set: Option<usize>,
    pub asked: Option<[u8; 32]>,
    pub soon: Option<split::Waiting>,
    /// What was on this page when it was last drawn: the game, and which machine of the reels'; and when that was ([`Self::plays_here`]).
    on_page: Option<(Option<(Game, u8)>, Instant)>,
    /// The tier picked on the VIP Club's road, to see what it gives.
    pub vip_pick: Option<usize>,
    /// The lobby's pictures that move (0.16.29).
    pub scenes: scene::Scenes,
    /// The store (0.16.32).
    pub store: store::StoreUi,
}

impl Default for CasinoUi {
    fn default() -> Self {
        CasinoUi {
            game: None,
            opened: None,
            chip: 25,
            emote_last: None,
            fullscreen: false,
            fullscreen_on: false,
            stage_off: false,
            stream_menu: None,
            session_start: None,
            mute: false,
            invite_query: String::new(),
            games_volume: 1.0,
            games_volume_set: None,
            seen_round: 0,
            seen_answers: 0,
            seen_big_win: 0,
            win_banner: None,
            seen_cheered: 0,
            demo_cheer_shown: false,
            pending: None,
            celebration: None,
            celebration_next: None,
            announcement: None,
            sounds: Vec::new(),
            fairness_open: false,
            games_menu: false,
            jump: None,
            floor_drawn: 0.0,
            floor_asked: 0.0,
            hold: None,
            owed: None,
            shown_chips: None,
            last_target: 0,
            gain: None,
            slots: Default::default(),
            bj: Default::default(),
            bjt: Default::default(),
            crt: Default::default(),
            bact: Default::default(),
            rlt: Default::default(),
            domt: Default::default(),
            bonfire: Default::default(),
            roulette: Default::default(),
            baccarat: Default::default(),
            craps: Default::default(),
            dice: Default::default(),
            keno: Default::default(),
            plinko: Default::default(),
            reels: Default::default(),
            row: Default::default(),
            show: Default::default(),
            no_music: false,
            no_music_set: None,
            voices: false,
            dragon: Default::default(),
            info: None,
            info_opens: 0,
            info_stats: Default::default(),
            info_asked: None,
            at: None,
            recent_set: None,
            size_set: None,
            deck_set: None,
            size_menu: false,
            split_menu: false,
            split_set: None,
            asked: None,
            soon: None,
            on_page: None,
            vip_pick: None,
            scenes: Default::default(),
            store: Default::default(),
        }
    }
}

impl CasinoUi {
    /// A sound `after` from now.
    pub fn sound_in(&mut self, after: f32, cue: Cue, pan: f32, vol: f32) {
        self.sounds.push((Instant::now() + Duration::from_secs_f32(after.max(0.0)), cue, pan, vol));
    }

    /// What a round pays comes back, `after` from now: it sounds like a win when it's more than was bet, and like chips when it isn't.
    /// (0.16.29: keno, roulette, baccarat and craps sounded like a win for half the bet back.)
    pub fn paid_sound(&mut self, paid: u64, wagered: u64, after: f32) {
        let won = paid > wagered;
        if won {
            self.sound_in(after, Cue::WinSmall, 0.0, 0.8);
        }
        if paid > 0 {
            self.sound_in(after + if won { 0.2 } else { 0.0 }, Cue::Chips, 0.0, 0.7);
        }
    }

    /// How long what a round brought besides its win (a level, a mission done) waits to be told, till it's been seen how it came out: a ball of Plinko's
    /// has yet to fall.
    pub fn after_a_round(&self) -> Duration {
        rise::AFTER_A_ROUND + if self.game == Some(Game::Plinko) { self.plinko.falling() } else { Duration::ZERO }
    }

    /// Said each time this page is drawn (`table`: there's a poker table on it, or a tournament). Only the game that's here plays by itself, and only while it's here: whichever way I've left it (for the
    /// lobby, another game, a table I was asked to, a channel, Home), it has stopped, and stands still when I'm back. (It began again as soon as its page was there, with my chips; on another server too.) A
    /// look elsewhere of less than a minute is no leaving.
    pub(crate) fn plays_here(&mut self, table: bool, now: Instant) {
        let here = self.game.filter(|_| !table).map(|g| (g, if g == Game::Reels { self.reels.machine } else { 0 }));
        let was = self.on_page.replace((here, now));
        if was.is_some_and(|(what, when)| what != here || now.saturating_duration_since(when) > show::LEFT) {
            self.stops();
        }
    }

    fn stops(&mut self) {
        let autos = [&mut self.slots.auto, &mut self.dragon.auto, &mut self.row.auto, &mut self.show.auto, &mut self.reels.auto, &mut self.dice.auto, &mut self.keno.auto, &mut self.plinko.auto];
        autos.into_iter().for_each(|a| a.stop());
    }

    /// The round's on the table: the win goes on the balance now.
    pub fn settle_balance(&mut self) {
        self.hold = None;
    }

    /// The round settles on screen by itself at `at` (the balance waits till then).
    pub fn settle_at(&mut self, at: Instant) {
        if let Some(h) = &mut self.hold {
            h.1 = at;
        }
    }

    /// The house said no: a table I asked for isn't coming, and I'm at whichever there is. (Blackjack's page and dominó's stood there empty for five seconds, seating me at it.)
    pub fn no_new_table(&mut self) {
        (self.bjt.follow_new, self.domt.follow_new) = (None, None);
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some_and(|t| t.elapsed() < Duration::from_secs(10))
    }

    /// Calls a round's result out big over the table, `delay` from now: `at` is where (a
    /// fraction of the table's area, across and down).
    pub fn announce(&mut self, title: impl Into<String>, sub: impl Into<String>, color: Color32, at: (f32, f32), delay: f32) {
        self.announcement = Some(Announcement { title: title.into(), sub: sub.into(), color, at, since: Instant::now() + Duration::from_secs_f32(delay.max(0.0)) });
    }

    /// Shows a win big, if it's big enough (ten times what was staked, or a jackpot).
    pub fn celebrate(&mut self, paid: u64, wagered: u64, jackpot: bool, delay: f32) {
        let m = pyr_poker::casino::multiple_x100(paid, wagered);
        if !jackpot && m < bigwin::LEVELS[0].from_x100 {
            return;
        }
        let plan = bigwin::Plan::new(m, jackpot);
        let slot = matches!(self.game, Some(Game::Slots | Game::Dragon | Game::Reels));
        let cel = Celebration { amount: paid, since: Instant::now() + Duration::from_secs_f32(delay), plan, skipped: None, slot, heard: -1.0, closing: None };
        // (One showing stays till this one's moment comes, then gives way to it.)
        if delay > 0.0 && self.celebration.as_ref().is_some_and(|c| c.closing.is_none()) {
            self.celebration_next = Some(cel);
        } else {
            self.celebration = Some(cel);
            self.celebration_next = None;
        }
    }

    /// A new round's begun: a big win showing fades out (as 0.13.28's), one not shown yet goes.
    pub fn end_celebration(&mut self) {
        self.celebration_next = None;
        let now = Instant::now();
        match &mut self.celebration {
            Some(c) if now < c.since => self.celebration = None,
            Some(c) => {
                c.closing.get_or_insert(now);
            }
            None => {}
        }
    }
}

/// My chips now: my record's (kept up to date by every round, buy-in and gift), or the casino's
/// own count until my record has come.
pub fn chips_now(s: &ServerView) -> u64 {
    s.poker.me.as_ref().map(|m| m.chips).unwrap_or(s.poker.casino.chips)
}

/// "x12.50" from hundredths.
pub fn times(x100: u64) -> String {
    if x100 % 100 == 0 { format!("{}×", x100 / 100) } else { format!("{}.{:02}×", x100 / 100, x100 % 100) }
}

/// Whether a game's played by myself, and what I had before a win at it is worked out of what I had after.
fn played_alone(game: Game) -> bool {
    matches!(game, Game::Slots | Game::Dice | Game::Keno | Game::Reels | Game::Dragon)
}

/// What I had without the win of a round that's still going, as its page has it (`held`). In a game played `alone` whatever else came with it is in that too
/// (`untold`: a level's chips), and comes off.
fn without_its_win(held: u64, alone: bool, untold: u64) -> u64 {
    if alone { held.saturating_sub(untold) } else { held }
}

/// What a game's bar says I have. `real`: all of it, a level's chips I've not been told of among them (`untold`). `held`: while a round's still going, here or
/// on a page beside this one, what I had without its win ([`without_its_win`]). `later`: what's been told of but isn't on my chips yet.
fn to_show(real: u64, held: Option<u64>, untold: u64, later: u64) -> u64 {
    held.unwrap_or(real.saturating_sub(untold)).saturating_sub(later)
}

/// Slows down to a stop, overshooting a little and settling back.
pub fn ease_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.2;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// A vertical gradient filling `r`.
pub fn vgrad(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Between two colors.
pub fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let k = k.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// A horizontal gradient filling `r`.
pub fn hgrad(p: &egui::Painter, r: Rect, left: Color32, right: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), left);
    m.colored_vertex(r.right_top(), right);
    m.colored_vertex(r.right_bottom(), right);
    m.colored_vertex(r.left_bottom(), left);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// A vertical gradient filling `r`, its corners rounded by `radius`.
pub fn vgrad_round(p: &egui::Painter, r: Rect, radius: f32, top: Color32, bottom: Color32) {
    vgrad_round_fn(p, r, radius, |k| mix(top, bottom, k));
}

/// `r` with its corners rounded by `radius`, shaded down it by `color` (from 0 at the top to 1
/// at the bottom). (A fan from the middle: the shading is exact along the edges.)
pub fn vgrad_round_fn(p: &egui::Painter, r: Rect, radius: f32, color: impl Fn(f32) -> Color32) {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let at = |y: f32| color(((y - r.top()) / r.height().max(1.0)).clamp(0.0, 1.0));
    let mut m = egui::Mesh::default();
    let c = r.center();
    m.colored_vertex(c, at(c.y));
    let seg = 10;
    // Clockwise from the bottom right (y grows downwards).
    let corners = [(pos2(r.right() - rad, r.bottom() - rad), 0.0f32), (pos2(r.left() + rad, r.bottom() - rad), 90.0), (pos2(r.left() + rad, r.top() + rad), 180.0), (pos2(r.right() - rad, r.top() + rad), 270.0)];
    for (cc, a0) in corners {
        for i in 0..=seg {
            let a = (a0 + 90.0 * i as f32 / seg as f32).to_radians();
            let q = cc + vec2(a.cos(), a.sin()) * rad;
            m.colored_vertex(q, at(q.y));
        }
    }
    let n = 4 * (seg + 1) as u32;
    for i in 1..=n {
        m.add_triangle(0, i, if i == n { 1 } else { i + 1 });
    }
    p.add(Shape::mesh(m));
}

/// Text at exactly `pos`, a fraction of a pixel included. Text painted the usual way is put on
/// the nearest pixel (for crispness), so text that moves steps a whole pixel at a time, some
/// frames not at all: a scrolling line jitters. This moves it smoothly (its rows as laid out,
/// in the colour given).
pub fn text_exact(p: &egui::Painter, pos: Pos2, galley: &std::sync::Arc<egui::Galley>, color: Color32) {
    #[cfg(test)]
    pics::asked::says(galley.text(), eframe::egui::Rect::NOTHING);
    let [w, h] = p.ctx().fonts(|f| f.font_image_size());
    let norm = vec2(1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32);
    // (The font's texture: the mesh's own by default.)
    let mut m = egui::Mesh::default();
    for row in &galley.rows {
        let rm = &row.visuals.mesh;
        if rm.is_empty() {
            continue;
        }
        let base = m.vertices.len() as u32;
        m.indices.extend(rm.indices.iter().map(|i| i + base));
        let at = pos + row.pos.to_vec2();
        m.vertices.extend(rm.vertices.iter().enumerate().map(|(i, v)| egui::epaint::Vertex {
            pos: at + v.pos.to_vec2(),
            uv: (v.uv.to_vec2() * norm).to_pos2(),
            color: if row.visuals.glyph_vertex_range.contains(&i) || v.color == Color32::PLACEHOLDER { color } else { v.color },
        }));
    }
    p.add(Shape::mesh(m));
}

/// A disc shading from `inner` at the middle to `outer` at the edge.
pub fn radial(p: &egui::Painter, c: Pos2, r: f32, inner: Color32, outer: Color32) {
    if look::off(p, Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r)), 0.0) {
        return;
    }
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, inner);
    let n = 64;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * r, outer);
    }
    for i in 1..=n as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(Shape::mesh(m));
}

/// Light shed about `c`: `col` as far as `from` (each way), then less and less, and gone at `to`. It falls off fast, then slowly, as light does. (Whoever's
/// turn it is, at blackjack and at poker, was lit by five or six circles one on another: rings to be counted.)
pub fn shed(p: &egui::Painter, c: Pos2, from: Vec2, to: Vec2, col: Color32) {
    if look::off(p, Rect::from_center_size(c, 2.0 * to), 0.0) {
        return;
    }
    const N: u32 = 72;
    const FALL: [(f32, f32); 6] = [(0.0, 1.0), (0.16, 0.70), (0.36, 0.40), (0.58, 0.18), (0.80, 0.05), (1.0, 0.0)];
    let mut m = egui::Mesh::default();
    for (n, (far, much)) in FALL.into_iter().enumerate() {
        let half = from + (to - from) * far;
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(c + vec2(x * half.x, y * half.y), col.gamma_multiply(much));
        }
        if n > 0 {
            let (a, b) = ((n as u32 - 1) * N, n as u32 * N);
            for i in 0..N {
                let j = (i + 1) % N;
                m.add_triangle(a + i, b + i, b + j);
                m.add_triangle(a + i, b + j, a + j);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// The same round something round, from its edge (`r` from its middle) to `out` past it.
pub fn shed_round(p: &egui::Painter, c: Pos2, r: f32, out: f32, col: Color32) {
    shed(p, c, Vec2::splat(r), Vec2::splat(r + out), col);
}

/// A ball, `r` across the half, lit from over its left shoulder: `dark` at its edge, `light` where the light is.
pub fn ball(p: &egui::Painter, c: Pos2, r: f32, dark: Color32, light: Color32) {
    if look::off(p, Rect::from_center_size(c, Vec2::splat(2.0 * r)), 1.0) {
        return;
    }
    const N: u32 = 64;
    const RINGS: u32 = 10;
    let soft = look::soft(p);
    let mut m = egui::Mesh::default();
    m.colored_vertex(c + vec2(-0.18, -0.22) * r, mix(dark, light, 0.86));
    // (Out from the light, each ring nearer to being about the ball's own middle; and past its edge, where it's gone.)
    for n in 0..=RINGS + 1 {
        let k = 1.0 - (n.min(RINGS) as f32 / RINGS as f32);
        let far = if n > RINGS { r + soft } else { r * (1.0 - 0.55 * k) - if n == RINGS { soft } else { 0.0 } };
        let colour = if n > RINGS { Color32::TRANSPARENT } else { mix(dark, light, 0.8 * k) };
        for i in 0..N {
            let (y, x) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(c + vec2(-0.18, -0.22) * r * k + vec2(x, y) * far, colour);
        }
        for i in 0..N {
            let j = (i + 1) % N;
            let b = 1 + n * N;
            if n == 0 {
                m.add_triangle(0, b + i, b + j);
            } else {
                m.add_triangle(b - N + i, b + i, b + j);
                m.add_triangle(b - N + i, b + j, b - N + j);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// An oval shading from `inner` to `outer` (a felt).
pub fn oval(p: &egui::Painter, r: Rect, inner: Color32, outer: Color32) {
    let mut m = egui::Mesh::default();
    let c = r.center();
    m.colored_vertex(c, inner);
    let n = 72;
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        m.colored_vertex(c + vec2(a.cos() * r.width() / 2.0, a.sin() * r.height() / 2.0), outer);
    }
    for i in 1..=n as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(Shape::mesh(m));
}

/// What's just happened, in letters: cast in `color`'s own metal and as solid as it is, with light of `glow`'s colour round them (none for a dark one: they've
/// a dark edge as it is). (0.16.32. They were flat, with eight copies of them round them: a win was the plainest thing on a page where every title's of
/// metal.)
pub fn glow_text(p: &egui::Painter, at: Pos2, align: Align2, text: &str, font: egui::FontId, color: Color32, glow: Color32) {
    if font.size < LETTERS {
        // (Too small for a metal to be seen in them.)
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (-1.5, -1.5), (1.5, 1.5), (1.5, -1.5), (-1.5, 1.5)] {
            p.text(at + vec2(dx, dy), align, text, font.clone(), glow);
        }
        p.text(at, align, text, font, color);
        return;
    }
    if color.a() < 3 {
        return;
    }
    let whole = |c: Color32| {
        let v = |x: u8| (x as f32 * 255.0 / c.a().max(1) as f32).min(255.0) as u8;
        Color32::from_rgb(v(c.r()), v(c.g()), v(c.b()))
    };
    let (face, edge) = look::cast_in(whole(color));
    let shine = whole(glow);
    let strong = if glow.a() == 0 || shine.r().max(shine.g()).max(shine.b()) < 90 { 0.0 } else { 0.85 };
    let font = said_font(text, font);
    let mut p = p.clone();
    p.set_opacity(p.opacity() * color.a() as f32 / 255.0);
    look::lettering(&p, at, align, text, font, &face, edge, shine, strong, None);
}

/// The letters `glow_text` says it in, asked for in `font`: the casino's own, for a word or a number; a sentence is as it was.
pub fn said_font(text: &str, font: egui::FontId) -> egui::FontId {
    if font.size >= LETTERS && font == theme::bold_font(font.size) && text.chars().count() <= 26 { theme::display_font("anton", font.size) } else { font }
}

/// The smallest letters that are cast.
const LETTERS: f32 = 17.0;

/// A chip, with its value on it: by itself, `lift` for one that's off the felt.
pub fn flat_chip(p: &egui::Painter, c: Pos2, r: f32, value: u64, lift: bool) {
    chips::one(p, c, r, value, lift);
}

/// What a chip says on it: 1, 5, 25, 100, 500, then 1K, 5K, 25K, 100K, 500K, 1000K, 5000K (as
/// 0.13.28's).
pub fn chip_label(value: u64) -> String {
    if value >= 1_000 && value % 1_000 == 0 {
        format!("{}K", value / 1_000)
    } else {
        chips_text(value)
    }
}

pub fn chip_colors(value: u64) -> (Color32, Color32) {
    match value {
        0..=4 => (Color32::from_rgb(0xee, 0xee, 0xea), Color32::from_rgb(0x2a, 0x6c, 0xe0)),
        5..=24 => (Color32::from_rgb(0xd0, 0x2b, 0x3a), Color32::from_rgb(0xf5, 0xf2, 0xea)),
        25..=99 => (Color32::from_rgb(0x1e, 0x9a, 0x55), Color32::from_rgb(0xf5, 0xf2, 0xea)),
        100..=499 => (Color32::from_rgb(0x24, 0x24, 0x28), Color32::from_rgb(0xf5, 0xf2, 0xea)),
        500..=999 => (Color32::from_rgb(0x7b, 0x3f, 0xc6), Color32::from_rgb(0xf5, 0xf2, 0xea)),
        1000..=4999 => (Color32::from_rgb(0xf0, 0xc0, 0x2e), Color32::from_rgb(0x8a, 0x24, 0x1c)),
        5000..=24_999 => (Color32::from_rgb(0xf0, 0x7a, 0x1e), Color32::from_rgb(0xf5, 0xf2, 0xea)),
        25_000..=99_999 => (Color32::from_rgb(0x2a, 0x6c, 0xe0), Color32::from_rgb(0xff, 0xd7, 0x6a)),
        100_000..=499_999 => (Color32::from_rgb(0xd8, 0x3a, 0x9a), Color32::from_rgb(0xff, 0xd7, 0x6a)),
        500_000..=999_999 => (Color32::from_rgb(0x12, 0x9a, 0x9a), Color32::from_rgb(0xff, 0xd7, 0x6a)),
        1_000_000..=4_999_999 => (Color32::from_rgb(0x16, 0x14, 0x18), Color32::from_rgb(0xf0, 0xc0, 0x2e)),
        _ => (Color32::from_rgb(0xa8, 0x10, 0x1c), Color32::from_rgb(0xf0, 0xc0, 0x2e)),
    }
}

/// Draws something `by` times as big round `at`: its shapes and its letters at a size of their own, then all of it scaled. What pops up or pulses goes through
/// here: letters asked for at another size on every picture are drawn anew each time, and fill the one sheet that all of Pyr's letters are kept on.
pub(crate) fn scaled<R>(p: &egui::Painter, at: Pos2, by: f32, draw: impl FnOnce(&egui::Painter) -> R) -> R {
    let layer = p.layer_id();
    let from = p.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    let out = draw(p);
    if by != 1.0 {
        let how = egui::emath::TSTransform::new(at.to_vec2() * (1.0 - by), by);
        p.ctx().graphics_mut(|g| {
            let them = g.entry(layer);
            them.transform_range(from, them.next_idx(), how);
        });
    }
    out
}

/// How long a round's result stays, called out over the page.
const CALLED: f32 = 2.9;

/// How big a round's result is as it's called out over the page (`area`): its title's letters, and the plate it's on.
fn called_size(p: &egui::Painter, area: Rect, title: &str, sub: &str) -> (f32, egui::Vec2) {
    let size = (area.width() / 26.0).clamp(30.0, 52.0);
    let said = |words: &str, size: f32| p.layout_no_wrap(words.to_string(), theme::bold_font(size), Color32::WHITE).size();
    let (title, sub) = (said(title, size), if sub.is_empty() { egui::Vec2::ZERO } else { said(sub, size * 0.45) + vec2(0.0, 6.0) });
    (size, vec2(title.x.max(sub.x) + size * 1.4, title.y + sub.y + size * 0.6))
}

/// A round's result, called out over the page (`area`), `t` seconds in: it pops up, stays, and fades.
fn called_out(p: &egui::Painter, area: Rect, a: &Announcement, t: f32) {
    let pop = ease_back((t / 0.32).min(1.0));
    let fade = ((CALLED - t) / 0.45).clamp(0.0, 1.0);
    let (title_size, size) = called_size(p, area, &a.title, &a.sub);
    let (w, h, sub) = (size.x, size.y, !a.sub.is_empty());
    let c = pos2(area.left() + area.width() * a.at.0, area.top() + area.height() * a.at.1);
    let r = Rect::from_center_size(c, vec2(w, h));
    scaled(p, c, 0.6 + 0.4 * pop, |p| {
        p.rect_filled(r.translate(vec2(0.0, 6.0)), theme::r(22), Color32::from_black_alpha((110.0 * fade) as u8));
        p.rect_filled(r, theme::r(22), Color32::from_rgba_unmultiplied(0x0c, 0x0a, 0x12, (232.0 * fade) as u8));
        p.rect_stroke(r, theme::r(22), Stroke::new(2.5f32, a.color.gamma_multiply(fade)), StrokeKind::Inside);
        radial(p, c, w * 0.6, a.color.gamma_multiply(0.18 * fade), Color32::TRANSPARENT);
        let ty = if sub { r.top() + h * 0.42 } else { c.y };
        glow_text(p, pos2(c.x, ty), Align2::CENTER_CENTER, &a.title, theme::bold_font(title_size), a.color.gamma_multiply(fade), Color32::from_black_alpha((160.0 * fade) as u8));
        if sub {
            p.text(pos2(c.x, r.bottom() - h * 0.24), Align2::CENTER_CENTER, &a.sub, theme::bold_font(title_size * 0.45), col::TEXT.gamma_multiply(fade));
        }
    });
}

/// The chips a stack of `amount` shows, biggest first (six at most).
fn stack_of(amount: u64) -> Vec<u64> {
    let mut left = amount;
    let mut chips = Vec::new();
    for d in CHIPS.iter().rev() {
        while left >= *d && chips.len() < 6 {
            chips.push(*d);
            left -= d;
        }
    }
    if chips.is_empty() {
        chips.push(1);
    }
    chips
}

/// Chips for an amount, stacked (biggest at the bottom), drawn from above at `c`.
pub fn chip_stack(p: &egui::Painter, c: Pos2, r: f32, amount: u64) {
    if amount == 0 {
        return;
    }
    let them = stack_of(amount);
    chips::stack(p, c, r, &them, chips::STEP, "");
    if them.len() > 1 || amount != them[0] {
        chips_tag(p, c + vec2(0.0, -(them.len() as f32) * r * chips::STEP - r - 9.0), amount);
    }
}

/// How wide the tag is that says so many chips.
fn tag_wide(p: &egui::Painter, amount: u64) -> f32 {
    p.layout_no_wrap(chips_text(amount), theme::bold_font(13.0), col::GOLD2).size().x + 14.0
}

/// What a stack or a pile comes to, on a tag over it.
fn chips_tag(p: &egui::Painter, at: Pos2, amount: u64) {
    let g = p.layout_no_wrap(chips_text(amount), theme::bold_font(13.0), col::GOLD2);
    let tag = Rect::from_center_size(at, vec2(g.size().x + 14.0, 19.0));
    p.rect_filled(tag, CornerRadius::same(9), Color32::from_black_alpha(200));
    p.galley(tag.center() - g.size() / 2.0, g, col::GOLD2);
}

/// Somebody else's chips on a place that's everybody's: the biggest three, small, and no tag on them. (What they come to is said when the place is pointed at. Tags on
/// everybody's lay over the numbers and the words.)
pub(super) fn their_chips(p: &egui::Painter, c: Pos2, r: f32, amount: u64) {
    let mut them = stack_of(amount);
    them.truncate(3);
    chips::stack(p, c, r, &them, chips::STEP, "");
}

/// Whose chips they are, where everybody's are on the same places: a ring in their colour on the cloth, round the foot of the stack (`c` and `r` as the stack's).
pub(super) fn chip_ring(p: &egui::Painter, c: Pos2, r: f32, whose: Color32, mine: bool) {
    let (out, wide) = if mine { (1.18, 0.15) } else { (1.15, 0.12) };
    p.add(egui::epaint::EllipseShape::stroke(c + vec2(0.0, 0.5 * chips::STEP * r), vec2(r, r * 0.84) * out, Stroke::new((wide * r).max(1.5), whose)));
}

/// Where each seat's chips go on a place that's everybody's: mine in the middle (my place stays free till I've some there), the others' round it, each always
/// in the same one of them.
pub(super) fn chips_place(seat: usize, mine: Option<usize>) -> usize {
    match mine {
        Some(m) if m == seat => 0,
        Some(m) => seat + usize::from(seat < m),
        None => seat,
    }
}

/// The most chips of a pile that are drawn (the last put down; the tag says all of them).
pub const PILE_SHOWN: usize = 12;

/// How much higher each chip of a pile sits than the one under it, in chip radii (0.13.26: "the
/// chips in a pile stand a little taller, so a pile reads as a pile"; 0.16.29's chips are as thick
/// as that by themselves).
const PILE_STEP: f32 = chips::STEP;

/// A pile of chips as they were put down (0.13.24's, measured off 0.13.28's screen): the first
/// at the bottom, each chip its own (a stack of 25s stays a stack of 25s), the last twelve drawn
/// when there are more, and what they all come to (`amount`) on a tag, its middle at `tag`, once
/// it isn't on the one chip there is.
pub fn chip_pile(p: &egui::Painter, c: Pos2, r: f32, chips: &[u64], amount: u64, tag: Pos2) {
    self::chips::stack(p, c, r, &chips[chips.len().saturating_sub(PILE_SHOWN)..], PILE_STEP, "");
    if chips != [amount] {
        chips_tag(p, tag, amount);
    }
}

/// The chips an amount is stacked from when nobody piled them: the biggest first.
pub fn chips_for(amount: u64) -> Vec<u64> {
    let mut left = amount;
    let mut chips = Vec::new();
    for d in CHIPS.iter().rev() {
        while left >= *d && chips.len() < 64 {
            chips.push(*d);
            left -= d;
        }
    }
    chips
}

/// Whether the casino's to be opened on `key`, where I've come in for the `login`th time: `None` if it is already; or which server's it was till now, if it was another's.
///
/// Coming in again counts: the server may have been started again since (an update, say), and knows nothing of who has its casino open, and what it told has moved on. A
/// page that stood open all the while went on showing the old jackpots, and heard of nobody's big wins, till I'd been to the lobby.
fn to_open(opened: Option<&(String, u64)>, key: &str, login: u64) -> Option<Option<String>> {
    match opened {
        Some((k, at)) if k == key => (*at != login).then_some(None),
        Some((k, _)) => Some(Some(k.clone())),
        None => Some(None),
    }
}

impl PyrApp {
    /// Opens the casino on a server (its state comes; big wins while it's open), and again each time I've come in there anew.
    pub fn casino_open(&mut self, s: &ServerView) {
        let Some(left) = to_open(self.poker.casino.opened.as_ref(), &s.key, s.logins) else { return };
        if let Some(old) = left {
            self.engine.casino_open(&old, false);
        }
        self.poker.casino.opened = Some((s.key.clone(), s.logins));
        self.engine.casino_open(&s.key, true);
    }

    pub fn casino_close(&mut self) {
        self.bj_table_leave();
        self.craps_table_leave();
        self.bac_table_leave();
        self.rl_table_leave();
        self.dom_table_leave();
        if let Some((old, _)) = self.poker.casino.opened.take() {
            self.engine.casino_open(&old, false);
        }
        self.poker.casino.game = None;
        self.poker.casino.hold = None;
        self.poker.casino.shown_chips = None;
        // (What was still to be heard of a round I've left isn't, an hour later and all at once.)
        self.poker.casino.sounds.clear();
        if self.poker.casino.fullscreen {
            self.poker.casino.fullscreen = false;
        }
    }

    /// Plays any sounds whose time has come (no more than six at once: a frame that comes very
    /// late doesn't pile everything it missed on top of each other; a jackpot's landing is four).
    pub fn casino_sounds(&mut self) {
        let now = Instant::now();
        let due: Vec<_> = self.poker.casino.sounds.iter().filter(|s| s.0 <= now).cloned().collect();
        self.poker.casino.sounds.retain(|s| s.0 > now);
        if self.poker.casino.mute {
            return;
        }
        for (_, cue, pan, vol) in due.into_iter().take(6) {
            self.engine.play_poker(cue, pan, vol);
        }
    }

    /// The games' volume (0.13.4), under a game's speaker or a poker table's Volume: its slider,
    /// Sound off, and what it covers, as 0.13.28 has them. (The slider's heard at once and kept
    /// when let go.)
    pub(crate) fn games_volume_menu(&mut self, resp: &egui::Response) {
        let mute = self.poker.casino.mute;
        let volume = self.poker.casino.games_volume;
        let mut toggled = false;
        let mut set: Option<(f32, bool)> = None;
        menus::under(resp, egui::RectAlign::BOTTOM_START, |ui| {
            menus::title(ui, "Game volume");
            let (r, _) = ui.allocate_at_least(vec2(270.0, 38.0), Sense::hover());
            let (mut k, quiet) = (volume, mute || volume <= 0.0);
            let at = Rect::from_center_size(pos2(r.left() + 21.0, r.center().y), vec2(18.0, 18.0));
            if quiet { crate::icons::speaker_off(ui.painter(), at, col::GOLD) } else { crate::icons::speaker(ui.painter(), at, col::GOLD) }
            let groove = Rect::from_min_max(pos2(r.left() + 54.0, r.center().y - 11.0), pos2(r.right() - 76.0, r.center().y + 11.0));
            let (moved, let_go) = look::slide(ui, groove, "games-volume", &mut k);
            if moved || let_go {
                set = Some((k, let_go));
            }
            ui.painter().text(pos2(r.right() - 11.0, r.center().y), Align2::RIGHT_CENTER, format!("{:.0}%", k * 100.0), theme::bold_font(15.5), if quiet { look::QUIET } else { look::SAID });
            if menus::switch(ui, crate::icons::speaker_off, mute, "Sound off").clicked() {
                toggled = true;
            }
            menus::note(ui, "Every game here, poker too. Pyr's other sounds follow Settings → Sounds.", 270.0);
        });
        if toggled {
            self.poker.casino.mute = !mute;
        }
        // (Set once the frame has let go of the state: setting it now would wait on itself, what
        // froze 0.13.4 when its slider moved.)
        if let Some(set) = set {
            self.poker.casino.games_volume_set = Some(set);
        }
    }

    /// The game that's open is one I was at once I've stayed a little: the lobby has the last ones ready (Carry on).
    fn casino_at(&mut self, game: Game) {
        const STAYED: Duration = Duration::from_secs(20);
        let key = if game == Game::Reels { pyr_poker::casino::reels_key(self.poker.casino.reels.machine) } else { game.id().to_string() };
        match &self.poker.casino.at {
            Some((k, since)) if *k == key => {
                if since.elapsed() > STAYED && self.casino_recent.first() != Some(&key) {
                    let mut all = self.casino_recent.clone();
                    all.retain(|k| *k != key);
                    all.insert(0, key);
                    all.truncate(8);
                    self.casino_recent = all.clone();
                    self.poker.casino.recent_set = Some(all);
                }
            }
            _ => self.poker.casino.at = Some((key, Instant::now())),
        }
    }

    /// A casino game's page: the top bar, then the game.
    pub fn casino_game(&mut self, ui: &mut egui::Ui, s: &ServerView, game: Game) {
        self.casino_open(s);
        self.casino_at(game);
        let c = &s.poker.casino;
        // A request answered (or refused, or given up on).
        if c.answers != self.poker.casino.seen_answers {
            self.poker.casino.seen_answers = c.answers;
            // (Of several pages: an answer to what another asked isn't one to this one's round.)
            if !self.on_its_way(s) {
                self.poker.casino.pending = None;
            }
        }
        if self.poker.casino.pending.is_some_and(|t| t.elapsed() > Duration::from_secs(10)) {
            self.poker.casino.pending = None;
        }
        // A round came back: the game animates it. (Of several pages, the one that asked for it: the others wait for theirs.)
        if c.round_seq != self.poker.casino.seen_round {
            let new = c.round_seq.saturating_sub(self.poker.casino.seen_round) as usize;
            self.poker.casino.seen_round = c.round_seq;
            let round = if self.split.is_on() { c.rounds.iter().rev().take(new).find(|r| self.poker.casino.asked == Some(r.commit)) } else { c.rounds.back() };
            if round.is_some() || !self.split.is_on() {
                self.poker.casino.pending = None;
            }
            if let Some(r) = round.cloned() {
                self.casino_round(&r, game);
            }
        }
        self.play_what_waits(s, game);
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, 0, col::NIGHT);
        let bar = Rect::from_min_size(full.min, vec2(full.width(), size::BAR));
        let area = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        curtain::begin();
        match game {
            Game::Slots => self.slots_page(&mut child, s, area),
            // (A table of seven where the server has them; blackjack alone where it doesn't.)
            Game::Blackjack if s.has(pyr_proto::control::CASINO_012_FEATURE) => self.bj_table_page(&mut child, s, area),
            Game::Blackjack => self.blackjack_page(&mut child, s, area),
            Game::Roulette if s.has(pyr_proto::control::CASINO_013_FEATURE) => self.rl_table_page(&mut child, s, area),
            Game::Roulette => self.roulette_page(&mut child, s, area),
            // (Tables of five where the server has them; alone where it doesn't.)
            Game::Baccarat if s.has(pyr_proto::control::CASINO_012_FEATURE) => self.bac_table_page(&mut child, s, area),
            Game::Baccarat => self.baccarat_page(&mut child, s, area),
            Game::Craps if s.has(pyr_proto::control::CASINO_012_FEATURE) => self.craps_table_page(&mut child, s, area),
            Game::Craps => self.craps_page(&mut child, s, area),
            Game::Dice => self.dice_page(&mut child, s, area),
            Game::Keno => self.keno_page(&mut child, s, area),
            Game::Reels if pyr_poker::casino::show::machine(self.poker.casino.reels.machine).is_some() => self.show_page(&mut child, s, area),
            Game::Reels if s.has(pyr_proto::control::CASINO_013_FEATURE) => self.row_page(&mut child, s, area),
            Game::Reels => self.reels_page(&mut child, s, area),
            Game::Dragon => self.dragon_page(&mut child, s, area),
            Game::Plinko => self.plinko_page(&mut child, s, area),
            Game::Domino => self.dom_table_page(&mut child, s, area),
        }
        curtain::end(ui, area, ("game", game.id(), if game == Game::Reels { self.poker.casino.reels.machine } else { 0 }));
        self.bonfire_keep(s);
        self.casino_top_bar(ui, s, game, bar);
        self.big_win_banner(ui, s, area);
        self.announcement(ui, area);
        self.celebration(ui, area);
        self.info_panel(&ui.ctx().clone(), s, area);
        // (A slot at rest has its own lights and embers to show: it's drawn twice as often as a table.)
        let still = if matches!(game, Game::Slots | Game::Reels | Game::Dragon) { pace::SIXTY } else { pace::PACE };
        let going = self.poker.casino.busy() || !self.poker.casino.sounds.is_empty();
        pace::ask(ui.ctx(), if going { pace::QUICK } else { self.ui.stirred.next(Instant::now(), pace::QUICK, still) });
    }

    /// Hands a finished round to its game's table to animate. The balance shows the bet taken
    /// but not the win until the round settles on the table (each game says when).
    fn casino_round(&mut self, r: &RoundView, page: Game) {
        // (Not Plinko's: 0.13.28's balance goes to what a ball pays as it's dropped.)
        if r.outcome.game() == page && page != Game::Plinko {
            let before_win = r.chips.saturating_sub(r.outcome.paid());
            self.poker.casino.hold = Some((before_win, Instant::now() + Duration::from_secs(40)));
        }
        match r.outcome.game() {
            Game::Slots => self.slots_round(r),
            Game::Blackjack => self.blackjack_round(r),
            Game::Roulette => self.roulette_round(r),
            Game::Baccarat => self.baccarat_round(r),
            Game::Craps => self.craps_round(r),
            Game::Dice => self.dice_round(r),
            Game::Keno => self.keno_round(r),
            Game::Reels if matches!(r.outcome, pyr_poker::casino::Outcome::Show(_)) => self.show_round(r),
            Game::Reels if matches!(r.outcome, pyr_poker::casino::Outcome::Row(_) | pyr_poker::casino::Outcome::Remaster(_)) => self.row_round(r),
            Game::Reels => self.reels_round(r),
            Game::Dragon => self.dragon_round(r),
            Game::Plinko => self.plinko_round(r),
            // (Hands at the tables aren't rounds of their own.)
            Game::Domino => {}
        }
    }

    fn casino_top_bar(&mut self, ui: &mut egui::Ui, s: &ServerView, game: Game, bar: Rect) {
        let p = ui.painter().clone();
        look::top_bar(&p, bar);
        let back = Rect::from_min_size(bar.left_top() + vec2(12.0, 9.0), vec2(106.0, 38.0));
        if look::dark_button(ui, back, "back", "‹ Casino", 16.0).clicked() {
            self.poker.casino.game = None;
            self.poker.casino.hold = None;
            self.poker.casino.soon = None;
            self.poker.casino.stops();
            self.poker.to_the_games();
            self.bj_table_leave();
            self.craps_table_leave();
            self.bac_table_leave();
            self.rl_table_leave();
            self.dom_table_leave();
        }
        let c = &s.poker.casino;
        // (0.16.29) What there's room for between the way back and what's always there (the five buttons at the right, and my chips): on a narrow bar the
        // embers go first, then the words of what's been checked, then those of the invitation, then the game's name. They were painted over the way back.
        let streaming = self.streamer_mode();
        let (letters, ph) = if streaming { (24.0, 44.0) } else { (19.0, 40.0) };
        let held = self.poker.casino.hold.map_or(0, |h| h.0);
        let mine = 56.0 + chips_text(held.max(chips_now(s))).len() as f32 * letters * 0.57;
        let table = self.casino_invite_table(s, game);
        let problems = !c.problems.is_empty();
        let checked = if problems { format!("⚠ {} round{} didn't check out", c.problems.len(), if c.problems.len() == 1 { "" } else { "s" }) } else { format!("✓ {} checked", chips_text(c.checked)) };
        let checked = p.layout_no_wrap(checked, theme::bold_font(14.5), if problems { col::LOSE } else { col::WIN });
        // (Whether there's room for it goes by the widest digits there are: with "4" in it it didn't fit and with "5" it did, and my chips went to and fro with it.)
        let steady = ['0', '4'].map(|d| p.layout_no_wrap(checked.text().chars().map(|c| if c.is_ascii_digit() { d } else { c }).collect(), theme::bold_font(14.5), col::WIN).size().x).into_iter().fold(checked.size().x, f32::max);
        // (A Reel Row machine is its own name and line.)
        let (name, pitch) = match game {
            Game::Reels if let Some(m) = pyr_poker::casino::show::machine(self.poker.casino.reels.machine) => (m.name.to_string(), format!("{} Up to {}× your bet.", m.pitch, chips_text(m.most))),
            Game::Reels if s.has(pyr_proto::control::CASINO_013_FEATURE) => {
                let m = self.poker.casino.reels.machine;
                let th = reel_themes::theme(m);
                (th.name.to_string(), format!("{} 243 ways, and the {}. Reel Row by Chimbita.", th.tagline, pyr_poker::casino::reelrow::GAMES[(m as usize).min(11)].0))
            }
            Game::Reels => {
                let th = reel_themes::theme(self.poker.casino.reels.machine);
                (th.name.to_string(), format!("{} 243 ways, and {}. Reel Row by Chimbita.", th.tagline, th.bonus))
            }
            _ => (game.name().to_string(), game.pitch().to_string()),
        };
        let name = name.to_uppercase();
        let name_font = || theme::display_font("anton", 20.0);
        let name_w = p.layout_no_wrap(name.clone(), name_font(), col::GOLD2).size().x;
        let embers = s.poker.bonfire.as_ref().map_or(0.0, |(v, _)| p.layout_no_wrap(chips_text(v.my_embers), theme::bold_font(13.0), col::GOLD2).size().x + 54.0);
        let splits = self.can_split();
        let fits = bar_fits(bar.width(), mine, 5 + usize::from(splits), Extras { name: name_w, invite: table.is_some(), checked: steady, embers });
        let mut x = bar.right() - 12.0;
        let mut button = |ui: &mut egui::Ui, w: f32, on: bool, tip: &str| -> (egui::Response, Rect, Color32) {
            let r = Rect::from_min_size(pos2(x - w, bar.top() + 9.0), vec2(w, 38.0));
            x -= w + 8.0;
            let (resp, ink) = look::icon_button(ui, r, ("casino-bar", tip), on, tip);
            (resp, r, ink)
        };
        // Fullscreen, streamer mode, sound, keys (as 0.13.28 has them, from the right).
        let fs = self.poker.casino.fullscreen;
        let (resp, r, ink) = button(ui, 40.0, fs, if fs { "Leave fullscreen (Esc)" } else { "Fullscreen: just the casino, the whole screen (F11)" });
        crate::icons::fullscreen(&p, r.shrink(11.0), ink, fs);
        if resp.clicked() {
            self.poker.casino.fullscreen = !fs;
        }
        let streamer = self.streamer_mode();
        let (resp, r, ink) = button(ui, 40.0, streamer, if streamer { "Streamer mode is on: your cards at poker stay face down until you peek, invite links are hidden, and the game is laid out for a stream. Click for its layout." } else { "Streamer mode, for when you're live: click to set it up" });
        crate::icons::eye(&p, r.shrink(10.5), ink);
        if resp.clicked() {
            self.poker.casino.stream_menu = if self.poker.casino.stream_menu.is_some() { None } else { Some(r) };
        }
        // The games' volume (0.13.4): its slider and Sound off, under the speaker.
        let mute = self.poker.casino.mute;
        let (resp, r, ink) = button(ui, 40.0, false, if mute { "Sound off: click for the volume" } else { "Volume" });
        if mute {
            crate::icons::speaker_off(&p, r.shrink(10.0), ink);
        } else {
            crate::icons::speaker(&p, r.shrink(10.0), ink);
        }
        self.games_volume_menu(&resp);
        let keys_open = matches!(self.ui.dialog, Some(crate::app::Dialog::CasinoKeys(_)));
        let (resp, r, ink) = button(ui, 40.0, keys_open, "Keys: this game's (and every game's), set as you like");
        menubar::top_bar_keyboard_icon(&p, r.center(), ink);
        if resp.clicked() {
            self.ui.dialog = Some(crate::app::Dialog::CasinoKeys(keys::KeysWindow::new(Some(keys::Section::of(game)))));
        }
        let sized = self.poker.casino.size_menu;
        let (resp, r, ink) = button(ui, 40.0, sized, "Bigger or smaller: everything in the casino");
        size::letters(&p, r, ink);
        if resp.clicked() {
            self.poker.casino.size_menu = !sized;
        }
        self.size_menu(ui.ctx(), r);
        if splits {
            let open = self.poker.casino.split_menu;
            let (resp, r, ink) = button(ui, 40.0, open || self.split.is_on(), "Two or four games at once");
            split::panes(&p, r.shrink2(vec2(10.0, 11.0)), 4, false, ink);
            if resp.clicked() {
                self.poker.casino.split_menu = !open;
            }
            self.split_menu(ui.ctx(), r);
        }
        // How many rounds this Pyr checked.
        let words = "Every round is played from the house's secret seed and one from your Pyr. Afterwards the house shows its seed, and your Pyr plays the round again to be sure. Click to see how.";
        let tip = if fits.checked { words.to_string() } else { format!("{}. {words}", checked.text().trim_start_matches(['✓', '⚠', ' '])) };
        let (resp, r, _) = button(ui, if fits.checked { 26.0 + checked.size().x } else { 40.0 }, false, &tip);
        if fits.checked {
            p.galley(r.center() - checked.size() / 2.0, checked, col::WIN);
        } else if problems {
            crate::icons::alert(&p, r.shrink(11.0), col::LOSE);
        } else {
            crate::icons::tick(&p, r.shrink(11.0), col::WIN);
        }
        if resp.clicked() {
            self.poker.casino.fairness_open = true;
        }
        // At a table: invite someone to it (0.13.6).
        if let Some(table) = table {
            let (resp, r, ink) = button(ui, if fits.invite { 98.0 } else { 40.0 }, false, "Invite someone here to this table");
            if fits.invite {
                p.text(r.center(), Align2::CENTER_CENTER, "+ Invite", theme::bold_font(15.0), ink);
            } else {
                crate::icons::add_person(&p, r.shrink(10.0), ink);
            }
            self.invite_list(&resp, s, table);
        }
        // My chips: a bet comes off at once; a win goes on as the round settles, counting up.
        let real = chips_now(s);
        let now = Instant::now();
        // (What a level or a mission pays is in my chips as the round comes. It goes on them as it's told of, a level's once its moment is over: it gave
        // the level away while the dice were still going, and then came on a roll that had lost.)
        let (untold, later) = self.not_told(s);
        let elsewhere = self.held_elsewhere(untold);
        let cu = &mut self.poker.casino;
        let held = cu.hold.filter(|h| now < h.1).map(|h| without_its_win(h.0, played_alone(game), untold));
        if held.is_none() {
            cu.hold = None;
        }
        // (Nor is what's been won on a page beside this one, till it's been seen there.)
        // (And never more than there is: lost on another page since, it's gone here too.)
        let elsewhere = elsewhere.map(|h| h.min(real.saturating_sub(untold)));
        let target = to_show(real, held.into_iter().chain(elsewhere).min(), untold, later);
        if target > cu.last_target && cu.shown_chips.is_some() {
            cu.gain = Some((target - cu.last_target, now));
        }
        cu.last_target = target;
        let shown = match cu.shown_chips {
            Some(v) if (target as f64) > v => {
                // (Up by a fraction each frame, at least a little, so a win counts up quickly.)
                let step = ((target as f64 - v) * 0.11).max(1.0);
                (v + step).min(target as f64)
            }
            _ => target as f64,
        };
        cu.shown_chips = Some(shown);
        // (Millions as "12.3M" where there's no room for all of it.)
        let said = |n: u64| if fits.short { crate::poker::cards::chips_short(n) } else { chips_text(n) };
        let t = said(shown.round() as u64);
        // (Bigger in streamer mode: the bankroll is what a stream's viewers watch.)
        let w = 56.0 + said(target.max(real)).len() as f32 * letters * 0.57;
        let r = Rect::from_min_size(pos2(x - w, bar.center().y - ph / 2.0), vec2(w, ph));
        let counting = (shown.round() as u64) < target;
        look::fill(&p, r, ph / 2.0, 1, |_, y| mix(Color32::from_rgb(10, 6, 7), Color32::from_rgb(32, 21, 19), y));
        look::gold_rim(&p, r, ph / 2.0, 1.25, if counting { 1.0 } else { 0.15 });
        flat_chip(&p, r.left_center() + vec2(22.0, -1.0), 13.0, 1_000, false);
        p.text(r.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, t, theme::bold_font(letters), if counting { col::WIN } else { col::GOLD2 });
        let bal = r;
        // Streamer mode: how the session's going, since streamer mode came on (chips up or
        // down), beside the balance.
        let settled = target;
        let cu = &mut self.poker.casino;
        if !streaming {
            cu.session_start = None;
        } else if cu.session_start.is_none() && cu.hold.is_none() {
            cu.session_start = Some(settled);
        }
        let r = match cu.session_start {
            Some(start) if streaming => {
                let d = settled as i64 - start as i64;
                let text = format!("SESSION {}{}", if d > 0 { "+" } else if d < 0 { "−" } else { "" }, chips_text(d.unsigned_abs()));
                let sw = 30.0 + text.chars().count() as f32 * 9.0;
                let sr = Rect::from_min_size(pos2(r.left() - 10.0 - sw, bar.center().y - 17.0), vec2(sw, 34.0));
                if sr.left() < back.right() + 10.0 {
                    // (No room for it on so narrow a bar.)
                    r
                } else {
                    let color = if d > 0 { col::WIN } else if d < 0 { col::LOSE } else { col::MUTED };
                    p.rect_filled(sr, theme::r(17), Color32::from_black_alpha(140));
                    p.rect_stroke(sr, theme::r(17), Stroke::new(1.0f32, color.gamma_multiply(0.6)), StrokeKind::Inside);
                    p.text(sr.center(), Align2::CENTER_CENTER, text, theme::bold_font(15.0), color);
                    Rect::from_min_max(sr.min, r.max)
                }
            }
            _ => r,
        };
        // My embers on the Bonfire, beside the balance.
        let r = if fits.embers {
            let left = self.bonfire_pill(&p, s, r.left() - 8.0, bar.center().y);
            Rect::from_min_max(pos2(left, r.top()), r.max)
        } else {
            r
        };
        // The game's name and what it is, in the room left of the balance.
        // (As much of what it is as there's room for; none of it, and the name by itself, where that'd be a word or two.)
        let x = back.right() + 16.0;
        let room = r.left() - 14.0 - x;
        let about = room > 220.0;
        if room >= name_w {
            look::metal(&p, pos2(x, bar.center().y - if about { 9.0 } else { 0.0 }), Align2::LEFT_CENTER, &name, name_font(), &look::GOLD, 0.35, None);
        }
        if about {
            let g = lobby::whole(&p, &lobby::clauses(&pitch), theme::font(14.0), col::MUTED, room, 1);
            p.galley(pos2(x, bar.center().y + 13.0 - g.size().y / 2.0), g, col::MUTED);
        }
        // The gain, floating up off the balance.
        if let Some((g, since)) = self.poker.casino.gain {
            let k = since.elapsed().as_secs_f32() / 1.8;
            if k >= 1.0 {
                self.poker.casino.gain = None;
            } else {
                let a = (1.0 - k).powf(0.6) * (k / 0.08).min(1.0);
                let text = format!("+{}", chips_text(g));
                let at = pos2(bal.center().x, bal.bottom() + 18.0 + ease_out(k) * 22.0);
                let pill = Rect::from_center_size(at, vec2(24.0 + text.len() as f32 * 9.0, 26.0));
                p.rect_filled(pill, theme::r(13), Color32::from_rgba_unmultiplied(0x0c, 0x1a, 0x10, (230.0 * a) as u8));
                p.rect_stroke(pill, theme::r(13), Stroke::new(1.0f32, col::WIN.gamma_multiply(0.7 * a)), StrokeKind::Inside);
                p.text(pill.center(), Align2::CENTER_CENTER, text, theme::bold_font(15.0), col::WIN.gamma_multiply(a));
            }
        }
        // F11. (Esc leaves it too, once it's shut whatever else it shuts: see `casino_stage`.)
        if ui.ctx().input(|i| i.key_pressed(egui::Key::F11)) {
            self.poker.casino.fullscreen = !self.poker.casino.fullscreen;
        }
    }

    /// A game's rack of chips and its bet in words, in the room its controls leave left of
    /// their buttons (`right`: the leftmost button's edge, less its gap). As 0.13.28 lays it out:
    /// each chip has a cell 52 wide at most (22 a side and 8 between), narrower to fit the room;
    /// the words go beside the chips while the cells can still be 33 wide, else under them, both a
    /// little smaller; and a chip is never under 10 a side. Where even that doesn't fit
    /// (0.13.28's chips ran under the buttons then), the rack and the words sit on a tray of
    /// their own over the controls' left end: never one over the other. Returns where the words
    /// went.
    pub fn rack_and_bet(&mut self, ui: &mut egui::Ui, bar: Rect, right: f32, max_chip: u64, text: String, color: Color32) -> Rect {
        self.rack_and_bet_from(ui, bar, right, (1, max_chip), text, color)
    }

    /// The same with the rack's chips from `range.0` to `range.1` (a table's, see `table_chips`).
    pub fn rack_and_bet_from(&mut self, ui: &mut egui::Ui, bar: Rect, right: f32, range: (u64, u64), text: String, color: Color32) -> Rect {
        let at = pos2(bar.left() + 16.0, bar.center().y - 26.0);
        let room = right - 10.0 - at.x;
        let n = chips_in(range) as f32;
        let galley = ui.painter().layout_no_wrap(text.clone(), theme::bold_font(16.0), color);
        let words = galley.size().x;
        let below = ui.painter().layout_no_wrap(text, theme::bold_font(BELOW), color);
        match rack_in(room, n, words, below.size()) {
            Rack::Beside(cell) => {
                self.chip_rack(ui, at, range, cell);
                let r = Rect::from_min_size(pos2(right - 10.0 - words, bar.center().y - galley.size().y / 2.0), galley.size());
                ui.painter().galley(r.min, galley, color);
                return r;
            }
            // (0.16.29: how much I was betting was said nowhere, here.)
            Rack::Over(cell, up, down) => {
                self.chip_rack(ui, at - vec2(0.0, up), range, cell);
                let r = Rect::from_min_size(pos2(at.x, bar.center().y + down), below.size());
                ui.painter().galley(r.min, below, color);
                return r;
            }
            Rack::Apart => {}
        }
        // The tray: the chips full size, the words beside them.
        let tray = Rect::from_min_size(pos2(bar.left(), bar.top() - 8.0 - 60.0), vec2(16.0 + n * CELL - 8.0 + 18.0 + words + 16.0, 60.0));
        ui.painter().rect_filled(tray, theme::r(18), Color32::from_black_alpha(170));
        let at = pos2(tray.left() + 16.0, tray.center().y - 22.0);
        self.chip_rack(ui, at, range, CELL);
        let r = Rect::from_min_size(pos2(tray.right() - 16.0 - words, tray.center().y - galley.size().y / 2.0), galley.size());
        ui.painter().galley(r.min, galley, color);
        r
    }

    /// The rack of chips to bet with (those from `range.0` to `range.1`), from `at` (its top
    /// left), each chip in a cell `cell` wide (a chip 22/52 of it a side, centered 22 below
    /// `at`). The chip picked is one of them (the nearest).
    pub fn chip_rack(&mut self, ui: &mut egui::Ui, at: Pos2, range: (u64, u64), cell: f32) {
        self.chip_rows(ui, at, range, cell, CHIPS.len());
    }

    /// The same in rows, `across` chips to each.
    pub fn chip_rows(&mut self, ui: &mut egui::Ui, at: Pos2, range: (u64, u64), cell: f32, across: usize) {
        self.poker.casino.chip = self.poker.casino.chip.clamp(range.0, range.1);
        // A smaller or a bigger chip by its key (Left and Right unless changed).
        let step = if keys::pressed(ui.ctx(), keys::Move::ChipSmaller) {
            -1
        } else if keys::pressed(ui.ctx(), keys::Move::ChipBigger) {
            1
        } else {
            0
        };
        if step != 0 {
            self.poker.casino.chip = next_chip(self.poker.casino.chip, range, step);
        }
        let r = cell * 22.0 / CELL;
        for (i, v) in CHIPS.into_iter().filter(|v| (range.0..=range.1).contains(v)).enumerate() {
            let c = pos2(at.x + (i % across) as f32 * cell + r, at.y + 22.0 + (i / across) as f32 * cell);
            let hit = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
            let resp = ui.interact(hit, ui.id().with(("chip", v)), Sense::click());
            let on = self.poker.casino.chip == v;
            let lift = if on { -5.0 } else if resp.hovered() { -3.0 } else { 0.0 };
            if on {
                // (Light round it. It was a disc behind it, one flat colour, the green of an olive on the tray's dark.)
                shed_round(ui.painter(), c + vec2(0.0, lift), r, (0.5 * r).min(cell - 2.0 * r), col::GOLD.gamma_multiply(0.75));
            }
            flat_chip(ui.painter(), c + vec2(0.0, lift), r, v, true);
            if on {
                look::ring(ui.painter(), c + vec2(0.0, lift), r + 2.25, 2.25, col::GOLD);
            }
            if resp.on_hover_text(format!("Bet {} at a click (right-click a bet to take chips off)", chips_text(v))).clicked() {
                self.poker.casino.chip = v;
            }
        }
    }

    /// A big win over the table: its name, the chips counting up, coins falling.
    fn celebration(&mut self, ui: &mut egui::Ui, area: Rect) {
        bigwin::warm(ui.ctx(), area);
        let now = Instant::now();
        // The next one's moment: it takes the place of the one showing.
        if self.poker.casino.celebration_next.as_ref().is_some_and(|n| now >= n.since) {
            self.poker.casino.celebration = self.poker.casino.celebration_next.take();
        }
        let Some(cel) = &self.poker.casino.celebration else { return };
        if now < cel.since {
            return;
        }
        if cel.closing.is_some_and(|k| (now - k).as_secs_f32() >= bigwin::FADE) {
            self.poker.casino.celebration = None;
            return;
        }
        let t = (now - cel.since).as_secs_f32();
        // A click while it counts jumps to the total; once it's there, carries on.
        let resp = ui.interact(area, ui.id().with("celebration"), Sense::click());
        let (end, life) = cel.plan.times(cel.skipped.map(|k| (k - cel.since).as_secs_f32()));
        if t > life || (resp.clicked() && t >= end) {
            self.poker.casino.celebration = None;
            return;
        }
        if resp.clicked() && cel.skipped.is_none() {
            self.poker.casino.celebration.as_mut().unwrap().skipped = Some(now);
            return;
        }
        let cel = self.poker.casino.celebration.as_ref().unwrap();
        // Its sounds, each as its moment comes (a click that jumps to the total stops the ticks
        // and brings the landing's). A frame that comes late plays the latest tick only, and
        // every hit.
        let mut due: Vec<(f32, Cue, f32, bool)> = cel.plan.sounds(cel.skipped.map(|k| (k - cel.since).as_secs_f32()), cel.slot).into_iter().filter(|s| s.0 > cel.heard && s.0 <= t).collect();
        if let Some(last_tick) = due.iter().rposition(|s| s.3) {
            let mut i = 0;
            due.retain(|s| {
                i += 1;
                !s.3 || i - 1 == last_tick
            });
        }
        let p = ui.painter().clone();
        let time = ui.ctx().input(|i| i.time) as f32;
        let closing = cel.closing.is_some();
        bigwin::draw(&p, ui.ctx(), area, cel, t, time);
        self.poker.casino.celebration.as_mut().unwrap().heard = t;
        if !self.poker.casino.mute && !closing {
            for (_, cue, vol, tick) in due {
                if tick {
                    self.engine.play_poker_tick(cue, 0.0, vol);
                } else {
                    self.engine.play_poker(cue, 0.0, vol);
                }
            }
        }
        ui.ctx().request_repaint();
    }

    /// A round's result, called out big (see `CasinoUi::announce`): it pops up, stays a
    /// couple of seconds, and fades. A big win's celebration takes its place.
    fn announcement(&mut self, ui: &mut egui::Ui, area: Rect) {
        let Some(a) = &self.poker.casino.announcement else { return };
        let now = Instant::now();
        if now < a.since {
            return;
        }
        let t = (now - a.since).as_secs_f32();
        let celebrating = self.poker.casino.celebration.as_ref().is_some_and(|c| now >= c.since);
        if t > CALLED || celebrating {
            self.poker.casino.announcement = None;
            return;
        }
        called_out(ui.painter(), area, a, t);
    }

    /// How the rounds are checked, and any that didn't check out: on whichever of the casino's pages I ask from. (0.16.29: it was
    /// drawn in the games alone, so Fairness in the bar did nothing on the pages that have the bar.)
    pub(crate) fn fairness_window(&mut self, ctx: &egui::Context, s: &ServerView) {
        if !self.poker.casino.fairness_open {
            return;
        }
        let mut open = true;
        let c = &s.poker.casino;
        look::win(ctx, "every-round", "Every round, checked", 580.0, &mut open, |w| w.default_pos(look::page(ctx).center() - vec2(314.0, 260.0)), |ui| {
            ui.label(RichText::new("Pyr Casino can't choose how a round comes out, and neither can you.").strong().size(15.0));
            ui.add_space(6.0);
            for line in [
                "1. Before each round the house picks a secret seed and shows you only its fingerprint (a SHA-256 hash).",
                "2. Your Pyr makes a seed of its own and sends it with your bet. The house can't know it in advance.",
                "3. The reels, cards, ball, dice or numbers come from both seeds together and the round's number.",
                "4. After the round the house shows its seed. Your Pyr checks it matches the fingerprint, then plays the whole round again itself, to be sure every reel, card, ball and die came out exactly as the house said.",
            ] {
                ui.label(RichText::new(line).size(14.5));
            }
            ui.add_space(8.0);
            ui.label(RichText::new(format!("This Pyr has checked {} round{} on {} so far.", chips_text(c.checked), if c.checked == 1 { "" } else { "s" }, s.name)).color(col::WIN).strong());
            for pr in &c.problems {
                ui.label(RichText::new(format!("⚠ {pr}")).color(col::LOSE));
            }
            if let Some(r) = c.rounds.back() {
                ui.add_space(8.0);
                ui.collapsing("The last round's seeds", |ui| {
                    let hex = |b: &[u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
                    ui.label(RichText::new(format!("Round {} ({})", r.nonce, r.outcome.game().name())).strong());
                    ui.label(RichText::new(format!("Fingerprint shown first: {}", hex(&r.commit))).monospace().size(11.0));
                    ui.label(RichText::new(format!("House seed shown after: {}", hex(&r.server_seed))).monospace().size(11.0));
                    ui.label(RichText::new(format!("Your Pyr's seed: {}", hex(&r.client_seed))).monospace().size(11.0));
                    ui.label(RichText::new("The round's seed is SHA-256 of \"pyr-casino round v1\", the house seed, your seed, the game's id and the round's number; its random numbers are SHA-256 in counter mode, each draw by rejection sampling so every result is equally likely.").size(11.5).color(look::FAINT));
                });
            }
            ui.add_space(6.0);
            ui.label(RichText::new(house_keeps()).size(14.0).color(look::QUIET));
        });
        if !open {
            self.poker.casino.fairness_open = false;
        }
    }

    /// Streamer mode: on only when I turn it on.
    pub fn streamer_mode(&self) -> bool {
        self.ui.streamer_mode
    }

    pub fn set_streamer_mode(&mut self, on: bool) {
        self.ui.streamer_set = Some(on);
        self.ui.streamer_mode = on;
    }

    /// Pyr Casino fullscreen: only the casino, on the whole screen (Esc or the button leaves).
    /// Or streamer mode's stage: only the game, in Pyr's window (see `staged`).
    pub fn casino_fullscreen_ui(&mut self, ctx: &egui::Context, st: &pyr_engine::state::AppState, acts: &mut Vec<crate::app::Act>) -> bool {
        if !self.at_a_game() {
            self.poker.casino.stage_off = false;
        }
        let server = self.poker.open.clone().and_then(|k| st.server(&k).cloned());
        if self.poker.casino.fullscreen && server.is_none() {
            self.poker.casino.fullscreen = false;
        }
        let fullscreen = self.poker.casino.fullscreen;
        if fullscreen != self.poker.casino.fullscreen_on {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
            self.poker.casino.fullscreen_on = fullscreen;
        }
        let staged = self.staged();
        if !(fullscreen || staged) || server.is_none() {
            return false;
        }
        let server = server.expect("checked");
        // (Esc shuts a dialog of Pyr's, or a menu, first; and what's open on the page has had it by the time that's drawn.)
        let first = self.ui.dialog.is_some() || ctx.memory(|m| m.top_modal_layer()).is_some() || egui::Popup::is_any_open(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(col::NIGHT)).show(ctx, |ui| self.casino_page(ui, st, &server, acts));
        if !first && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if self.poker.casino.fullscreen {
                self.poker.casino.fullscreen = false;
            } else if staged {
                self.poker.casino.stage_off = true;
            }
        }
        true
    }

    /// Streamer mode's stage: while a casino game or a poker table is open, it fills Pyr's
    /// window, Pyr's server and channel lists put away (a window capture shows the game, and
    /// nothing of which servers and channels are mine). Esc brings them back until the game's
    /// left.
    pub fn staged(&self) -> bool {
        self.streamer_mode() && self.ui.stream_stage && !self.poker.casino.stage_off && self.poker.open.is_some() && self.at_a_game()
    }

    /// Whether there's a game or a poker table open, on any of the casino's pages. (By the one the pointer was on alone, the stage came and went with it.)
    fn at_a_game(&self) -> bool {
        let at = |p: &crate::poker::PokerUi| p.casino.game.is_some() || p.table.is_some();
        at(&self.poker) || self.elsewhere(at)
    }

    /// At a casino game or a poker table in streamer mode: room kept clear down one side for a
    /// camera and overlays (a full-height column, the stream's own background), and the rest for
    /// the game, which lays itself out in it.
    pub fn stream_split(&self, full: Rect) -> (Rect, Option<Rect>) {
        // (Nor on one of several pages: there's no room to keep on any of them.)
        if !self.streamer_mode() || self.split.is_on() {
            return (full, None);
        }
        let w = (full.width() * 0.25).clamp(260.0, 520.0);
        if full.width() - w < 700.0 {
            return (full, None);
        }
        match self.ui.stream_room.as_str() {
            "left" => (Rect::from_min_max(pos2(full.left() + w, full.top()), full.max), Some(Rect::from_min_max(full.min, pos2(full.left() + w, full.bottom())))),
            "right" => (Rect::from_min_max(full.min, pos2(full.right() - w, full.bottom())), Some(Rect::from_min_max(pos2(full.right() - w, full.top()), full.max))),
            _ => (full, None),
        }
    }

    /// The room kept clear: plain (it's under the stream's overlays), saying what it is only
    /// while the streaming menu's open (never on the stream by itself).
    pub fn stream_room_ui(&mut self, ui: &mut egui::Ui, room: Rect) {
        let p = ui.painter();
        p.rect_filled(room, 0, Color32::from_rgb(0x08, 0x07, 0x0b));
        let edge = if room.left() <= ui.max_rect().left() + 1.0 { room.right() } else { room.left() };
        p.line_segment([pos2(edge, room.top()), pos2(edge, room.bottom())], Stroke::new(1.0f32, col::GOLD_DARK.gamma_multiply(0.5)));
        if self.poker.casino.stream_menu.is_some() {
            p.text(room.center(), Align2::CENTER_CENTER, "Kept clear for your camera\nand overlays (streamer mode)", theme::font(13.0), col::MUTED);
        }
    }

    /// The stream layout's menu, under the button that opened it.
    pub fn stream_menu_ui(&mut self, ctx: &egui::Context, acts: &mut Vec<crate::app::Act>) {
        let Some(anchor) = self.poker.casino.stream_menu else { return };
        let streamer = self.streamer_mode();
        let (room, stage) = (self.ui.stream_room.clone(), self.ui.stream_stage);
        let area = egui::Area::new(egui::Id::new("stream-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(anchor.right() - 340.0, anchor.bottom() + 8.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).fill(Color32::from_rgb(0x16, 0x12, 0x1e)).stroke(Stroke::new(1.0f32, col::GOLD_DARK)).inner_margin(14.0).show(ui, |ui| {
                    ui.set_width(312.0);
                    ui.label(RichText::new("Streaming").font(theme::bold_font(16.0)).color(col::GOLD2));
                    ui.add_space(6.0);
                    let mut on = streamer;
                    if ui.checkbox(&mut on, RichText::new("Streamer mode").strong()).changed() {
                        self.set_streamer_mode(on);
                    }
                    ui.label(RichText::new("Your cards at poker stay face down until you peek, invite links are hidden, and games are laid out for a stream. It's on only when you turn it on.").size(12.0).color(col::MUTED));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(on, |ui| {
                        let mut st = stage;
                        if ui.checkbox(&mut st, "Just the game in Pyr's window").changed() {
                            acts.push(crate::app::Act::StreamLayout { room: None, stage: Some(st) });
                        }
                        ui.label(RichText::new("While you play, Pyr's server and channel lists are put away: a window capture shows the game, and nothing of your servers. Esc brings them back.").size(12.0).color(col::MUTED));
                        ui.add_space(8.0);
                        ui.label(RichText::new("Room for your camera and overlays").strong());
                        ui.horizontal(|ui| {
                            for (key, name) in [("", "None"), ("left", "Left side"), ("right", "Right side")] {
                                if ui.selectable_label(room == key, name).clicked() && room != key {
                                    acts.push(crate::app::Act::StreamLayout { room: Some(key.to_string()), stage: None });
                                }
                            }
                        });
                        ui.label(RichText::new("A quarter of the window, top to bottom, kept clear: the game fits itself into the rest.").size(12.0).color(col::MUTED));
                    });
                });
            });
        // Closed by a click anywhere else.
        let clicked_away = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !anchor.contains(p));
        if clicked_away || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.poker.casino.stream_menu = None;
        }
    }
}

/// What the house keeps over time, game by game, out of the rules' own numbers. (0.16.29: it said 5.5% of the slots, as it was before they paid back 99%.)
fn house_keeps() -> String {
    let of = |g: Game| format!("{:.2}", g.house_edge_bp() as f32 / 100.0).trim_end_matches('0').trim_end_matches('.').to_string() + "%";
    format!(
        "What the house keeps over time: {} at the slots, dice and Plinko, about {} at blackjack played well, {} at roulette, {} at baccarat on Banker, {} at craps on the pass line (and nothing on the odds), about {} at keno, and {} of the pot at Dominó.",
        of(Game::Slots),
        of(Game::Blackjack),
        of(Game::Roulette),
        of(Game::Baccarat),
        of(Game::Craps),
        of(Game::Keno),
        of(Game::Domino)
    )
}

/// What's on a game's bar besides the way back, the five buttons and my chips: see `casino_top_bar`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct BarFits {
    embers: bool,
    /// The words of what's been checked, and of inviting somebody (not their pictures alone).
    checked: bool,
    invite: bool,
    /// My chips, as "12.3M".
    short: bool,
}

/// How wide each of those is: the game's name, the words of what's been checked, my embers with the room round them; and whether there's a table to
/// invite somebody to.
#[derive(Clone, Copy)]
struct Extras {
    name: f32,
    invite: bool,
    checked: f32,
    embers: f32,
}

/// For a bar `width` wide, with `mine` for my chips and so many `buttons` at its end.
fn bar_fits(width: f32, mine: f32, buttons: usize, x: Extras) -> BarFits {
    // (The way back, 12 in and 106 wide; from the other end the buttons, 40 wide and 8 apart; a little room between; and the pictures alone of the two.)
    let room = width - 118.0 - 12.0 - 12.0 - buttons as f32 * 48.0 - mine - 48.0 - if x.invite { 48.0 } else { 0.0 };
    let short = room < 0.0;
    // Each in turn, as long as they fit.
    let mut left = room;
    let mut take = |w: f32| {
        let ok = left >= w;
        left = if ok { left - w } else { -1.0 };
        ok
    };
    let _name = take(x.name + 30.0);
    let invite = take(if x.invite { 58.0 } else { 0.0 });
    let checked = take(x.checked - 14.0);
    BarFits { invite, checked, embers: take(x.embers), short }
}

#[cfg(test)]
mod open_tests {
    use super::*;

    /// What the casino's like is asked for once on a server, when it's another server's, and each time I've come in there anew: a machine's page that stood open while its server
    /// was started again went on showing the jackpots as they'd been.
    #[test]
    fn its_asked_for_again_when_ive_come_in_anew() {
        let at = |key: &str, login| (key.to_string(), login);
        assert_eq!(to_open(None, "one", 1), Some(None));
        assert_eq!(to_open(Some(&at("one", 1)), "one", 1), None);
        assert_eq!(to_open(Some(&at("one", 1)), "one", 2), Some(None));
        assert_eq!(to_open(Some(&at("one", 1)), "another", 1), Some(Some("one".into())));
    }
}

#[cfg(test)]
mod pop_tests {
    use super::*;

    /// A result that's called out pops up out of one set of letters: the sheet that letters are kept on is as full once it has come in as when it was first drawn. (They were
    /// drawn anew at another size on every picture, sixty sets of them a second.)
    #[test]
    fn a_call_pops_up_in_one_set_of_letters() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1290.0, 920.0));
        let a = Announcement { title: "YOU WIN 1,250".into(), sub: "17 black".into(), color: col::WIN, at: (0.5, 0.42), since: Instant::now() };
        let (mut wide, mut full) = (Vec::new(), None);
        for n in 0..=40 {
            let input = egui::RawInput { screen_rect: Some(area), max_texture_side: Some(8192), ..Default::default() };
            let out = ctx.run(input, |ctx| called_out(&ctx.layer_painter(egui::LayerId::background()), area, &a, 0.01 * n as f32));
            wide.push(out.shapes.iter().map(|x| x.shape.visual_bounding_rect()).fold(Rect::NOTHING, |all, r| all.union(r)));
            let now = ctx.fonts(|f| f.font_atlas_fill_ratio());
            assert_eq!(*full.get_or_insert(now), now, "more letters at {n}");
        }
        let (first, last) = (wide[0], wide[40]);
        assert!((first.width() / last.width() - 0.6).abs() < 0.03 && first.center().distance(last.center()) < 8.0, "{first:?}, then {last:?}");
        // (It goes a little too far, and comes back.)
        assert!(wide.iter().any(|r| r.width() > 1.01 * last.width()));
    }
}

#[cfg(test)]
mod bar_tests {
    use super::*;

    /// Everything on a game's bar is beside everything else, from the narrowest page there is, whatever my chips come to; and more of it's there the wider
    /// it is.
    #[test]
    fn a_games_bar_never_runs_over_itself() {
        let long = |n: usize| 56.0 + n as f32 * 19.0 * 0.57;
        let (words, name, embers) = (92.0, 110.0, 99.0);
        // (With the way to more games at once on it, and without.)
        for (table, buttons) in [(false, 5), (true, 5), (false, 6), (true, 6)] {
            for digits in [1, 7, 10, 13] {
                let mut before = 0;
                for w in (628..1900).step_by(4) {
                    let w = w as f32;
                    let f = bar_fits(w, long(digits), buttons, Extras { name, invite: table, checked: words, embers });
                    let mut from_right = 12.0 + buttons as f32 * 48.0;
                    from_right += if f.checked { 26.0 + words + 8.0 } else { 48.0 };
                    if table {
                        from_right += if f.invite { 106.0 } else { 48.0 };
                    }
                    from_right += if f.short { long(5) } else { long(digits) };
                    if f.embers {
                        from_right += embers;
                    }
                    // (The name's there before any of the words.)
                    let left = 118.0 + if f.invite && table || f.checked || f.embers { 16.0 + name } else { 0.0 };
                    assert!(left + from_right <= w, "{f:?} is {} on a bar {w} wide", left + from_right);
                    let much = f.embers as u8 + f.checked as u8 + f.invite as u8 + !f.short as u8;
                    assert!(much >= before, "less on a wider bar, at {w}");
                    before = much;
                }
                assert_eq!(before, 4);
            }
        }
        // (Pyr's window as it first opens, at a table with a hundred thousand chips and no embers yet: it's all there.)
        assert!(bar_fits(968.0, long(7), 5, Extras { name, invite: true, checked: words, embers: 63.0 }).embers);
    }
}

#[cfg(test)]
mod rack_tests {
    use super::*;

    /// (Dec 25, filmed: "Not this time" with "+175,000" by my chips, a second before the level that paid it.) What came besides a round's win isn't on my
    /// chips till it's told of: not while the dice are still going, not as they stop, not in the frame between.
    #[test]
    fn a_levels_chips_come_with_the_level() {
        // Dice: 5,000,000, 25,010 of it bet and lost, and level 60 with it, which pays 175,000.
        let after = 5_000_000 - 25_010 + 175_000;
        let quiet = 5_000_000 - 25_010;
        let held = |held, alone| Some(without_its_win(held, alone, 175_000));
        assert_eq!(to_show(after, held(after, played_alone(Game::Dice)), 175_000, 0), quiet, "still going");
        assert_eq!(to_show(after, None, 175_000, 0), quiet, "stopped, the level not yet taken in");
        assert_eq!(to_show(after, None, 0, 175_000), quiet, "its moment to come, or on");
        assert_eq!(to_show(after, None, 0, 0), after, "over");
        // At a table what I had is from before the hand: nothing in it to take off, but what's from the hand before.
        assert_eq!(to_show(after, held(quiet, played_alone(Game::Blackjack)), 175_000, 0), quiet);
        assert_eq!(to_show(after + 20_000, Some(after), 0, 175_000), quiet);
        // A bet of more than what's left without it, while it's on: nothing under nothing.
        assert_eq!(to_show(100_000, None, 0, 175_000), 0);
        // (0.16.31) Dominó's table beside the machine a bonus is playing at: neither says what's been won, nor the level that came with it. (It said 106,200,
        // and the machine 99,600.)
        let (real, paid, level) = (106_200, 5_000, 1_600);
        let machine = without_its_win(real - paid, played_alone(Game::Reels), level);
        assert_eq!((to_show(real, Some(machine), level, 0), to_show(real, [Some(machine), None].into_iter().flatten().min(), level, 0)), (99_600, 99_600));
        // And a ball's level waits for the ball.
        let mut c = CasinoUi { game: Some(Game::Dice), ..Default::default() };
        assert_eq!(c.after_a_round(), rise::AFTER_A_ROUND);
        c.game = Some(Game::Plinko);
        assert_eq!(c.after_a_round(), rise::AFTER_A_ROUND);
        let o = pyr_poker::casino::plinko::Outcome { rows: 16, ..Default::default() };
        c.plinko.dropped(o);
        let wait = (c.after_a_round() - rise::AFTER_A_ROUND).as_secs_f32();
        assert!((1.7..2.0).contains(&wait), "{wait}");
    }

    /// Blackjack's chips are as big over the bet's words as they get, in the smallest window there is, and its buttons are as wide as ever where there's room for both.
    #[test]
    fn a_narrow_bars_chips_can_be_read() {
        let least = size::least_page(Game::Blackjack).x - 32.0;
        let wide = bjtable::ON_ITS_BAR;
        for bar in (0..200).map(|i| least + 6.0 * i as f32) {
            for n in 5..=6 {
                let k = squeezed(bar, &wide, n);
                let taken = wide.iter().map(|w| w * k).sum::<f32>() + 14.0 + 12.0 * wide.len() as f32;
                let room = bar - taken - 16.0 - 10.0;
                let cell = match rack_in(room, n as f32, 70.0, vec2(52.0, 18.0)) {
                    Rack::Beside(cell) | Rack::Over(cell, ..) => cell,
                    Rack::Apart => 0.0,
                };
                assert!(cell >= if n == 5 && bar < least + 60.0 { 39.0 } else { 33.0 }, "{n} chips on {bar}: {cell}");
                assert!(k == 1.0 || bar < 950.0, "{n} chips on {bar}: {k}");
            }
        }
    }

    /// What the house is said to keep is what it keeps: every game's, and all three that share a number do.
    #[test]
    fn what_the_house_keeps_is_what_it_says() {
        assert_eq!(house_keeps(), "What the house keeps over time: 1% at the slots, dice and Plinko, about 0.5% at blackjack played well, 2.7% at roulette, 1.06% at baccarat on Banker, 1.41% at craps on the pass line (and nothing on the odds), about 5% at keno, and 3% of the pot at Dominó.");
        for g in [Game::Slots, Game::Reels, Game::Dragon, Game::Dice, Game::Plinko] {
            assert_eq!(g.house_edge_bp(), 100, "{}", g.name());
        }
        assert_eq!(pyr_poker::casino::slot_rtp_bp(Game::Slots.id()), Some(9_900));
        assert_eq!(pyr_poker::casino::domino::RAKE_PCT, 3);
    }

    /// (Dec 25, Keno in a window 1600 wide: eight chips, nine buttons, and nothing said of the bet.) On a bar that hasn't room for the words beside the chips
    /// they're under them, on the bar: whatever's bet, however many chips.
    #[test]
    fn the_bets_always_said() {
        for n in [5.0, 7.0, 8.0] {
            for wide in [40.0, 80.0, 120.0, 180.0] {
                let words = vec2(wide, 20.0);
                for room in (100..460).step_by(3).map(|r| r as f32) {
                    let Some((cell, up, down)) = rack_over_words(room, n, words) else {
                        assert!(room < n * MIN_CELL || room < wide, "{room} for {n} chips and {wide}: neither beside, nor under, nor a tray");
                        continue;
                    };
                    let (r, middle) = (cell * 22.0 / CELL, -4.0 - up);
                    assert!(n * cell <= room + 0.01 && r >= 9.99, "{n} chips {cell} wide each in {room}");
                    assert!(middle + r + 2.0 <= down, "{room}: the words begin at {down}, the chips end at {}", middle + r);
                    // (The bar is 70 high; the picked one's ring may touch its rim.)
                    assert!(down + words.y <= 33.0 && middle - r - 6.0 - 4.0 >= -37.0, "{room}: from {} to {}", middle - r - 10.0, down + words.y);
                }
            }
        }
    }

    #[test]
    fn a_smaller_or_bigger_chip() {
        assert_eq!(next_chip(25, (1, 25_000), -1), 5);
        assert_eq!(next_chip(25, (1, 25_000), 1), 100);
        assert_eq!(next_chip(1, (1, 25_000), -1), 1);
        assert_eq!(next_chip(25_000, (1, 25_000), 1), 25_000);
        // A chip bigger than this rack has: its biggest either way.
        assert_eq!(next_chip(25_000, (1, 5_000), -1), 5_000);
        assert_eq!(next_chip(25_000, (1, 5_000), 1), 5_000);
        // One between the rack's: the nearest that way.
        assert_eq!(next_chip(50, (1, 25_000), -1), 25);
        assert_eq!(next_chip(50, (1, 25_000), 1), 100);
        assert_eq!(next_chip(25_000, (1, 100_000), 1), 100_000);
        // A table's: from the biggest chip not over its least.
        assert_eq!(table_chips(10_000, 10_000_000), (5_000, 5_000_000));
        assert_eq!(table_chips(10, 1_000), (5, 1_000));
        assert_eq!(table_chips(500, 100_000), (500, 100_000));
        assert_eq!(next_chip(5_000, (5_000, 5_000_000), -1), 5_000);
    }

    /// (0.16.29) Half the bet back isn't a win, and doesn't sound like one: keno's two of six, a number out of ten at roulette. What comes
    /// back is heard as chips; nothing back, nothing heard.
    #[test]
    fn only_a_real_win_sounds_like_one() {
        let heard = |paid: u64, bet: u64| {
            let mut c = CasinoUi::default();
            c.paid_sound(paid, bet, 0.0);
            c.sounds.iter().map(|s| s.1).collect::<Vec<_>>()
        };
        assert_eq!(heard(0, 100), []);
        assert_eq!(heard(50, 100), [Cue::Chips]);
        assert_eq!(heard(100, 100), [Cue::Chips]);
        assert_eq!(heard(101, 100), [Cue::WinSmall, Cue::Chips]);
        // (Nothing at the tables is left that sounds a win of its own for less.)
        for (name, code) in [("keno", include_str!("keno.rs")), ("roulette", include_str!("roulette.rs")), ("rltable", include_str!("rltable.rs")), ("baccarat", include_str!("baccarat.rs")), ("craps", include_str!("craps.rs"))] {
            assert!(!code.contains("Cue::WinSmall") && code.contains("paid_sound("), "{name}");
        }
    }

    /// The chips say what 0.13.28's say.
    #[test]
    fn chips_say_1k_and_100k() {
        let labels: Vec<String> = CHIPS.iter().map(|v| chip_label(*v)).collect();
        assert_eq!(labels, ["1", "5", "25", "100", "500", "1K", "5K", "25K", "100K", "500K", "1000K", "5000K"]);
    }

    /// A stack's chips, as the ones measured in 0.13.28's blackjack circles: 100 one chip, 10 two,
    /// 35 three, 250 four; never more than six.
    #[test]
    fn a_stack_s_chips() {
        assert_eq!(stack_of(100), [100]);
        assert_eq!(stack_of(10), [5, 5]);
        assert_eq!(stack_of(35), [25, 5, 5]);
        assert_eq!(stack_of(250), [100, 100, 25, 25]);
        assert_eq!(stack_of(999).len(), 6);
        assert_eq!(stack_of(0), [1]);
    }
}
