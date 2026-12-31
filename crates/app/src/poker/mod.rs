//! Poker in Pyr: a server's poker room (its tables, a leaderboard, my record and looks), and
//! the table itself (see `table`). The server deals and keeps the chips; this draws it all and
//! sends what the player does.

pub mod bomb;
pub mod bounty;
pub mod buyin;
pub mod cards;
pub mod cast;
pub mod cms;
mod cutout;
pub mod deck;
pub mod emblem;
pub mod felt;
pub mod looks;
pub mod mark;
pub mod newtable;
pub mod own;
pub mod rank;
pub mod sharp_deck;
pub mod staff;
pub mod table;
pub mod tourney_page;
pub mod tourneys;

use std::time::Instant;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::state::{AppState, ServerView};
use pyr_poker::bots::Level;
use pyr_poker::game::{Limit, Rules, Variant};
use pyr_poker::net::{BuyIn, TableId, TableSummary, ToServer};

use crate::app::{Act, PyrApp};
use crate::casino::news::{Kind, News};
use crate::theme;
use cards::{chips_short, chips_text};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Tab {
    /// The casino floor: every game, poker's tables, Bomb Pots and tournaments among them.
    #[default]
    Floor,
    /// The Pyr VIP Club (0.13.5).
    Vip,
    Leaderboard,
    Me,
    Staff,
    /// The control room (0.13.5): the Owner of the Game's, and whoever they let in.
    Cms,
    /// Only the games, to pick one: what a page beside others begins with (0.16.31, `casino::pick`).
    Games,
    /// The store (0.16.32, `casino::store`): the server's owner's, while it's a test.
    Store,
}

/// What a new table will be.
#[derive(Clone)]
pub struct NewTable {
    pub name: String,
    pub variant: Variant,
    pub limit: Limit,
    /// Index into [`newtable::STAKES`] (the high rollers' from [`newtable::HIGH`]).
    pub stakes: usize,
    pub seats: usize,
    /// Each seat's bot (seat 0 is whoever makes the table).
    pub bots: Vec<Option<newtable::Pick>>,
    /// The Which bot? window, open for a seat.
    pub picker: Option<newtable::Picker>,
}

/// What I've seen of one server's casino: each counts its rounds, big wins, drinks, fires and tournaments for itself (0.18.1). Coming back to one, its last big win and the drinks I'd had there
/// were told of again as new; and a Bomb Pot or a tournament of mine that had ended meanwhile never said how.
#[derive(Default)]
pub struct Been {
    rounds: u64,
    big_wins: u64,
    cheered: u64,
    bonfire: crate::casino::bonfire::BonfireUi,
    my_tables: std::collections::HashMap<pyr_poker::net::TourneyId, Option<TableId>>,
    my_place: std::collections::HashMap<pyr_poker::net::TourneyId, Option<usize>>,
    bomb_fx: bomb::BombSounds,
}

impl PokerUi {
    /// Off whatever this page was at, back to the casino's games: the lobby, or, on a page that began with them (`casino::pick`), the games to pick from.
    pub(crate) fn to_the_games(&mut self) {
        if self.tab != Tab::Games {
            self.tab = Tab::Floor;
        }
    }

    /// Whether what I've been given (`count` of them so far, by the server at `key`) is to be told of on this picture: not while a round's still being shown (`showing`), nor on the
    /// very picture it's come on, or the round's over. At a table it's the page itself, drawn after this, that finds a round of mine is over and puts the win aside till it's
    /// been seen: a mission's 1,800 chips were told of before that, and came off my chips for as long as the dealer took to turn their cards.
    fn may_tell(&mut self, key: &str, count: u64, showing: bool) -> bool {
        if showing {
            self.came = None;
            return false;
        }
        let seen = self.came.as_ref().is_some_and(|(k, n)| k == key && *n == count);
        if !seen {
            self.came = Some((key.to_string(), count));
        }
        seen
    }

    /// What I've seen elsewhere goes with me to the page I'm going to.
    pub(crate) fn been_goes_to(&mut self, other: &mut PokerUi) {
        std::mem::swap(&mut self.been, &mut other.been);
    }

    /// The casino of the server at `key` opens. What was told, owed, asked for and followed in another's stays there (0.18.1): its news came up here, with chips
    /// nobody here had given me, and a tournament's page was asked for by the number it had there. (Tables, hands and tournaments are numbered by each server for
    /// itself.) What's mine wherever I am, how I like the cards and its sounds, stays with me.
    fn comes_to(&mut self, key: &str) {
        if self.whose == key {
            return;
        }
        if !self.whose.is_empty() {
            let c = &mut self.casino;
            let was = Been {
                rounds: c.seen_round,
                big_wins: c.seen_big_win,
                cheered: c.seen_cheered,
                bonfire: std::mem::take(&mut c.bonfire),
                my_tables: std::mem::take(&mut self.my_tables),
                my_place: std::mem::take(&mut self.my_place),
                bomb_fx: std::mem::take(&mut self.bomb_fx),
            };
            self.been.insert(self.whose.clone(), was);
            let here = self.been.remove(key).unwrap_or_default();
            (c.seen_round, c.seen_big_win, c.seen_cheered, c.bonfire) = (here.rounds, here.big_wins, here.cheered, here.bonfire);
            (self.my_tables, self.my_place, self.bomb_fx) = (here.my_tables, here.my_place, here.bomb_fx);
            // (A win being shown, what's to be heard of a round there, and how the session's gone: that casino's too.)
            (c.win_banner, c.celebration, c.celebration_next, c.announcement, c.session_start) = Default::default();
            c.sounds.clear();
            (self.news, self.burst, self.casino.owed, self.banner, self.knockouts) = Default::default();
            (self.tourney, self.new_tourney, self.tourneys_asked, self.table_tourney) = Default::default();
            (self.new_table, self.seat_picker, self.buy_in, self.top_up, self.opening, self.awaiting_new, self.sit_soon) = Default::default();
            (self.close_ask, self.lobby_close, self.auto_topped, self.rabbit_asked, self.muck_sent) = Default::default();
            (self.pre_hand, self.raise_for, self.fold_armed, self.heard, self.hurried, self.clock_heard) = Default::default();
            (self.giving, self.staff_pick, self.prize_for, self.gift_box, self.gift_sent) = Default::default();
            // (Another's control room is asked for all of its own: this one stood there "Opening…" for good, with whoever I'd picked in the last.)
            self.cms = self.cms.elsewhere();
            self.cast.making = None;
        }
        self.whose = key.to_string();
    }
}

impl Default for NewTable {
    fn default() -> NewTable {
        NewTable { name: String::new(), variant: Variant::Holdem, limit: Limit::NoLimit, stakes: 1, seats: 6, bots: newtable::first_bots(6), picker: None }
    }
}

/// Moves to make when it's my turn (ticked while waiting).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum PreAction {
    #[default]
    None,
    /// Check if I can, else fold ("Check / Fold", and "Fold" once someone's bet).
    CheckFold,
    Check,
    /// Call exactly this (0.13.4: a raise takes the tick off).
    Call(u64),
    CallAny,
}

