//! Poker in Pyr: a server's poker room (its tables, a leaderboard, my record and looks), and
//! the table itself (see `table`). The server deals and keeps the chips; this draws it all and
//! sends what the player does.

pub mod bomb;
pub mod bounty;
pub mod cards;
pub mod cast;
pub mod cms;
pub mod emblem;
pub mod felt;
pub mod mark;
pub mod newtable;
pub mod rank;
pub mod staff;
pub mod table;
pub mod tourneys;

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::{AppState, ServerView};
use pyr_poker::bots::Level;
use pyr_poker::game::{Limit, Rules, Variant};
use pyr_poker::net::{BuyIn, TableId, TableSummary, ToServer};
use pyr_poker::progress::{self, ACHIEVEMENTS, COSMETICS, Kind};

use crate::app::{Act, PyrApp};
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
    pub table: Option<TableId>,
    pub tab: Tab,
    pub new_table: Option<NewTable>,
    /// Which bot, for an empty seat at a table (0.13.4).
    pub seat_picker: Option<(TableId, newtable::Picker)>,
    /// Sitting down: (table, seat, chips chosen).
    pub buy_in: Option<(TableId, usize, u64)>,
    /// Adding chips: (table, chips).
    pub top_up: Option<(TableId, u64)>,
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
    /// A celebration showing: (text, since).
    pub banner: Option<(String, Instant)>,
    /// A level reached, bursting onto the screen.
    pub burst: Option<crate::casino::levels::Burst>,
    /// A table was just asked for: open it when it comes.
    pub awaiting_new: bool,
    /// I asked for a seat (the lobby's Sit down): offered one as soon as the table's here.
    pub sit_soon: bool,
    /// Everybody there is to play as, and one of them being looked at (0.16.29).
    pub cast: cast::Cast,
    /// The cloth's picture, for the felt it's made for.
    pub cloth: Option<(String, egui::TextureHandle)>,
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
    /// The engine's celebrations already shown, and whether its error has been.
    pub gains_seen: usize,
    pub notices_seen: usize,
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

impl PyrApp {
    /// Opens a server's poker room.
    pub fn open_poker(&mut self, key: &str) {
        self.poker.open = Some(key.to_string());
        self.poker.table = None;
        self.poker.lobby_asked = None;
        self.engine.poker(key, ToServer::Lobby);
    }

    pub fn close_poker(&mut self) {
        if let (Some(key), Some(t)) = (self.poker.open.clone(), self.poker.table) {
            self.engine.poker(&key, ToServer::Unwatch { table: t });
        }
        self.casino_close();
        self.poker.open = None;
        self.poker.table = None;
    }

    pub fn open_table(&mut self, key: &str, id: TableId) {
        self.poker.table = Some(id);
        self.poker.pre = PreAction::None;
        self.engine.poker(key, ToServer::Watch { table: id });
    }

    /// The poker room page (the main area).
    /// The casino, as big as I like it (see `casino::size`).
    pub(crate) fn casino_page(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let by = self.casino_by(ui.max_rect().size());
        crate::casino::size::page_at(ui, by, |ui| self.poker_page(ui, st, s, acts));
    }

    pub fn poker_page(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // (The one light over it all moves, while Pyr's in front.)
        if self.ui.anim_on {
            crate::casino::look::move_light(ui.ctx(), ui.max_rect());
        }
        let whole = ui.max_rect();
        self.poker.casino.games_volume = st.settings.games_volume;
        // My deck (the back I picked; four colors or two) for every card that's mine to see.
        cards::set_mine(s.poker.me.as_ref().map(|m| m.card_back.as_str()).unwrap_or(""), self.poker.four_color);
        self.cast_escape(ui.ctx());
        self.poker_page_inner(ui, st, s, acts);
        self.cast_windows(ui.ctx(), s, whole);
        // The casino's chat, at the table games (0.13.2; dominó's too) and at a poker table, seated
        // or watching (0.13.28's; not on the floor or the poker room's lobby).
        let at_table = self.poker.table.is_some_and(|id| s.poker.table(id).is_some());
        if at_table || matches!(self.poker.casino.game, Some(pyr_poker::casino::Game::Blackjack | pyr_poker::casino::Game::Roulette | pyr_poker::casino::Game::Baccarat | pyr_poker::casino::Game::Craps | pyr_poker::casino::Game::Domino)) {
            self.casino_chat_ui(ui, st, s, whole);
        }
    }