#[derive(Default)]
pub struct PokerUi {
    /// The poker room open, on this server (and the table, when one's open).
    pub open: Option<String>,
    /// The server whose casino what's kept here is of, open or not (see [`PokerUi::comes_to`]).
    pub whose: String,
    pub table: Option<TableId>,
    pub tab: Tab,
    pub new_table: Option<NewTable>,
    /// Which bot, for an empty seat at a table (0.13.4).
    pub seat_picker: Option<(TableId, newtable::Picker)>,
    /// Sitting down: (table, seat, chips chosen).
    pub buy_in: Option<(TableId, usize, u64)>,
    /// Adding chips: (table, chips).
    pub top_up: Option<(TableId, u64)>,
    /// How high the higher of the two sit and go cards is, where they're side by side.
    pub sit_go_high: f32,
    pub pre: PreAction,
    /// The hand the pre-action was ticked in (it's forgotten at the next).
    pub pre_hand: Option<u64>,
    /// The raise amount in the box, and the hand/turn it's for.
    pub raise: u64,
    pub raise_for: Option<(u64, usize, u64)>,
    pub raise_text: String,
    /// Fold clicked once while a check was free: (hand, cards on the board). A second click
    /// folds; the turn passing forgets it.
    pub fold_armed: Option<(u64, usize)>,
    pub four_color: bool,
    /// The deck I've picked to see every card in (and which I do, here: `Faces::here`).
    pub faces: cards::Faces,
    /// Bots' table talk hidden.
    pub bots_quiet: bool,
    /// The leaderboard by chips (not MMR); and when the MMR ladder was last asked for.
    pub board_chips: bool,
    pub ratings_asked: Option<Instant>,
    /// The hand strength meter turned off (it's on unless turned off).
    pub hide_odds: bool,
    /// When I last sent an emote (a few seconds apart, so nobody floods the table).
    pub emote_last: Option<Instant>,
    pub log_open: bool,
    /// The last time the lobby was asked for.
    pub lobby_asked: Option<Instant>,
    /// The chance of winning shown for my hand: (what it was worked out for, the chance).
    pub odds: Option<(String, f64)>,
    /// Being worked out (off the screen's thread): what for, and where it comes back.
    pub odds_job: Option<(String, std::sync::mpsc::Receiver<f64>)>,
    /// An all-in with everybody's cards face up (0.16.32): what each of them wins of it, by the cards it was worked out for, and that being worked out; and
    /// whose is what now, by seat.
    pub shares: Option<(String, Vec<f64>)>,
    pub shares_job: Option<(String, std::sync::mpsc::Receiver<Vec<f64>>)>,
    pub shares_now: Vec<(usize, f64)>,
    /// A tournament's word over the table (where I finished, a new table): (text, since).
    pub banner: Option<(String, Instant)>,
    /// What's just been earned or sent me, a plate each (0.16.29).
    pub news: crate::casino::news::Desk,
    /// When its pictures were last looked through for what's not been drawn in a while.
    pub rested: Option<Instant>,
    /// How tall the bar at the foot of the page is (a poker table's, with what I'm betting with; 0 with none).
    pub foot: f32,
    /// How far down from its top the page's right side is clear, for what the casino has to say there: at a poker table to whoever sits there. (None where the page
    /// that's drawn doesn't say.)
    pub right: Option<f32>,
    /// A level reached, bursting onto the screen.
    pub burst: Option<crate::casino::levels::Burst>,
    /// A table of my own was just asked for (when): it's opened when it comes.
    pub awaiting_new: Option<Instant>,
    /// The newest table there was as it was asked for: mine's one after it. (Sat at one of my own on another page already, that was taken for it.)
    pub new_after: TableId,
    /// The table that's being opened, and since when: it comes when the server's answered, however far away that is.
    pub opening: Option<(TableId, Instant)>,
    /// I asked for a seat (the lobby's Sit down): offered one as soon as the table's here.
    pub sit_soon: bool,
    /// Everybody there is to play as, and one of them being looked at (0.16.29).
    pub cast: cast::Cast,
    /// The cloth's picture, for the felt it's made for.
    pub cloth: Option<felt::Cloth>,
    /// How many of a table's events have been heard: (table, hand, count).
    pub heard: Option<(TableId, Option<u64>, usize)>,
    /// The hand and turn the hurry-up chime played for.
    pub hurried: Option<(u64, usize)>,
    /// The clock's last sound: (hand, events then, the second ticked or 0 for out of time,
    /// in the bank).
    pub clock_heard: Option<(u64, usize, u64, bool)>,
    /// Staff: a gift or prize box being made up; who's picked to be named staff; the table
    /// a prize box is being made for.
    pub giving: staff::Giving,
    /// "Give chips…" from someone's name: the server it's on (`giving.to` is who), and the
    /// gift sent from it (what was left to give before, how many, when) until it's through.
    pub gift_box: Option<String>,
    pub gift_sent: Option<(u64, u64, Instant, Option<u64>)>,
    /// When each server was last asked whether I'm staff there (for the menu on names).
    pub staff_asked: std::collections::HashMap<String, Instant>,
    /// Pyr Casino's games against the house.
    pub casino: crate::casino::CasinoUi,
    pub staff_pick: Option<String>,
    pub prize_for: Option<TableId>,
    /// The control room on screen (0.13.5).
    pub cms: cms::CmsUi,
    /// "Download the whole log" clicked: (the server, the log's arrivals then, when, which page
    /// asked), until the log comes and is saved.
    pub log_download: Option<(String, u64, Instant, cms::LogFile)>,
    /// The casino's chat: open, what's being typed, and whether to put the cursor in it.
    pub chat_open: bool,
    pub chat_text: String,
    pub chat_focus: bool,
    /// Auto-muck as last told to each table I sit at (sent again when it differs).
    pub muck_sent: std::collections::HashMap<TableId, bool>,
    /// How many of each server's celebrations, and of its news, have been shown; and whether its error has been.
    pub told: std::collections::HashMap<String, (u64, u64)>,
    /// How many of a server's celebrations there had been when this page was last drawn (see [`PokerUi::may_tell`]).
    pub came: Option<(String, u64)>,
    /// The suits I'd won with a flush in, on each server, as last looked at (a new one's told of; 0.16.32).
    pub flushes: std::collections::HashMap<String, u8>,
    pub error_shown: bool,
    /// A tournament's lobby open; setting one up; when the list was last asked for; and the
    /// table each tournament had me at (to follow me when I'm moved).
    pub tourney: Option<pyr_poker::net::TourneyId>,
    pub new_tourney: Option<tourneys::NewTourney>,
    pub tourneys_asked: Option<Instant>,
    pub my_tables: std::collections::HashMap<pyr_poker::net::TourneyId, Option<TableId>>,
    /// Bomb Pots: the sounds already played for each (the wheel, the fuse, the bang).
    pub bomb_fx: bomb::BombSounds,
    /// Bounty Poker: my knockouts (each shown once, as it comes).
    pub knockouts: bounty::Knockouts,
    /// The tournament of the table on screen (its lobby opens when the table closes).
    pub table_tourney: Option<pyr_poker::net::TourneyId>,
    /// Where I'd finished in each tournament when last seen (to know the moment I'm out, or
    /// it's won).
    pub my_place: std::collections::HashMap<pyr_poker::net::TourneyId, Option<usize>>,
    /// What I'd seen in the other servers' casinos, by server: where the next visit goes on (`comes_to`).
    pub been: std::collections::HashMap<String, Been>,
    /// Straddle ticked at these tables (server, table): 0.13.28 keeps it in memory and tells
    /// the server only when it's clicked (0.13.4).
    pub straddle: std::collections::HashSet<(String, TableId)>,
    /// "Close {table}?" asked (0.13.24).
    pub close_ask: Option<TableId>,
    /// A lobby row's Close clicked: "Close it now" (0.13.24).
    pub lobby_close: Option<TableId>,
    /// The last auto top-up sent: (table, the hand then, my stack then), so it goes once.
    pub auto_topped: Option<(TableId, Option<u64>, u64)>,
    /// The rabbit asked for: (table, hand).
    pub rabbit_asked: Option<(TableId, u64)>,
}

/// How long a table that's been asked for is waited for.
const OPENS_IN: std::time::Duration = std::time::Duration::from_secs(10);

impl PyrApp {
    /// The room, its lamp lit, till its table's here; and if that takes a while, that it's coming.
    fn table_to_come(&self, ui: &mut egui::Ui) {
        let (full, p) = (ui.max_rect(), ui.painter().clone());
        let c = full.center();
        felt::room(&p, full, c, Color32::from_rgb(0x12, 0x14, 0x12));
        if crate::casino::sharp::draw(&p, "poker-floor", (0, 1), full, (0.5, 0.5), 0.0, Color32::from_gray(150)) {
            felt::dusk(&p, full, c);
        }
        let waited = self.poker.opening.map_or(1.0, |(_, since)| since.elapsed().as_secs_f32());
        let a = ((waited - 0.35) / 0.3).clamp(0.0, 1.0);
        if a > 0.0 {
            p.text(c, egui::Align2::CENTER_CENTER, "Opening the table…", theme::font(18.0), crate::casino::look::QUIET.gamma_multiply(a));
        }
        ui.ctx().request_repaint();
    }

    /// Opens a server's poker room.
    pub fn open_poker(&mut self, key: &str) {
        // (Another server's is open, on however many pages: that's left first, its tables with it.)
        if self.poker.open.as_deref().is_some_and(|open| open != key) {
            self.close_poker();
        }
        self.poker.comes_to(key);
        self.poker.open = Some(key.to_string());
        self.poker.table = None;
        self.poker.lobby_asked = None;
        self.engine.poker(key, ToServer::Lobby);
    }

    pub fn close_poker(&mut self) {
        self.split_to(1);
        if let (Some(key), Some(t)) = (self.poker.open.clone(), self.poker.table) {
            self.engine.poker(&key, ToServer::Unwatch { table: t });
        }
        self.casino_close();
        self.poker.open = None;
        self.poker.table = None;
    }

    pub fn open_table(&mut self, key: &str, id: TableId) {
        self.poker.table = Some(id);
        self.poker.opening = Some((id, Instant::now()));
        self.poker.pre = PreAction::None;
        self.engine.poker(key, ToServer::Watch { table: id });
    }

    /// The poker room page (the main area).
    /// The casino, as big as I like it (see `casino::size`).
    pub(crate) fn casino_page(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // (Or two of it, or four: `casino::split`.)
        let ctx = ui.ctx().clone();
        crate::casino::look::dressed(&ctx, || self.casino_pages(ui, st, s, acts));
    }

    pub fn poker_page(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // (Who there is in this server's casino: whatever's drawn from here on goes by it. 0.18.1)
        cast::comes_to(s);
        cast::theirs(&self.engine, s);
        self.own_heard(ui.ctx(), s);
        self.poker.unsays_whats_closed(s);
        self.leaves_a_closed_slot(s);
        // (The one light over it all moves, while Pyr's in front.)
        if self.ui.anim_on {
            crate::casino::look::move_light(ui.ctx(), ui.max_rect());
        }
        let whole = ui.max_rect();
        crate::casino::look::set_page(ui.ctx(), whole);
        let table = self.poker.table.is_some() || self.poker.tourney.is_some();
        self.poker.casino.plays_here(table, std::time::Instant::now());
        self.poker.casino.games_volume = st.settings.games_volume;
        self.poker.casino.no_music = st.settings.casino_no_music;
        // (Somebody else is talking, in the call I'm in: a slot's music goes under them.)
        self.poker.casino.voices = st.call.as_ref().is_some_and(|c| !c.deafened && c.speaking.iter().any(|who| *who != c.session));
        self.poker.casino.store.at(&s.key, Self::in_the_store(s));
        // (The slots' pictures come while I'm looking round, what I've played lately first: a machine's there before I am.)
        let lately = self.casino_recent.iter().filter_map(|k| crate::casino::show::here(s).map(|(n, _)| n).find(|n| pyr_poker::casino::reels_key(*n) == *k));
        crate::casino::packs::the(&self.engine.shared.config_dir).ahead(lately.chain(crate::casino::show::here(s).map(|(n, _)| n)), st.call.is_some(), Instant::now());
        // My deck (the back I picked; four colors or two) for every card that's mine to see.
        cards::set_mine(s.poker.me.as_ref().map(|m| m.card_back.as_str()).unwrap_or(""), self.poker.four_color, self.poker.faces.here(s.poker.me.as_ref()));
        // (0.16.29: the chips I've unlocked and picked are the ones I see on every table. Till now they were only on my own page.)
        crate::casino::chips::set_mine(s.poker.me.as_ref().map(|m| m.chip_set.as_str()).unwrap_or(""));
        self.cast_escape(ui.ctx());
        // (A menu that's open is what Esc shuts, and egui's own menus shut without saying they've had it.)
        let menu = egui::Popup::is_any_open(ui.ctx());
        let table = self.poker.table;
        self.poker_page_inner(ui, st, s, acts);
        self.poker.cast.give_way(table, self.poker.table);
        if menu {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
        self.store_windows(ui.ctx(), s, whole);
        self.cast_windows(ui.ctx(), s, whole);
        self.fairness_window(ui.ctx(), s);
        // The casino's chat, at the table games (0.13.2; dominó's too) and at a poker table, seated
        // or watching (0.13.28's; not on the floor or the poker room's lobby).
        let at_table = self.poker.table.is_some_and(|id| s.poker.table(id).is_some());
        if at_table || matches!(self.poker.casino.game, Some(pyr_poker::casino::Game::Blackjack | pyr_poker::casino::Game::Roulette | pyr_poker::casino::Game::Baccarat | pyr_poker::casino::Game::Craps | pyr_poker::casino::Game::Domino)) {
            self.casino_chat_ui(ui, st, s, whole);
        }
        // (0.16.29: at a poker table and in the lobby too. Picking who to play as there was heard at the next game I opened.)
        self.casino_sounds();
    }

    fn poker_page_inner(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let whole = ui.max_rect();
        if self.split.aside {
            // (A page beside the one I'm at: what's told once is told there.)
            self.follow_tourneys(s);
            self.bomb_finale(ui.ctx(), s, whole);
            self.what_is_open(ui, st, s, acts);
            return;
        }
        // Celebrations: experience, achievements, level-ups (taken from the engine's list).
        // (Forgetting them happens a moment later, so each is taken once by counting.)
        let (mut gains, mut notices) = self.poker.told.get(&s.key).copied().unwrap_or_default();
        // (A casino round still playing out on its table keeps its news until it settles there:
        // an achievement for a tie mustn't give away the coup before its cards are turned.)
        let casino_playing = self.poker.casino.game.is_some() && (self.poker.casino.hold.is_some() || s.poker.casino.round_seq != self.poker.casino.seen_round) || self.held_elsewhere(0).is_some();
        // (And a hand that's still being shown keeps what came of it: a flush that's new to me was told of with two cards of it still to come, and a level
        // with the river face down. Wherever I am: at four tables it's another page that tells. 0.16.32.)
        // (Nor while I've cards or tiles to play.)
        let casino_playing = casino_playing || s.poker.playing_out() || s.poker.in_a_round();
        let may = self.poker.may_tell(&s.key, s.poker.gains.count(), casino_playing);
        let new = if may { s.poker.gains.new_since(&mut gains) } else { &[][..] };
        // (At a poker table, once it's been seen who won the hand and with what; in a game, once it's been seen how the round came out.)
        let just_over = s.poker.tables.values().any(|t| t.view.my_seat.is_some() && t.ended_at.is_some_and(|at| at.elapsed() < crate::casino::rise::AFTER_A_HAND));
        let after = if self.poker.table.is_some() || just_over {
            crate::casino::rise::AFTER_A_HAND
        } else if self.poker.casino.game.is_some() {
            self.poker.casino.after_a_round()
        } else {
            std::time::Duration::ZERO
        };
        // A flush in a suit that's new to me: one of the four that the Four Houses take.
        if !casino_playing
            && let Some(got) = s.poker.me.as_ref().and_then(|m| m.flushes)
            && self.poker.flushes.get(&s.key) != Some(&got)
            && let Some(had) = self.poker.flushes.insert(s.key.clone(), got)
            && let Some(n) = crate::casino::news::of_flushes(had, got)
        {
            self.poker.news.tell(n, after);
        }
        if !new.is_empty() {
            self.engine.take_poker_gains(&s.key, gains);
            let missions: Vec<(String, u64)> = s.poker.me.iter().flat_map(|m| &m.missions).map(|m| (m.text.clone(), m.chips)).collect();
            let mut owed: u64 = new.iter().map(|g| g.chips).sum();
            let now = Instant::now();
            for g in new {
                if let Some(l) = g.level_up {
                    // (0.13.5: the crest bursts onto the screen with the chips it paid, in place of
                    // a line about it.)
                    if !s.poker.me.as_ref().is_some_and(crate::casino::levels::has_levels) {
                        self.poker.news.tell(News::new(Kind::Level, "A level up", format!("Level {l}")).about("New looks may be waiting in your profile."), after);
                    } else {
                        let missions: u64 = g.missions.iter().filter_map(|t| s.poker.me.as_ref()?.missions.iter().find(|m| &m.text == t).map(|m| m.chips)).sum();
                        let chest = if g.all_missions { pyr_poker::levels::MISSIONS_CHEST_CHIPS } else { 0 };
                        let star = if g.star.is_some() { pyr_poker::levels::STAR_PAYS } else { 0 };
                        let paid = g.chips.saturating_sub(missions + chest + star);
                        owed = owed.saturating_sub(paid);
                        // (Two levels in one go: the one moment, with what both of them paid. In the lobby, where there's nothing to wait for, too.)
                        let unseen = self.poker.burst.take().filter(|b| b.since >= now);
                        self.poker.burst = Some(crate::casino::levels::Burst {
                            level: l,
                            tier_up: g.tier_up.is_some() || unseen.as_ref().is_some_and(|b| b.tier_up),
                            chips: paid + unseen.map_or(0, |b| b.chips),
                            since: now + after,
                            heard: false,
                        });
                    }
                }
                for n in crate::casino::news::of_gains(g, &missions) {
                    self.poker.news.tell(n, after);
                }
            }
            // (On my chips as it's told of; a level's once its moment is over. See `casino_top_bar`.)
            let before = self.poker.casino.owed.filter(|o| now < o.1).map_or(0, |o| o.0);
            self.poker.casino.owed = (owed + before > 0).then(|| (owed + before, now + after));
        }
        // The control room's "done" (the server's words; before the notices, as 0.13.28 shows
        // them), and a log asked for to download.
        self.cms_done(s, acts);
        self.staff_log_saved(s, acts);
        // Congrats! and drinks for my big wins (0.13.7).
        self.cheers_heard(s);
        // Gifts, prize boxes, what's said to the whole casino.
        let new = s.poker.notices.new_since(&mut notices);
        if !new.is_empty() {
            self.engine.take_poker_notices(&s.key, notices);
            for n in new {
                self.poker.news.tell(crate::casino::news::of_notice(n), std::time::Duration::ZERO);
            }
        }
        if self.poker.told.get(&s.key) != Some(&(gains, notices)) {
            self.poker.told.insert(s.key.clone(), (gains, notices));
        }
        // A table's "no" (not enough chips, more than it takes, the dice already rolling): said by the house, and never sent in as a
        // bug report by itself (0.13.24).
        match &s.poker.error {
            Some(e) if !self.poker.error_shown => {
                self.poker.news.tell(crate::casino::news::of_no(e), std::time::Duration::ZERO);
                self.poker.error_shown = true;
                self.engine.clear_poker_error(&s.key);
                // (What was asked for isn't coming.)
                (self.poker.opening, self.poker.awaiting_new, self.poker.sit_soon) = (None, None, false);
                self.poker.casino.no_new_table();
                // (Whichever page asked for it.)
                self.nothing_new_is_coming();
            }
            Some(_) => {}
            None => self.poker.error_shown = false,
        }
        self.follow_tourneys(s);
        // A Bomb Pot I played, just over: the winner's moment, over everything.
        self.bomb_finale(ui.ctx(), s, whole);
        // A level reached: its medal, big. (Not while I've a hand to play: it waits, or goes.)
        let my_turn = self.poker.table.and_then(|id| s.poker.table(id)).is_some_and(|t| t.view.my_seat.is_some() && t.view.to_act == t.view.my_seat);
        self.level_burst(ui.ctx(), whole, my_turn);
        // What's been earned and sent me, when that's over: beside the hand log and a streamer's room for a camera, never over them.
        let mut page = whole;
        if self.poker.table.is_some() || self.poker.casino.game.is_some() {
            page = self.stream_split(whole).0;
        }
        if self.poker.table.is_some() && self.poker.log_open {
            page.max.x -= table::LOG_W;
        }
        let bigger = self.poker.burst.is_some() && !my_turn || self.poker.casino.store.opening() && self.store_shows();
        // (No more of it at once than leaves the table to be seen; in the lobby there's nothing that can't wait.)
        let clear = self.poker.right.take().unwrap_or(if self.poker.casino.game.is_some() { page.height() * 0.32 } else { f32::INFINITY });
        self.casino_news(ui.ctx(), page, bigger, crate::casino::news::at_once(clear));
        self.what_is_open(ui, st, s, acts);
    }

    /// What's on the page: the table, the tournament or the game that's open on it, or the lobby.
    fn what_is_open(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // (It's here in a moment, or it isn't coming.)
        if self.poker.awaiting_new.is_some_and(|since| since.elapsed() < OPENS_IN)
            && let Some(mine) = s.me.as_ref()
            && let Some((id, _)) = s.poker.tables.iter().rev().find(|(id, t)| **id > self.poker.new_after && t.view.owner == mine.user_id && !self.elsewhere(|p| p.table == Some(**id)))
        {
            self.poker.awaiting_new = None;
            self.poker.table = Some(*id);
        }
        self.stream_menu_ui(ui.ctx(), acts);
        if let Some(id) = self.poker.table {
            match s.poker.table(id) {
                Some(t) => {
                    let t = t.clone();
                    self.poker.opening = None;
                    self.poker.table_tourney = t.view.tourney;
                    // (Come here by the lobby's Sit down: the first free seat's asked about at once.)
                    if std::mem::take(&mut self.poker.sit_soon)
                        && let Some(seat) = crate::casino::pokerroom::free_seat(&t.view, s.me.as_ref().map_or("", |m| m.user_id.as_str()), s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE))
                    {
                        self.poker.buy_in = Some((id, seat, t.view.rules.big_blind * 100));
                    }
                    // (Streamer mode: room kept for a camera, the table in the rest.)
                    let (rect, room) = self.stream_split(ui.max_rect());
                    if let Some(r) = room {
                        self.stream_room_ui(ui, r);
                    }
                    let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    // (Nothing of the table spills into the room.)
                    tui.set_clip_rect(rect.intersect(ui.clip_rect()));
                    self.poker_table(&mut tui, st, s, &t);
                }
                None => {
                    // (0.16.29) Just asked for: it's on its way. (It was taken for one that's closed at the very next frame, and the first press of Sit down,
                    // Join or Watch went nowhere unless the server was on this very PC.)
                    let coming = self.poker.opening.is_some_and(|(it, since)| it == id && since.elapsed() < OPENS_IN);
                    // It closed (or the connection dropped): back to the room (or, for a
                    // tournament's table, to its lobby: how it ended).
                    if !coming && s.poker.lobby.is_some() {
                        self.poker.table = None;
                        let was = self.poker.table_tourney.take().filter(|tid| s.poker.tourney.contains_key(tid));
                        if let Some(tid) = was {
                            self.poker.tourney = Some(tid);
                        } else if let Some((tid, _)) = s.poker.tourney.iter().find(|(_, v)| v.tables.contains(&id) || v.my_table == Some(id) || v.entrants.iter().any(|e| e.table == Some(id))) {
                            self.poker.tourney = Some(*tid);
                        }
                    }
                    self.table_to_come(ui);
                }
            }
            return;
        }
        if let Some(tid) = self.poker.tourney {
            self.tourney_page(ui, s, tid);
            return;
        }
        if let Some(game) = self.poker.casino.game {
            let (rect, room) = self.stream_split(ui.max_rect());
            if let Some(r) = room {
                self.stream_room_ui(ui, r);
            }
            let mut gui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            // (A game's felt runs off its edges: never into the room.)
            gui.set_clip_rect(rect.intersect(ui.clip_rect()));
            self.casino_game(&mut gui, s, game);
            return;
        }
        if self.poker.tourneys_asked.is_none_or(|t| t.elapsed().as_secs() >= 5) {
            self.poker.tourneys_asked = Some(Instant::now());
            self.engine.poker(&s.key, ToServer::Tourneys);
        }
        // The lobby refreshes every few seconds while it's open.
        if self.poker.lobby_asked.is_none_or(|t| t.elapsed().as_secs() >= 5) {
            self.poker.lobby_asked = Some(Instant::now());
            self.engine.poker(&s.key, ToServer::Lobby);
            if self.poker.tab == Tab::Leaderboard {
                self.engine.poker(&s.key, ToServer::Leaderboard);
            }
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        self.lobby(ui, s);
        self.new_table_dialog(ui.ctx(), s);
        self.new_tourney_dialog(ui.ctx(), s);
    }

    fn lobby(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        use crate::casino::menubar::{self, Item};
        let full = ui.max_rect();
        // The menu bar across the top (0.13.6), the page under it.
        let bar = Rect::from_min_size(full.min, vec2(full.width(), menubar::BAR_H));
        let page = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        // The casino floor (Meshy's render: the tables, the fire) behind it all, darkening down
        // the page so what's on it reads. (Laid out from the top of it all, the menu bar's
        // place too, as 0.13.0 had it: 0.13.28's picture starts there, under the bar.)
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let dark = crate::casino::look::FOOT;
        crate::casino::curtain::begin();
        p.rect_filled(full, 0, dark);
        let back = Rect::from_min_size(full.min, vec2(full.width(), (full.width() * 0.5625).max(full.height() * 0.7)));
        let store = Self::in_the_store(s);
        if crate::casino::pics::cover(&p, &ctx, if store && self.poker.tab == Tab::Store { "store-hall" } else { "hall" }, back, 2048, Color32::from_gray(172)) {
            // (Down to the dark at its foot, so nothing marks where it ends.)
            crate::casino::vgrad(&p, back, Color32::from_black_alpha(90), dark);
        }
        // (From 0.13.0: staff, and the Owner of the Game; a server's managers as such run
        // nothing in the casino.)
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        if v13 && s.poker.staff.is_none() && self.poker.staff_asked.get(&s.key).is_none_or(|t| t.elapsed().as_secs() >= 30) {
            self.poker.staff_asked.insert(s.key.clone(), Instant::now());
            self.engine.poker(&s.key, ToServer::Staff);
        }
        let staff = self.my_poker_role(s).is_some() || s.poker.staff.as_ref().is_some_and(|v| v.owner) || (!v13 && s.can(pyr_proto::control::perm::MANAGE_SERVER));
        let levels = s.poker.me.as_ref().is_some_and(crate::casino::levels::has_levels);
        let cms = s.has(pyr_proto::control::CMS_FEATURE) && s.poker.staff.as_ref().is_some_and(|v| v.cms);
        if (self.poker.tab == Tab::Cms && !cms) || (self.poker.tab == Tab::Vip && !levels) || (self.poker.tab == Tab::Staff && !staff) || (self.poker.tab == Tab::Store && !store) {
            // (Taken out of it: back to the lobby.)
            self.poker.tab = Tab::Floor;
        }
        if self.poker.tab == Tab::Games && self.split_now() == 1 {
            // (The only page there is again: it's the lobby's.)
            self.poker.tab = Tab::Floor;
        }
        // The bar, first: the page is drawn over its foot (egui keeps 3 points past a scrolled
        // area's edge for what's in it, so a tile scrolled up reaches 3 into the bar), as 0.13.28's.
        let mut left = vec![Item::Lobby, Item::Games];
        if levels {
            left.push(Item::Vip);
        }
        left.extend([Item::Leaderboard, Item::Profile]);
        if staff {
            left.push(Item::Staff);
        }
        if cms {
            left.push(Item::Cms);
        }
        // (The Keys window open: Keys lit, as 0.13.28.)
        let keys_open = matches!(self.ui.dialog, Some(crate::app::Dialog::CasinoKeys(_)));
        let on = Some(match self.poker.tab {
            _ if keys_open => Item::Keys,
            Tab::Floor => Item::Lobby,
            Tab::Vip => Item::Vip,
            Tab::Leaderboard => Item::Leaderboard,
            Tab::Me => Item::Profile,
            Tab::Staff => Item::Staff,
            Tab::Cms => Item::Cms,
            Tab::Games => Item::Games,
            Tab::Store => Item::Store,
        });
        let open = if self.poker.casino.games_menu { Some(Item::Games) } else if self.poker.casino.split_menu { Some(Item::Split) } else { self.poker.casino.size_menu.then_some(Item::Size) };
        let mut right = vec![Item::Size, Item::Keys, Item::Fairness];
        if self.can_split() {
            right.insert(0, Item::Split);
        }
        if store {
            right.insert(0, Item::Store);
            // (On the narrowest it's there in Keys' place: whoever has the casino at twice its size, or four of it, has a way in too.)
            // (And on one narrower still Fairness goes, which every game has a button of its own for. Never Size: it's the way back from too big a one.)
            for less in [Item::Keys, Item::Fairness] {
                if bar.width() < menubar::room_for(left.len() + right.len()) {
                    right.retain(|i| *i != less);
                }
            }
        }
        let out = menubar::bar(ui, bar, &left, &right, on, open);
        if out.near == Some(Item::Store) {
            self.store_soon(&p, page.width());
        }
        if let Some(item) = out.clicked {
            let tab = match item {
                Item::Lobby => Some(Tab::Floor),
                Item::Vip => Some(Tab::Vip),
                Item::Leaderboard => Some(Tab::Leaderboard),
                Item::Profile => Some(Tab::Me),
                Item::Staff => Some(Tab::Staff),
                Item::Cms => Some(Tab::Cms),
                Item::Store => Some(Tab::Store),
                // (They're what's on it.)
                Item::Games if self.poker.tab == Tab::Games => Some(Tab::Games),
                Item::Games => {
                    self.poker.casino.games_menu = !self.poker.casino.games_menu;
                    None
                }
                Item::Fairness => {
                    self.poker.casino.fairness_open = true;
                    None
                }
                Item::Size => {
                    self.poker.casino.size_menu = !self.poker.casino.size_menu;
                    None
                }
                Item::Split => {
                    self.poker.casino.split_menu = !self.poker.casino.split_menu;
                    None
                }
                Item::Keys => {
                    self.ui.dialog = Some(crate::app::Dialog::CasinoKeys(crate::casino::keys::KeysWindow::new(None)));
                    None
                }
            };
            if let Some(tab) = tab {
                self.poker.casino.games_menu = false;
                // (0.16.29: the page I'm on, pressed again: back up to its top.)
                if self.poker.tab == tab {
                    self.poker.casino.jump = Some(crate::casino::games_menu::Jump::Top);
                }
                self.poker.tab = tab;
                if tab == Tab::Leaderboard {
                    self.engine.poker(&s.key, ToServer::Leaderboard);
                }
                if tab == Tab::Staff {
                    self.engine.poker(&s.key, ToServer::Staff);
                }
                if tab == Tab::Cms {
                    self.cms_opened();
                }
            }
        }
        // (Its light's seen moving, see `poker_page`.)
        if self.ui.anim_on {
            crate::casino::pace::ask(&ctx, crate::casino::pace::PACE);
        }
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(page));
        let mut scroll = egui::ScrollArea::vertical().id_salt(("casino-page", self.poker.tab as u8)).auto_shrink([false, false]);
        if self.poker.casino.jump == Some(crate::casino::games_menu::Jump::Top) {
            // (The Games menu's way back: the lobby from its top.)
            self.poker.casino.jump = None;
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        self.ui.glide.scrolls(scroll).show(&mut pui, |ui| {
            // (The page's own width, kept for what's under today's missions: on a narrow window
            // they run past its edge, as 0.13.28's do, and mustn't widen the page with them.)
            let page_w = ui.available_width();
            if self.poker.tab == Tab::Games {
                ui.add_space(crate::casino::pick::TOP);
                self.pick_a_game(ui, s);
                ui.add_space(24.0);
                self.ui.glide.here(ui, "casino");
                return;
            }
            if self.poker.tab == Tab::Store {
                ui.add_space(24.0);
                self.store_page(ui, s);
                ui.add_space(24.0);
                self.ui.glide.here(ui, "casino");
                return;
            }
            ui.add_space(30.0);
            if let Some(me) = &s.poker.me {
                self.me_card(ui, s, me.clone());
                // (Today's missions and Ember Back: in the lobby, where what to play is. Where they'd be two over two they're under the Poker
                // Room: that's the first thing there is. The other pages begin with their own things; the VIP Club has Ember Back in it.)
                if self.poker.tab == Tab::Floor && crate::casino::lobby::across(page_w - 56.0) == 4 {
                    ui.add_space(10.0);
                    self.levels_row(ui, s, &me.clone());
                }
            }
            ui.add_space(18.0);
            let page = Rect::from_min_size(ui.cursor().min, vec2(page_w, f32::INFINITY));
            ui.scope_builder(egui::UiBuilder::new().max_rect(page).layout(*ui.layout()), |ui| match self.poker.tab {
                Tab::Floor | Tab::Games | Tab::Store => self.casino_floor(ui, s),
                Tab::Vip => match s.poker.me.clone() {
                    Some(me) => self.vip_page(ui, s, &me),
                    None => self.casino_floor(ui, s),
                },
                Tab::Leaderboard => self.leaderboard(ui, s),
                Tab::Me => self.profile(ui, s),
                Tab::Staff => self.staff_tab(ui, s),
                Tab::Cms => self.cms_page(ui, s),
            });
            ui.add_space(30.0);
            self.ui.glide.here(ui, "casino");
        });
        crate::casino::curtain::end(ui, page, ("page", self.poker.tab as u8));
        // Someone's big win, at the bar's foot (3 points higher than on a game's page under its
        // own bar, as 0.13.28's: y 61 to 97 at the top of a window).
        self.big_win_banner(ui, s, Rect::from_min_max(pos2(page.left(), page.top() - 3.0), page.max));
        if let Some(button) = out.size {
            self.size_menu(ui.ctx(), button);
        }
        if let Some(button) = out.split {
            self.split_menu(ui.ctx(), button);
        }
        if self.poker.casino.games_menu
            && let Some(button) = out.games
        {
            self.games_menu(ui, s, bar, button);
        }
    }

    /// Poker: the cash tables, Bomb Pots, Pyr Friday Night and the tournaments.
    /// Poker on the casino floor, like every other game: cash tables, Bomb Pots and
    /// tournaments.
    pub(crate) fn poker_sections(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        use crate::casino::games_menu::Jump;
        use crate::casino::lobby::part_head;
        let tables = s.poker.lobby.as_ref().map(|l| l.len()).unwrap_or(0);
        let open = if tables == 0 { "Hold'em and Omaha with friends and bots".to_string() } else { format!("Hold'em and Omaha with friends and bots · {tables} open") };
        if part_head(ui, "Cash tables", &open, (tables > 0).then_some("New table")) {
            self.start_a_table(s);
        }
        self.tables_list(ui, s);
        ui.add_space(24.0);
        // (Bounty Poker where the server has it, 0.13.6.)
        let bounty = s.has(pyr_proto::control::BOUNTY_POKER_FEATURE);
        self.floor_anchor(ui, Jump::SitGo);
        part_head(ui, "Sit & go", if bounty { "Five seats and one fuse, or six seats and a price on every head" } else { "Five seats, one fuse" }, None);
        if bounty && ui.available_width() >= 1560.0 {
            // (Side by side in a wide window, one as high as the other: each across all of it was a hole with words at one end and a picture at the other.)
            const GAP: f32 = 14.0;
            let (at, w, least) = (ui.cursor().min, ui.available_width(), self.poker.sit_go_high);
            let each = (w - 56.0 - GAP) / 2.0;
            let mut high = 0.0f32;
            for n in 0..2 {
                let r = Rect::from_min_size(at + vec2(n as f32 * (each + GAP), 0.0), vec2(each + 56.0, 2_000.0));
                let mut half = ui.new_child(egui::UiBuilder::new().id_salt(("sit and go", n)).max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
                high = high.max(if n == 0 { self.time_bomb_card(&mut half, s, least) } else { self.bounty_card(&mut half, s, least) });
            }
            self.poker.sit_go_high = high;
            ui.allocate_space(vec2(w, high.max(least)));
        } else {
            self.time_bomb_card(ui, s, 0.0);
            if bounty {
                ui.add_space(14.0);
                self.bounty_card(ui, s, 0.0);
            }
        }
        ui.add_space(24.0);
        let manage = s.can(pyr_proto::control::perm::MANAGE_SERVER);
        self.floor_anchor(ui, Jump::Tournaments);
        if part_head(ui, "Tournaments", "Pyr Friday Night every week, and this server's own", manage.then_some("New tournament")) {
            self.poker.new_tourney = Some(tourneys::NewTourney { name: format!("{} Championship", s.name.chars().take(24).collect::<String>()), ..Default::default() });
        }
        self.friday_card(ui, s);
        ui.add_space(14.0);
        self.tourneys_list(ui, s);
    }

    /// The new table's window.
    pub(crate) fn start_a_table(&mut self, s: &ServerView) {
        let n = NewTable { name: Self::a_name_of_mine(s), ..Default::default() };
        self.poker.new_table = Some(n);
    }

    /// What a table of mine's called: by my name, and which it is where I've others open.
    fn a_name_of_mine(s: &ServerView) -> String {
        a_table_of(s.me.as_ref().map(|m| m.name.as_str()).unwrap_or("Pyr"), |n| s.poker.lobby.iter().flatten().any(|t| t.name == n) || s.poker.tables.values().any(|t| t.view.name == n))
    }

    /// The table asked for in its window; it's opened as soon as it's there.
    fn make_table(&mut self, s: &ServerView, n: &NewTable) {
        let (sb, bb) = newtable::STAKES[n.stakes];
        let rules = Rules { variant: n.variant, limit: n.limit, small_blind: sb, big_blind: bb, ante: 0, seats: n.seats };
        let bots = n.bots.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?.level))).collect();
        let who = n.bots.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?.who.clone()?))).collect();
        self.engine.poker(&s.key, ToServer::Create { name: n.name.clone(), rules, bots, buy_in: BuyIn::default(), who });
        self.poker.awaiting_new = Some(Instant::now());
        self.poker.new_after = s.poker.tables.keys().chain(s.poker.lobby.iter().flatten().map(|t| &t.id)).max().copied().unwrap_or(0);
    }

    /// The same with nothing asked (0.16.29, the Poker Room's Sit down): as the window has it to begin with, at stakes I can pay for.
    pub(crate) fn table_of_my_own(&mut self, s: &ServerView) {
        let mut n = NewTable { name: Self::a_name_of_mine(s), ..Default::default() };
        let chips = s.poker.me.as_ref().map_or(0, |m| m.chips);
        while n.stakes > 0 && newtable::STAKES[n.stakes].1 * BuyIn::default().min_bb > chips {
            n.stakes -= 1;
        }
        self.make_table(s, &n);
    }

    /// Pyr Friday Night: the free tournament every Friday, its prize the week's rake.
    fn friday_card(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        use crate::casino::{col, look};
        let c = &s.poker.casino;
        let (prize, when) = (c.friday_prize, c.friday_ms);
        let blue = Color32::from_rgb(0x4a, 0x7a, 0xe8);
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            let w = (ui.available_width() - 28.0).max(320.0);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 188.0), Sense::click());
            let p = ui.painter().clone();
            let lit = ui.ctx().animate_bool_with_time(resp.id.with("lit"), resp.hovered(), 0.15);
            let starts = if when > 0 { format!("Free to enter. Fridays at 10 PM Eastern: the next is in {}.", crate::casino::floor::until(when)) } else { "Free to enter. Fridays at 10 PM Eastern.".into() };
            let about = p.layout(format!("{starts}\nThe prize is all the rake the cash tables and the casino took this week."), theme::font(15.5), col::TEXT, (w * 0.5).max(240.0));
            self.feature(&p, r, "hero-friday", (0.5, 0.52), "PYR FRIDAY NIGHT", &format!("{} CHIPS TO WIN", chips_text(prize)), about, blue, lit);
            if lit > 0.0 {
                look::gold_rim(&p, r, look::ROUND, 1.5, lit);
            }
            // (Its registration is the tournament's own, in the list below.)
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("A free tournament every Friday night: register in its row below when it opens.").clicked()
                && let Some(t) = s.poker.tourneys.as_ref().and_then(|l| l.iter().find(|t| t.rules.name.contains("Friday")).cloned())
            {
                self.open_tourney(&s.key, t.id);
            }
        });
    }

    fn tables_list(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        use crate::casino::{col, look};
        let Some(tables) = s.poker.lobby.clone() else {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new("Finding the tables…").color(col::MUTED));
            });
            return;
        };
        if tables.is_empty() {
            // Nobody's playing: a table that's waiting, and the way to sit at it.
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                let w = (ui.available_width() - 28.0).max(320.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 212.0), Sense::hover());
                let p = ui.painter().clone();
                let ways = ["Start one and bots keep the seats warm until your friends sit down.", "Start one, and bots keep the seats warm."];
                let about = crate::casino::lobby::whole(&p, &ways, theme::font(15.5), col::TEXT, (w * 0.42).max(220.0), 2);
                self.feature(&p, r, "hero-tables", (0.5, 0.55), "HOLD'EM & OMAHA", "YOUR TABLE'S READY", about, Color32::from_rgb(46, 184, 106), 0.0);
                let b = Rect::from_min_size(pos2(r.left() + 26.0, r.bottom() - 22.0 - 46.0), vec2(170.0, 46.0));
                if look::gold_button(ui, b, "start-a-table", "Start a table", 17.0).clicked() {
                    self.start_a_table(s);
                }
            });
            return;
        }
        for t in tables {
            self.table_row(ui, s, &t);
            ui.add_space(8.0);
        }
    }

    /// A cash table in the lobby: who's there, how it plays, and the way in.
    fn table_row(&mut self, ui: &mut egui::Ui, s: &ServerView, t: &TableSummary) {
        use crate::casino::{col, look};
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            let w = (ui.available_width() - 28.0).max(300.0);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 76.0), Sense::click());
            let p = ui.painter().clone();
            let green = Color32::from_rgb(46, 184, 106);
            let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
            look::panel(&p, r, 12.0, green, 0.5 * hot);
            // A small table with the seats taken lit.
            let felt = Rect::from_center_size(r.left_center() + vec2(50.0, 0.0), vec2(64.0, 38.0));
            look::fill(&p, felt.expand(3.0), 22.0, 1, |_, y| crate::casino::mix(Color32::from_rgb(0x5c, 0x3c, 0x26), Color32::from_rgb(0x2c, 0x1a, 0x12), y));
            look::fill(&p, felt, 19.0, 8, |x, y| crate::casino::mix(Color32::from_rgb(0x2c, 0x9a, 0x62), Color32::from_rgb(0x0f, 0x4a, 0x2e), vec2(x - 0.5, y - 0.4).length() * 1.7));
            let taken = t.players + t.bots;
            for i in 0..t.seats {
                let a = i as f32 / t.seats as f32 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
                let c = felt.center() + vec2(a.cos() * 39.0, a.sin() * 26.0);
                p.circle_filled(c, 4.0, if i < taken { col::GOLD } else { Color32::from_white_alpha(46) });
            }
            let x = r.left() + 104.0;
            // Whoever made it can close it from here (0.13.24), and so can whoever manages the
            // server (any table, as 0.13.28 shows them): Close, then Close it now.
            let closes = s.me.as_ref().is_some_and(|m| !t.owner.is_empty() && m.user_id == t.owner) || s.can(pyr_proto::control::perm::MANAGE_SERVER);
            let pots = (t.hands_per_hour > 0).then(|| [format!("Pots of {}", chips_short(t.average_pot)), format!("{} hands an hour", t.hands_per_hour)].map(|t| p.layout_no_wrap(t, theme::font(14.5), col::MUTED)));
            let at = row_places(r, closes, pots.as_ref().map(|g| g[0].size().x.max(g[1].size().x)));
            let name = crate::casino::lobby::fitted(&p, &t.name, theme::bold_font(18.5), col::TEXT, at.name_ends - x, 1);
            p.galley(pos2(x, r.top() + 27.0 - name.size().y / 2.0), name, col::TEXT);
            // Who's there: friends first, by name.
            let free = t.seats.saturating_sub(taken);
            // (0.16.29: people by name, and how many bots.)
            let mine = s.me.as_ref().map_or("", |m| m.user_id.as_str());
            let company = crate::casino::lobby::Company::at(t, mine, |u| s.member_name(u));
            let (who, seated) = (company.said(), company.me);
            let (who, open) = match (who.is_empty(), free) {
                (true, _) => ("Nobody's sitting yet".to_string(), format!("{} seats", t.seats)),
                // (0.16.31: a bot gets up for whoever wants its seat.)
                (false, 0) if t.bots > 0 && s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE) => (who, "Take a bot's seat".to_string()),
                (false, 0) => (who, "Full: you can watch".to_string()),
                (false, 1) => (who, "One seat open".to_string()),
                (false, n) => (who, format!("{n} seats open")),
            };
            let theirs = t.bots > 0 && s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE);
            let said = if (free > 0 || theirs) && taken > 0 { green } else { col::MUTED };
            if let Some((mid, ends)) = at.who {
                p.text(pos2(x, r.top() + 50.0), egui::Align2::LEFT_CENTER, t.rules.name(), theme::font(15.0), col::MUTED);
                let g = crate::casino::lobby::fitted(&p, &who, theme::bold_font(16.0), col::TEXT, ends - mid, 1);
                p.galley(pos2(mid, r.top() + 27.0 - g.size().y / 2.0), g, col::TEXT);
                p.text(pos2(mid, r.top() + 50.0), egui::Align2::LEFT_CENTER, open, theme::font(14.5), said);
            } else {
                // (No room for them: the seats left, under the table's name; and with no room for all that plays there, the stakes.)
                let rules = t.rules.name();
                let ways = [format!("{rules} · {open}"), format!("{} · {open}", rules.rsplit(' ').next().unwrap_or_default()), open];
                let g = crate::casino::lobby::whole(&p, &ways, theme::font(14.5), col::MUTED, at.name_ends - x, 1);
                p.galley(pos2(x, r.top() + 50.0 - g.size().y / 2.0), g, col::MUTED);
            }
            if let (Some(right), Some(pots)) = (at.pots, pots) {
                for (g, y) in pots.into_iter().zip([27.0, 50.0]) {
                    p.galley(pos2(right, r.top() + y - g.size().y / 2.0), g, col::MUTED);
                }
            }
            let b = at.join;
            let open = if seated { look::gold_button(ui, b, ("join", t.id), "Back to it", 15.0) } else if free > 0 || theirs { look::gold_button(ui, b, ("join", t.id), "Join", 16.5) } else { look::dark_button(ui, b, ("watch", t.id), "Watch", 16.5) };
            if open.clicked() || resp.double_clicked() {
                self.open_table(&s.key, t.id);
            }
            if closes {
                // (0.13.28's, measured: 76 or 123 wide, as tall as Join, 10 before it. Its words had none of the room; they've their own now.)
                let sure = self.poker.lobby_close == Some(t.id);
                let w = if sure { CLOSE_SURE } else { 76.0 };
                let c = Rect::from_min_size(pos2(b.left() - 10.0 - w, b.top()), vec2(w, b.height()));
                let pressed = if sure { ui.put(c, theme::danger_button("Close it now")) } else { look::dark_button(ui, c, ("close", t.id), "Close", 13.0) };
                if pressed.on_hover_text("Close this table: everyone sitting gets their chips back").clicked() {
                    if sure {
                        self.engine.poker(&s.key, ToServer::Close { table: t.id });
                        self.poker.lobby_close = None;
                    } else {
                        self.poker.lobby_close = Some(t.id);
                    }
                }
            }
        });
    }

    fn new_table_dialog(&mut self, ctx: &egui::Context, s: &ServerView) {
        use crate::casino::look;
        let Some(mut n) = self.poker.new_table.clone() else { return };
        // (On the cloth I've picked for my own tables.)
        let cloth = s.poker.me.as_ref().map(|m| m.felt.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| "felt_classic".into());
        // Which bot, for the seat clicked (the others' bots can't sit twice): in the form's place till it's picked. (It was over it, till a click on the form's
        // edge put it behind; and Esc shut them both, and what was filled in with them.)
        if let Some(mut pk) = n.picker.clone() {
            let taken: Vec<String> = n.bots.iter().enumerate().filter(|(i, _)| *i != pk.seat).filter_map(|(_, b)| b.as_ref()?.who.clone()).collect();
            match newtable::which_bot(ctx, &mut pk, &taken, s) {
                Some(pick) => {
                    if let (Some(seat), Some(pick)) = (n.bots.get_mut(pk.seat), pick) {
                        *seat = Some(pick);
                    }
                    n.picker = None;
                }
                None => n.picker = Some(pk),
            }
            self.poker.new_table = Some(n);
            return;
        }
        let mut open = true;
        // (Measured off 0.13.28: `newtable.rs`.)
        let create = look::form(ctx, "new-table", "New table", 640.0, &mut open, |ui| {
            ui.label(RichText::new("Name").color(look::QUIET));
            ui.add(egui::TextEdit::singleline(&mut n.name).margin(egui::Margin::symmetric(12, 8)).font(theme::font(16.0)).char_limit(40).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            look::line(ui, "Game", look::QUIET, 90.0, |ui| {
                look::option(ui, &mut n.variant, Variant::Holdem, "Texas Hold'em");
                look::option(ui, &mut n.variant, Variant::Omaha, "Omaha");
            });
            look::line(ui, "Betting", look::QUIET, 90.0, |ui| {
                look::option(ui, &mut n.limit, Limit::NoLimit, "No Limit");
                look::option(ui, &mut n.limit, Limit::PotLimit, "Pot Limit");
                look::option(ui, &mut n.limit, Limit::FixedLimit, "Limit");
            });
            look::line(ui, "Blinds", look::QUIET, 90.0, |ui| {
                for (i, (sb, bb)) in newtable::STAKES[..newtable::HIGH].iter().enumerate() {
                    look::option(ui, &mut n.stakes, i, newtable::blinds_text(*sb, *bb));
                }
            });
            look::line(ui, "High roller", crate::casino::col::GOLD2, 90.0, |ui| {
                for (i, (sb, bb)) in newtable::STAKES.iter().enumerate().skip(newtable::HIGH) {
                    look::option(ui, &mut n.stakes, i, newtable::blinds_text(*sb, *bb));
                }
            });
            look::line(ui, "Seats", look::QUIET, 90.0, |ui| {
                for k in [2, 4, 6, 9] {
                    // (Other seats, other bots: they start again.)
                    if look::option(ui, &mut n.seats, k, k.to_string()).changed() {
                        n.bots = vec![None; k];
                    }
                }
            });
            // The bots, seat by seat, on a picture of the table.
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 312.0), Sense::hover());
            let (fill, clear) = newtable::bots_line(ui, area, n.bots.iter().flatten().count());
            if fill {
                for b in n.bots.iter_mut().skip(1) {
                    if b.is_none() {
                        *b = Some(newtable::Pick::any(Level::Regular));
                    }
                }
            }
            if clear {
                n.bots.iter_mut().for_each(|b| *b = None);
            }
            let (sb, bb) = newtable::STAKES[n.stakes];
            match newtable::picture(ui, area, &n.bots, &format!("{} · {}", n.name.trim(), newtable::blinds_text(sb, bb)), &cloth, |ui, at, r| self.me_in_a_ring(ui, s, at, r, crate::casino::col::GOLD, 0.0)) {
                Some(newtable::Click::Seat(i)) => {
                    let level = n.bots[i].as_ref().map(|b| b.level).unwrap_or(Level::Regular);
                    n.picker = Some(newtable::Picker { seat: i, level });
                }
                Some(newtable::Click::Remove(i)) => n.bots[i] = None,
                None => {}
            }
            let b = BuyIn::default();
            ui.label(RichText::new(format!("Sit down with {} to {} chips ({} to {} big blinds). At the table you can add a bot to an empty seat{}.", chips_text(b.min_bb * bb), chips_text(b.max_bb * bb), b.min_bb, b.max_bb, if s.has(pyr_proto::control::POKER_BOT_SEATS_FEATURE) { ", and a friend can have any bot's" } else { ", or take one away to make room for a friend" })).size(12.5).color(look::FAINT));
            ("Create table", true)
        });
        if create {
            self.make_table(s, &n);
            self.poker.new_table = None;
            return;
        }
        self.poker.new_table = if open { Some(n) } else { None };
    }
}