    fn poker_page_inner(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        // Celebrations: experience, achievements, level-ups (taken from the engine's list).
        // (Forgetting them happens a moment later, so each is taken once by counting.)
        if s.poker.gains.len() < self.poker.gains_seen {
            self.poker.gains_seen = 0;
        }
        // (A casino round still playing out on its table keeps its news until it settles there:
        // an achievement for a tie mustn't give away the coup before its cards are turned.)
        let casino_playing = self.poker.casino.game.is_some() && (self.poker.casino.hold.is_some() || s.poker.casino.round_seq != self.poker.casino.seen_round);
        if s.poker.gains.len() > self.poker.gains_seen && !casino_playing {
            self.engine.take_poker_gains(&s.key);
            let from = self.poker.gains_seen;
            self.poker.gains_seen = s.poker.gains.len();
            for g in &s.poker.gains[from..] {
                for a in &g.achievements {
                    if let Some(a) = progress::achievement(a) {
                        acts.push(Act::Toast(format!("Achievement: {} (+{} XP). {}", a.name, a.xp, a.about), false));
                    }
                }
                if let Some(l) = g.level_up {
                    self.poker.banner = Some((format!("Level {l}!"), Instant::now()));
                    // (0.13.5: the crest bursts onto the screen with the chips it paid, in place of
                    // the toast: 0.13.28 shows no toast with it, filmed in the casino.)
                    if !s.poker.me.as_ref().is_some_and(crate::casino::levels::has_levels) {
                        acts.push(Act::Toast(format!("You reached level {l}. New looks may be waiting in your profile."), false));
                    } else {
                        let missions: u64 = g.missions.iter().filter_map(|t| s.poker.me.as_ref()?.missions.iter().find(|m| &m.text == t).map(|m| m.chips)).sum();
                        let chest = if g.all_missions { pyr_poker::levels::MISSIONS_CHEST_CHIPS } else { 0 };
                        let star = if g.star.is_some() { pyr_poker::levels::STAR_PAYS } else { 0 };
                        let paid = g.chips.saturating_sub(missions + chest + star);
                        self.poker.burst = Some(crate::casino::levels::Burst { level: l, tier_up: g.tier_up.is_some(), chips: paid, since: Instant::now() });
                    }
                }
                // (The day's chest first, then the mission that finished it: 0.13.28's order, the
                // mission's toast on top.)
                if g.all_missions {
                    acts.push(Act::Toast("All three of today's missions done: the day's chest is yours.".into(), false));
                }
                for m in &g.missions {
                    acts.push(Act::Toast(format!("Mission done: {m}"), false));
                }
                if let Some(n) = g.star {
                    acts.push(Act::Toast(format!("Ember Star {n}! +{}", chips_text(pyr_poker::levels::STAR_PAYS)), false));
                }
                // (Ember Back and the weekly bonus claimed: chips and nothing else.)
                if g.chips > 0 && g.level_up.is_none() && g.missions.is_empty() && !g.all_missions && g.star.is_none() && g.achievements.is_empty() {
                    acts.push(Act::Toast(format!("Ember Back: +{} chips", chips_text(g.chips)), false));
                }
            }
        }
        // The control room's "done" (the server's words; before the notices, as 0.13.28 shows
        // them), and a log asked for to download.
        self.cms_done(s, acts);
        self.staff_log_saved(s, acts);
        // Congrats! and drinks for my big wins (0.13.7): a toast each.
        self.cheers_heard(s, acts);
        // Gifts and prize boxes: big, and in a toast.
        if !s.poker.notices.is_empty() {
            self.engine.take_poker_notices(&s.key);
            if self.poker.notices_seen != s.poker.notices.len() {
                for n in &s.poker.notices {
                    acts.push(Act::Toast(n.clone(), false));
                }
                if let Some(n) = s.poker.notices.last() {
                    self.poker.banner = Some((n.clone(), Instant::now()));
                }
                self.poker.notices_seen = s.poker.notices.len();
            }
        } else {
            self.poker.notices_seen = 0;
        }
        // A table's "no" (not enough chips, more than it takes, the dice already rolling) is
        // shown as an error but never sent in as a bug report by itself (0.13.24).
        match &s.poker.error {
            Some(e) if !self.poker.error_shown => {
                acts.push(Act::Refused(e.clone()));
                self.poker.error_shown = true;
                self.engine.clear_poker_error(&s.key);
            }
            Some(_) => {}
            None => self.poker.error_shown = false,
        }
        self.follow_tourneys(s);
        // A Bomb Pot I played, just over: the winner's moment, over everything.
        let whole = ui.max_rect();
        self.bomb_finale(ui.ctx(), s, whole);
        // A level reached: its crest, big.
        self.level_burst(ui.ctx(), whole);
        if self.poker.awaiting_new
            && let Some(mine) = s.me.as_ref()
            && let Some((id, _)) = s.poker.tables.iter().rev().find(|(_, t)| t.view.owner == mine.user_id)
        {
            self.poker.awaiting_new = false;
            self.poker.table = Some(*id);
        }
        self.stream_menu_ui(ui.ctx(), acts);
        if let Some(id) = self.poker.table {
            match s.poker.table(id) {
                Some(t) => {
                    let t = t.clone();
                    self.poker.table_tourney = t.view.tourney;
                    // (Come here by the lobby's Sit down: the first free seat's asked about at once.)
                    if std::mem::take(&mut self.poker.sit_soon)
                        && let Some(seat) = crate::casino::pokerroom::free_seat(&t.view, s.me.as_ref().map_or("", |m| m.user_id.as_str()))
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
                    // It closed (or the connection dropped): back to the room (or, for a
                    // tournament's table, to its lobby: how it ended).
                    if s.poker.lobby.is_some() {
                        self.poker.table = None;
                        let was = self.poker.table_tourney.take().filter(|tid| s.poker.tourney.contains_key(tid));
                        if let Some(tid) = was {
                            self.poker.tourney = Some(tid);
                        } else if let Some((tid, _)) = s.poker.tourney.iter().find(|(_, v)| v.tables.contains(&id) || v.my_table == Some(id) || v.entrants.iter().any(|e| e.table == Some(id))) {
                            self.poker.tourney = Some(*tid);
                        }
                    }
                    ui.centered_and_justified(|ui| ui.label(RichText::new("Opening the table…").color(theme::MUTED())));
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
        p.rect_filled(full, 0, dark);
        let back = Rect::from_min_size(full.min, vec2(full.width(), (full.width() * 0.5625).max(full.height() * 0.7)));
        if crate::casino::pics::cover(&p, &ctx, "hall", back, 2048, Color32::from_gray(172)) {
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
        if (self.poker.tab == Tab::Cms && !cms) || (self.poker.tab == Tab::Vip && !levels) || (self.poker.tab == Tab::Staff && !staff) {
            // (Taken out of it: back to the lobby.)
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
        });
        let open = if self.poker.casino.games_menu { Some(Item::Games) } else { self.poker.casino.size_menu.then_some(Item::Size) };
        let out = menubar::bar(ui, bar, &left, &[Item::Size, Item::Keys, Item::Fairness], on, open);
        if let Some(item) = out.clicked {
            let tab = match item {
                Item::Lobby => Some(Tab::Floor),
                Item::Vip => Some(Tab::Vip),
                Item::Leaderboard => Some(Tab::Leaderboard),
                Item::Profile => Some(Tab::Me),
                Item::Staff => Some(Tab::Staff),
                Item::Cms => Some(Tab::Cms),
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
                Item::Keys => {
                    self.ui.dialog = Some(crate::app::Dialog::CasinoKeys(crate::casino::keys::KeysWindow::new(None)));
                    None
                }
            };
            if let Some(tab) = tab {
                self.poker.casino.games_menu = false;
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
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(page));
        let mut scroll = egui::ScrollArea::vertical().id_salt(("casino-page", self.poker.tab as u8)).auto_shrink([false, false]);
        if self.poker.casino.jump == Some(crate::casino::games_menu::Jump::Top) {
            // (The Games menu's way back: the lobby from its top.)
            self.poker.casino.jump = None;
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(&mut pui, |ui| {
            // (The page's own width, kept for what's under today's missions: on a narrow window
            // they run past its edge, as 0.13.28's do, and mustn't widen the page with them.)
            let page_w = ui.available_width();
            ui.add_space(30.0);
            if let Some(me) = &s.poker.me {
                self.me_card(ui, s, me.clone());
                // (Today's missions and Ember Back on every page, as 0.13.28 has them. In the lobby, where they'd be two over two, they're
                // under the Poker Room: that's the first thing there is.)
                if self.poker.tab != Tab::Floor || crate::casino::lobby::across(page_w - 56.0) == 4 {
                    ui.add_space(10.0);
                    self.levels_row(ui, s, &me.clone());
                }
            }
            ui.add_space(18.0);
            let page = Rect::from_min_size(ui.cursor().min, vec2(page_w, f32::INFINITY));
            ui.scope_builder(egui::UiBuilder::new().max_rect(page).layout(*ui.layout()), |ui| match self.poker.tab {
                Tab::Floor => self.casino_floor(ui, s),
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
        });
        // Someone's big win, at the bar's foot (3 points higher than on a game's page under its
        // own bar, as 0.13.28's: y 61 to 97 at the top of a window).
        self.big_win_banner(ui, s, Rect::from_min_max(pos2(page.left(), page.top() - 3.0), page.max));
        if let Some(button) = out.size {
            self.size_menu(ui.ctx(), button);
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
        part_head(ui, "Sit & go", if bounty { "Five seats and one fuse, or six seats and a price on every head" } else { "Five seats, one fuse" }, None);
        self.time_bomb_card(ui, s);
        if bounty {
            ui.add_space(14.0);
            self.bounty_card(ui, s);
        }
        ui.add_space(24.0);
        let manage = s.can(pyr_proto::control::perm::MANAGE_SERVER);
        if part_head(ui, "Tournaments", "Pyr Friday Night every week, and this server's own", manage.then_some("New tournament")) {
            self.poker.new_tourney = Some(tourneys::NewTourney { name: format!("{} Championship", s.name.chars().take(24).collect::<String>()), ..Default::default() });
        }
        self.friday_card(ui, s);
        ui.add_space(14.0);
        self.tourneys_list(ui, s);
    }

    /// The new table's window.
    pub(crate) fn start_a_table(&mut self, s: &ServerView) {
        let mut n = NewTable::default();
        n.name = format!("{}'s table", s.me.as_ref().map(|m| m.name.as_str()).unwrap_or("My"));
        self.poker.new_table = Some(n);
    }

    /// The table asked for in its window; it's opened as soon as it's there.
    fn make_table(&mut self, s: &ServerView, n: &NewTable) {
        let (sb, bb) = newtable::STAKES[n.stakes];
        let rules = Rules { variant: n.variant, limit: n.limit, small_blind: sb, big_blind: bb, ante: 0, seats: n.seats };
        let bots = n.bots.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?.level))).collect();
        let who = n.bots.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?.who.clone()?))).collect();
        self.engine.poker(&s.key, ToServer::Create { name: n.name.clone(), rules, bots, buy_in: BuyIn::default(), who });
        self.poker.awaiting_new = true;
    }

    /// The same with nothing asked (0.16.30, the Poker Room's Sit down): as the window has it to begin with, at stakes I can pay for.
    pub(crate) fn table_of_my_own(&mut self, s: &ServerView) {
        let mut n = NewTable::default();
        n.name = format!("{}'s table", s.me.as_ref().map(|m| m.name.as_str()).unwrap_or("My"));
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
                let about = p.layout("Start one and bots keep the seats warm until your friends sit down.".into(), theme::font(15.5), col::TEXT, (w * 0.42).max(220.0));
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
            p.text(pos2(x, r.top() + 27.0), egui::Align2::LEFT_CENTER, &t.name, theme::bold_font(18.5), col::TEXT);
            p.text(pos2(x, r.top() + 50.0), egui::Align2::LEFT_CENTER, t.rules.name(), theme::font(15.0), col::MUTED);
            // Who's there: friends first, by name.
            let mid = r.left() + w * 0.42;
            let free = t.seats.saturating_sub(taken);
            let (who, open) = match (t.names.is_empty(), free) {
                (true, _) => ("Nobody's sitting yet".to_string(), format!("{} seats", t.seats)),
                (false, 0) => (t.names.join(", "), "Full: you can watch".to_string()),
                (false, 1) => (t.names.join(", "), "One seat open".to_string()),
                (false, n) => (t.names.join(", "), format!("{n} seats open")),
            };
            let room = r.right() - 270.0 - mid;
            let g = crate::casino::lobby::fitted(&p, &who, theme::bold_font(16.0), col::TEXT, room, 1);
            p.galley(pos2(mid, r.top() + 27.0 - g.size().y / 2.0), g, col::TEXT);
            p.text(pos2(mid, r.top() + 50.0), egui::Align2::LEFT_CENTER, open, theme::font(14.5), if free > 0 && !t.names.is_empty() { green } else { col::MUTED });
            let right = r.right() - 250.0;
            if t.hands_per_hour > 0 {
                p.text(pos2(right, r.top() + 27.0), egui::Align2::LEFT_CENTER, format!("Pots of {}", chips_short(t.average_pot)), theme::font(14.5), col::MUTED);
                p.text(pos2(right, r.top() + 50.0), egui::Align2::LEFT_CENTER, format!("{} hands an hour", t.hands_per_hour), theme::font(14.5), col::MUTED);
            }
            let b = Rect::from_min_size(pos2(r.right() - 122.0, r.center().y - 19.0), vec2(106.0, 38.0));
            let open = if free > 0 { look::gold_button(ui, b, ("join", t.id), "Join", 16.5) } else { look::dark_button(ui, b, ("watch", t.id), "Watch", 16.5) };
            if open.clicked() || resp.double_clicked() {
                self.open_table(&s.key, t.id);
            }
            // Whoever made it can close it from here (0.13.24), and so can whoever manages the
            // server (any table, as 0.13.28 shows them): Close, then Close it now.
            if s.me.as_ref().is_some_and(|m| !t.owner.is_empty() && m.user_id == t.owner) || s.can(pyr_proto::control::perm::MANAGE_SERVER) {
                // (0.13.28's, measured: 76 or 123 wide, as tall as Join, 10 before it; over the
                // Avg pot words, as there.)
                let sure = self.poker.lobby_close == Some(t.id);
                let w = if sure { 123.0 } else { 76.0 };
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

    fn leaderboard(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        // MMR (everyone rated, bots too) or chips.
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            for (chips, name) in [(false, "MMR ranking"), (true, "Most chips")] {
                let on = self.poker.board_chips == chips;
                let b = egui::Button::new(RichText::new(name).font(theme::bold_font(13.0)).color(if on { Color32::from_rgb(0x22, 0x10, 0x04) } else { theme::TEXT() }))
                    .fill(if on { crate::casino::col::GOLD } else { theme::ELEV() })
                    .corner_radius(theme::r(16))
                    .min_size(vec2(0.0, 30.0));
                if ui.add(b).clicked() {
                    self.poker.board_chips = chips;
                    if chips {
                        self.engine.poker(&s.key, ToServer::Leaderboard);
                    }
                }
            }
        });
        ui.add_space(12.0);
        if !self.poker.board_chips {
            self.ladder(ui, s);
            return;
        }
        let Some(rows) = s.poker.leaderboard.clone() else {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new("Loading…").color(theme::MUTED()));
            });
            return;
        };
        for (i, row) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                let w = (ui.available_width() - 28.0).max(300.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
                let p = ui.painter();
                let mine = s.me.as_ref().is_some_and(|m| m.user_id == row.uid);
                p.rect_filled(r, theme::r(8), if mine { theme::row(theme::ELEV2()) } else if i % 2 == 0 { theme::row(theme::ELEV()) } else { Color32::TRANSPARENT });
                let medal = match i {
                    0 => Some(Color32::from_rgb(0xff, 0xd2, 0x4a)),
                    1 => Some(Color32::from_rgb(0xd6, 0xdc, 0xe4)),
                    2 => Some(Color32::from_rgb(0xd0, 0x8a, 0x4c)),
                    _ => None,
                };
                let c = r.left_center() + vec2(22.0, 0.0);
                match medal {
                    Some(m) => {
                        p.circle_filled(c, 12.0, m);
                        p.text(c, egui::Align2::CENTER_CENTER, (i + 1).to_string(), theme::bold_font(12.0), Color32::from_rgb(0x22, 0x1a, 0x10));
                    }
                    None => {
                        p.text(c, egui::Align2::CENTER_CENTER, (i + 1).to_string(), theme::bold_font(13.0), theme::MUTED());
                    }
                }
                p.text(r.left_center() + vec2(48.0, 0.0), egui::Align2::LEFT_CENTER, &row.name, theme::bold_font(14.5), theme::TEXT());
                p.text(pos2(r.left() + w * 0.36, r.center().y), egui::Align2::LEFT_CENTER, format!("Level {}", row.level), theme::font(13.0), theme::MUTED());
                p.text(pos2(r.left() + w * 0.5, r.center().y), egui::Align2::LEFT_CENTER, crate::poker::cards::count(row.hands, "hand", "hands"), theme::font(13.0), theme::DIM());
                p.text(pos2(r.left() + w * 0.66, r.center().y), egui::Align2::LEFT_CENTER, if row.best_hand.is_empty() { "—".into() } else { row.best_hand.clone() }, theme::font(13.0), theme::DIM());
                p.text(r.right_center() - vec2(16.0, 0.0), egui::Align2::RIGHT_CENTER, chips_text(row.chips), theme::bold_font(15.0), theme::OWNER());
            });
        }
    }

    fn profile(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let Some(me) = s.poker.me.clone() else { return };
        if s.has(pyr_proto::control::CASINO_012_FEATURE) {
            self.rank_card(ui, &me);
            ui.add_space(14.0);
        }
        let pct = |a: u64, b: u64| if b > 0 { format!("{}%", a * 100 / b) } else { "—".into() };
        let stats = [
            ("Hands played", chips_text(me.hands)),
            ("Hands won", format!("{} ({})", chips_text(me.hands_won), pct(me.hands_won, me.hands))),
            ("Showdowns won", format!("{} of {}", me.showdowns_won, me.showdowns)),
            ("Plays before the flop (VPIP)", pct(me.vpip, me.hands)),
            ("Raises before the flop (PFR)", pct(me.pfr, me.hands)),
            ("Biggest pot", chips_text(me.biggest_pot)),
            ("Best hand", if me.best_hand.is_empty() { "—".into() } else { me.best_hand.clone() }),
        ];
        section(ui, "Your numbers");
        egui::Grid::new("poker-stats").num_columns(2).spacing(vec2(40.0, 8.0)).show(ui, |ui| {
            for (k, v) in stats {
                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    ui.label(RichText::new(k).color(theme::MUTED()));
                });
                ui.label(RichText::new(v).font(theme::bold_font(14.0)).color(theme::TEXT()));
                ui.end_row();
            }
        });
        section(ui, &format!("Achievements · {} of {}", me.achievements.len(), ACHIEVEMENTS.len()));
        let cols = ((ui.available_width() - 56.0) / 250.0).floor().max(1.0) as usize;
        for row in ACHIEVEMENTS.chunks(cols) {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                for a in row {
                    let got = me.achievements.iter().any(|x| x == a.id);
                    let (r, resp) = ui.allocate_exact_size(vec2(240.0, 58.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, theme::r(10), if got { theme::ELEV2() } else { theme::ELEV() });
                    if got {
                        p.rect_stroke(r, theme::r(10), Stroke::new(1.5f32, theme::OWNER()), StrokeKind::Inside);
                    }
                    let ic = Rect::from_center_size(r.left_center() + vec2(24.0, 0.0), vec2(22.0, 22.0));
                    crate::icons::star(p, ic, if got { theme::OWNER() } else { theme::DIM() }, got);
                    p.text(r.left_top() + vec2(46.0, 14.0), egui::Align2::LEFT_TOP, a.name, theme::bold_font(13.5), if got { theme::TEXT() } else { theme::MUTED() });
                    p.text(r.left_top() + vec2(46.0, 34.0), egui::Align2::LEFT_TOP, format!("+{} XP", a.xp), theme::font(11.5), theme::DIM());
                    resp.on_hover_text(a.about);
                    ui.add_space(8.0);
                }
            });
            ui.add_space(8.0);
        }
        if self.plays_as(s).is_some() {
            section(ui, "Who you play as");
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                let w = (ui.available_width() - 28.0).clamp(300.0, 560.0);
                self.who_i_am(ui, s, w);
            });
            ui.add_space(12.0);
        }
        section(ui, "Looks · unlocked by playing, never bought");
        for (kind, title) in [(Kind::Felt, "Table felt"), (Kind::CardBack, "Card back"), (Kind::Chips, "Chips"), (Kind::Frame, "Picture frame")] {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new(title).font(theme::bold_font(13.0)).color(theme::MUTED()));
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_space(28.0);
                for c in COSMETICS.iter().filter(|c| c.kind == kind) {
                    let have = me.unlocked.iter().any(|u| u == c.id);
                    let on = [&me.felt, &me.card_back, &me.chip_set, &me.frame].iter().any(|x| x.as_str() == c.id);
                    let (r, resp) = ui.allocate_exact_size(vec2(118.0, 96.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, theme::r(10), theme::ELEV());
                    if on {
                        p.rect_stroke(r, theme::r(10), Stroke::new(2.0f32, theme::EMBER()), StrokeKind::Inside);
                    }
                    let sw = Rect::from_center_size(r.center() + vec2(0.0, -12.0), vec2(56.0, 48.0));
                    match kind {
                        Kind::Felt => {
                            let (a, b) = table::felt_colors(c.id);
                            p.rect_filled(sw, theme::r(22), b);
                            p.rect_filled(sw.shrink(8.0), theme::r(16), a);
                        }
                        Kind::CardBack => cards::back(p, Rect::from_center_size(sw.center(), vec2(34.0, 48.0)), c.id),
                        Kind::Chips => cards::pile(p, sw.center() + vec2(0.0, 18.0), 1630, 9.0, c.id),
                        Kind::Frame => {
                            p.circle_filled(sw.center(), 20.0, theme::ELEV2());
                            p.circle_stroke(sw.center(), 22.0, Stroke::new(4.0f32, table::frame_color(c.id).unwrap_or(theme::LINE())));
                        }
                    }
                    p.text(pos2(r.center().x, r.bottom() - 18.0), egui::Align2::CENTER_CENTER, c.name, theme::font(12.0), if have { theme::TEXT() } else { theme::DIM() });
                    if !have {
                        p.rect_filled(r, theme::r(10), Color32::from_black_alpha(110));
                        crate::icons::lock(p, Rect::from_center_size(sw.center(), vec2(18.0, 18.0)), theme::MUTED());
                    }
                    let tip = if have { format!("{}: click to use it", c.name) } else { format!("{}: {}", c.name, c.unlock.describe()) };
                    if resp.on_hover_text(tip).clicked() && have {
                        self.engine.poker(&s.key, ToServer::Equip { id: c.id.into() });
                    }
                }
            });
            ui.add_space(10.0);
        }
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.checkbox(&mut self.poker.four_color, "Four-color deck (clubs green, diamonds blue)");
            ui.add_space(20.0);
            let mut show = !self.poker.hide_odds;
            ui.checkbox(&mut show, "Hand strength meter (my chance of winning)");
            self.poker.hide_odds = !show;
            ui.add_space(20.0);
            if s.has(pyr_proto::control::CASINO_013_FEATURE) {
                let mut muck = self.engine.auto_muck();
                if ui.checkbox(&mut muck, "Auto-muck").on_hover_text("At a showdown, a hand of yours that can't win goes in face down instead of being shown. You can still show it after the hand.").changed() {
                    self.engine.set_auto_muck(muck);
                }
                ui.add_space(20.0);
            }
            let mut talk = !self.poker.bots_quiet;
            ui.checkbox(&mut talk, "Bots' table talk").on_hover_text("Bots say a word now and then: trash talk, mostly friendly, sometimes with teeth. Only ever about what everyone saw happen.");
            self.poker.bots_quiet = !talk;
        });
    }

    fn new_table_dialog(&mut self, ctx: &egui::Context, s: &ServerView) {
        let Some(mut n) = self.poker.new_table.clone() else { return };
        let mut open = true;
        let mut create = false;
        // (Measured off 0.13.28: `newtable.rs`.)
        egui::Window::new("New table").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new("Name").color(theme::MUTED()));
            ui.add(egui::TextEdit::singleline(&mut n.name).char_limit(40).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Game").color(theme::MUTED()));
                ui.selectable_value(&mut n.variant, Variant::Holdem, "Texas Hold'em");
                ui.selectable_value(&mut n.variant, Variant::Omaha, "Omaha");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Betting").color(theme::MUTED()));
                ui.selectable_value(&mut n.limit, Limit::NoLimit, "No Limit");
                ui.selectable_value(&mut n.limit, Limit::PotLimit, "Pot Limit");
                ui.selectable_value(&mut n.limit, Limit::FixedLimit, "Limit");
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Blinds").color(theme::MUTED()));
                for (i, (sb, bb)) in newtable::STAKES[..newtable::HIGH].iter().enumerate() {
                    ui.selectable_value(&mut n.stakes, i, newtable::blinds_text(*sb, *bb));
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("High roller").color(Color32::from_rgb(0xf0, 0xc0, 0x4a)));
                for (i, (sb, bb)) in newtable::STAKES.iter().enumerate().skip(newtable::HIGH) {
                    ui.selectable_value(&mut n.stakes, i, newtable::blinds_text(*sb, *bb));
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Seats").color(theme::MUTED()));
                for k in [2, 4, 6, 9] {
                    // (Other seats, other bots: they start again.)
                    if ui.selectable_value(&mut n.seats, k, k.to_string()).changed() {
                        n.bots = vec![None; k];
                    }
                }
            });
            // The bots, seat by seat, on a picture of the table.
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 292.0), Sense::hover());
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
            match newtable::picture(ui, area, &n.bots, &format!("{} · {}", n.name.trim(), newtable::blinds_text(sb, bb))) {
                Some(newtable::Click::Seat(i)) => {
                    let level = n.bots[i].as_ref().map(|b| b.level).unwrap_or(Level::Regular);
                    n.picker = Some(newtable::Picker { seat: i, level });
                }
                Some(newtable::Click::Remove(i)) => n.bots[i] = None,
                None => {}
            }
            let b = BuyIn::default();
            ui.label(RichText::new(format!("Sit down with {} to {} chips ({} to {} big blinds). Bots leave their seats to people who join; you can add or take them away at the table.", chips_text(b.min_bb * bb), chips_text(b.max_bb * bb), b.min_bb, b.max_bb)).size(12.5).color(theme::DIM()));
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(theme::primary_button("Create table")).clicked() {
                    create = true;
                }
            });
        });
        // Which bot, for the seat clicked (the others' bots can't sit twice).
        if let Some(mut pk) = n.picker.clone() {
            let taken: Vec<String> = n.bots.iter().enumerate().filter(|(i, _)| *i != pk.seat).filter_map(|(_, b)| b.as_ref()?.who.clone()).collect();
            match newtable::which_bot(ctx, &mut pk, &taken, s) {
                Some(Some(pick)) => {
                    n.bots[pk.seat] = Some(pick);
                    n.picker = None;
                }
                Some(None) => n.picker = None,
                None => n.picker = Some(pk),
            }
        }
        if create {
            self.make_table(s, &n);
            self.poker.new_table = None;
            return;
        }
        self.poker.new_table = if open { Some(n) } else { None };
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(28.0);
        ui.label(RichText::new(title).font(theme::bold_font(16.0)).color(theme::TEXT()));
    });
    ui.add_space(6.0);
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