/// Where a cash table's row puts things: Join at its right, Close before it, then how it plays, and who's there from the middle.
/// (0.16.29: whoever can close a table had "Close" over "Pots of 1.2K".)
struct RowPlaces {
    join: Rect,
    /// Where the table's name has to have ended.
    name_ends: f32,
    /// Who's there: from, to.
    who: Option<(f32, f32)>,
    pots: Option<f32>,
}

/// As wide as "Close it now" is.
const CLOSE_SURE: f32 = 123.0;

/// The longest a table's name may be (the server's rule).
const NAME_MOST: usize = 40;

/// "Blue's table", or, with others called that already (`taken`), "Blue's table 2", "… 3": however long who it's named for is called, no longer than a table's
/// name may be. (Somebody whose own takes 32 letters couldn't sit down at a second.)
fn a_table_of(who: &str, taken: impl Fn(&str) -> bool) -> String {
    let named = |more: &str| {
        let own = "'s table".chars().count() + more.chars().count();
        format!("{}'s table{more}", who.chars().take(NAME_MOST - own).collect::<String>().trim_end())
    };
    let first = named("");
    if !taken(&first) {
        return first;
    }
    (2..100).map(|k| named(&format!(" {k}"))).find(|n| !taken(n)).unwrap_or(first)
}

/// (How it plays is `pots` wide. What there's no room for isn't said: that first, then who's there.)
fn row_places(r: Rect, closes: bool, pots: Option<f32>) -> RowPlaces {
    let join = Rect::from_min_size(pos2(r.right() - 122.0, r.center().y - 19.0), vec2(106.0, 38.0));
    let buttons = if closes { join.left() - 10.0 - CLOSE_SURE } else { join.left() };
    let from = (r.left() + r.width() * 0.42).max(r.left() + 274.0);
    let pots = pots.map(|w| buttons - 20.0 - w).filter(|x| x - 18.0 - from >= 130.0);
    let ends = pots.unwrap_or(buttons) - 18.0;
    let who = (ends - from >= 90.0).then_some((from, ends));
    RowPlaces { join, name_ends: who.map_or(ends, |w| w.0 - 14.0), who, pots }
}

/// An arc around `c`, `frac` of the way round from the top, clockwise.
pub fn arc(p: &egui::Painter, c: egui::Pos2, r: f32, frac: f32, stroke: Stroke) {
    if frac <= 0.0 {
        return;
    }
    let n = (64.0 * frac).ceil().max(2.0) as usize;
    let pts: Vec<egui::Pos2> = (0..=n)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU * i as f32 / n as f32;
            c + vec2(a.cos() * r, a.sin() * r)
        })
        .collect();
    p.add(egui::Shape::line(pts, stroke));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a round brought me besides its win is told of once the round's been seen, and never on the picture it comes on: a table's own page finds only then that its round's over.
    #[test]
    fn a_reward_waits_till_its_rounds_been_seen() {
        let mut u = PokerUi::default();
        // (As the casino's opened: what there was already.)
        assert!(!u.may_tell("home", 0, false) && u.may_tell("home", 0, false));
        // The round's over and a mission done with it, both since the last picture: this page hasn't seen either, and by the next one it's putting the win aside.
        assert!(!u.may_tell("home", 1, false));
        assert!((0..200).all(|_| !u.may_tell("home", 1, true)));
        // (And the picture it's over on is as the one it came on: the page has yet to see that. One that came with my bet, twenty seconds ago, is told no sooner.)
        assert!(!u.may_tell("home", 1, false));
        assert!(!u.may_tell("home", 1, true) && !u.may_tell("home", 1, false));
        assert!(u.may_tell("home", 1, false) && u.may_tell("home", 1, false));
        // In the lobby it's one picture later. And another server's are another count.
        assert!(!u.may_tell("home", 3, false) && u.may_tell("home", 3, false));
        assert!(!u.may_tell("away", 3, false) && u.may_tell("away", 3, false));
    }

    /// What's told in one server's casino is told there: another's opens with none of its news, its level, its chips to come or its tournament, and coming back to
    /// the same one loses none of them.
    #[test]
    fn what_one_casino_tells_stays_in_it() {
        let now = Instant::now();
        let mut u = PokerUi { four_color: true, hide_odds: true, ..Default::default() };
        u.comes_to("home");
        u.news.tell(News::new(Kind::Mission, "Mission done", "+1,800 chips"), std::time::Duration::ZERO);
        u.burst = Some(crate::casino::levels::Burst { level: 12, tier_up: false, chips: 500, since: now, heard: false });
        u.casino.owed = Some((1800, now + std::time::Duration::from_secs(5)));
        (u.tourney, u.table_tourney, u.banner) = (Some(3), Some(3), Some(("You finished 2nd".into(), now)));
        u.my_place.insert(3, Some(2));
        u.my_tables.insert(3, Some(7));
        (u.casino.seen_round, u.casino.seen_big_win, u.casino.seen_cheered, u.casino.session_start) = (40, 3, 2, Some(5_000));
        u.casino.win_banner = Some(crate::casino::cheer::WinBanner { since: now, text: "Theo just won 90,000".into(), key: "dice".into(), cheer: 5 });
        u.casino.sounds.push((now, pyr_engine::poker_sfx::Cue::Chips, 0.0, 1.0));
        (u.gift_box, u.cms.page, u.cms.asked, u.cms.picked) = (Some("home".into()), cms::CmsPage::Players, Some(cms::CmsPage::Players), Some("theo".into()));
        u.muck_sent.insert(7, true);
        u.casino.mute = true;
        u.comes_to("home");
        assert!(!u.news.is_empty() && u.burst.is_some() && u.casino.owed.is_some() && u.tourney == Some(3) && u.muck_sent.len() == 1, "it's the same one");
        u.comes_to("away");
        assert!(u.news.is_empty() && u.burst.is_none() && u.casino.owed.is_none() && u.banner.is_none(), "home's news is told away");
        assert!(u.tourney.is_none() && u.table_tourney.is_none() && u.my_place.is_empty() && u.my_tables.is_empty() && u.muck_sent.is_empty(), "home's number is asked for away");
        assert!(u.four_color && u.hide_odds && u.casino.mute, "how I like it goes with me");
        // Away counts for itself; and what was shown, heard, picked and written at home isn't gone on with here.
        let c = &u.casino;
        assert_eq!((c.seen_round, c.seen_big_win, c.seen_cheered, c.session_start), (0, 0, 0, None));
        assert!(c.win_banner.is_none() && c.sounds.is_empty() && u.gift_box.is_none(), "home's win is on show away");
        assert!(u.cms.page == cms::CmsPage::Players && u.cms.asked.is_none() && u.cms.picked.is_none(), "away's control room is never asked for");
        // Home again: nothing I've seen there is new to me, and what I was in goes on from where it was.
        (u.casino.seen_round, u.casino.seen_big_win) = (7, 1);
        u.comes_to("home");
        assert_eq!((u.casino.seen_round, u.casino.seen_big_win, u.casino.seen_cheered), (40, 3, 2));
        assert_eq!((u.my_place.get(&3), u.my_tables.get(&3)), (Some(&Some(2)), Some(&Some(7))));
        u.comes_to("away");
        assert_eq!((u.casino.seen_round, u.casino.seen_big_win, u.my_tables.len()), (7, 1, 0));
    }

    /// (0.16.31) Of my tables beside each other, which is which.
    #[test]
    fn each_of_my_tables_has_a_name_of_its_own() {
        let named = |there: &[&str]| a_table_of("Blue", |n| there.contains(&n));
        assert_eq!(named(&[]), "Blue's table");
        assert_eq!(named(&["Gonz's table"]), "Blue's table");
        assert_eq!(named(&["Blue's table"]), "Blue's table 2");
        assert_eq!(named(&["Blue's table", "Blue's table 3", "Blue's table 2"]), "Blue's table 4");
        assert_eq!(named(&["Blue's table 2"]), "Blue's table");
        // (The longest name anybody can have, and none that a server would say no to.)
        for who in ["Sage of the North and of the South", "Ñandú Ñandú Ñandú Ñandú Ñandú Ña", "B"] {
            let mut there: Vec<String> = Vec::new();
            for _ in 0..12 {
                let next = a_table_of(who, |n| there.iter().any(|t| t == n));
                assert!((1..=NAME_MOST).contains(&next.chars().count()) && !there.contains(&next), "{next}");
                there.push(next);
            }
        }
    }

    /// (Dec 25) "Close" lay over "Pots of 1.2K" for whoever made the table. At every width the casino's page has (584 and up), nothing
    /// in a table's row is over anything else, and its name always has room.
    #[test]
    fn a_tables_row_has_room_for_what_it_says() {
        let mut seen = [0; 3];
        for w in (584..=2400).step_by(8) {
            for closes in [false, true] {
                for pots in [None, Some(96.0), Some(140.0)] {
                    let r = Rect::from_min_size(pos2(28.0, 400.0), vec2(w as f32, 76.0));
                    let at = row_places(r, closes, pots);
                    let buttons = if closes { at.join.left() - 10.0 - CLOSE_SURE } else { at.join.left() };
                    assert!(r.contains_rect(at.join));
                    assert!(at.name_ends - (r.left() + 104.0) >= 150.0, "{w}: {}", at.name_ends);
                    if let Some((a, b)) = at.who {
                        assert!(at.name_ends < a && b - a >= 90.0 && b < buttons, "{w} {closes}");
                    }
                    if let Some(x) = at.pots {
                        assert!(at.who.is_some_and(|who| who.1 < x) && x + pots.unwrap() < buttons, "{w} {closes}");
                    }
                    seen[0] += at.who.is_none() as i32;
                    seen[1] += (at.who.is_some() && at.pots.is_none()) as i32;
                    seen[2] += at.pots.is_some() as i32;
                }
            }
        }
        assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
        // (His own window: everything's said.)
        assert!(row_places(Rect::from_min_size(pos2(0.0, 0.0), vec2(924.0, 76.0)), true, Some(110.0)).pots.is_some());
    }
}
