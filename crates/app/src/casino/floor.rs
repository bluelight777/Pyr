//! The casino floor: the house's games, in chapters (0.13.2). The Bonfire and the Phoenix
//! Jackpot climbing, wins as they happen, a bar to jump to each chapter, then the chapters:
//! Slots (Pyr Sevens, Ember Dragon and Reel Row's twelve), Poker (its tables, Bomb Pots, Pyr
//! Friday Night and tournaments), Table games and Pyr Originals. Each game is a tile like
//! Stake's (0.13.4): its name big in its own lettering, the studio under it, how many are
//! playing it right now and my best win under the tile, what it pays back on pointing at it.
//! All of it as 0.13.28 draws it, measured off its screen. The art is Meshy's (`casino::pics`).

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, RichText, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_poker::casino::{Game, reels as rr, show as rules};

use super::games_menu::Chapter;
use super::reel_themes::THEMES;
use super::{col, lobby, look};
use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

/// "3d 4h", "2h 05m", "12m": how long until.
pub fn until(ms: u64) -> String {
    let now = pyr_proto::now_ms().max(0) as u64;
    let left = ms.saturating_sub(now) / 1000;
    let (d, h, m) = (left / 86_400, left % 86_400 / 3600, left % 3600 / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

/// What a tile on the floor opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Opens {
    Game(Game),
    Machine(u8),
    /// A poker table; a new one (its window).
    Table(pyr_poker::net::TableId),
    NewTable,
}

/// A game's tile: its picture, its name as lettered on the tile, the studio, its badges, what it pays back, and what it is (on
/// hovering).
struct Card {
    opens: Opens,
    /// Its statistics key (who's playing it, my best win).
    key: String,
    art: String,
    badges: Vec<(&'static str, Color32)>,
    rtp: String,
    pitch: String,
}

const WHEEL: Color32 = Color32::from_rgb(0x8a, 0x5a, 0xff);
const NEW: Color32 = Color32::from_rgb(0x3a, 0xd0, 0x8a);
/// The players line's dot: gray while nobody's playing, green while someone is.
const SOMEONE: Color32 = Color32::from_rgb(0x3a, 0xe0, 0x7a);

/// "RTP 99.00%": what a game pays back (a slot's by design; the others' with the best bets).
fn rtp_line(key: &str, g: Game) -> String {
    let bp = pyr_poker::casino::slot_rtp_bp(key).unwrap_or(10_000u32.saturating_sub(g.house_edge_bp() as u32));
    format!("RTP {}", super::info::percent_bp(bp))
}

fn game_card(g: Game, art: &str, badges: Vec<(&'static str, Color32)>) -> Card {
    Card { opens: Opens::Game(g), key: g.id().to_string(), art: art.into(), badges, rtp: rtp_line(g.id(), g), pitch: g.pitch().into() }
}

/// That name on one line. (A word that's in two only because its tile is narrow is whole on it.)
pub(super) fn named(art: &str) -> String {
    let lines = lettering(art).0;
    if art == "tile-frost" { lines.concat() } else { lines.join(" ") }
}

/// A game's name on its tile, as 0.13.28 letters it: its lines, its display font (by its
/// picture's name), and the studio under it.
pub(super) fn lettering(art: &str) -> (&'static [&'static str], &'static str, &'static str) {
    const PYR: &str = "PYR ORIGINALS";
    const CHIMBITA: &str = "CHIMBITA GAMES";
    match art {
        "tile-sevens" => (&["PYR", "SEVENS"], "barlow-black", PYR),
        "tile-dragon" => (&["EMBER", "DRAGON"], "anton", PYR),
        "tile-zeus" => (&["ZEUS", "ON TILT"], "anton", PYR),
        "tile-candy" => (&["CANDY", "QUAKE"], "squada", PYR),
        "tile-mole" => (&["MOLE", "MONEY"], "fjalla", PYR),
        "tile-fish" => (&["FISH &", "CHIPS"], "bebas", PYR),
        "tile-ronin" => (&["NEON", "RONIN"], "archivo-black", PYR),
        "tile-lives" => (&["NINE", "LIVES"], "anton", PYR),
        "tile-frost" => (&["FROST", "BEARD"], "archivo-black", PYR),
        "tile-light" => (&["LAST", "LIGHT"], "barlow-black", PYR),
        "tile-double" => (&["DOUBLE", "TROUBLE"], "squada", PYR),
        "tile-moon" => (&["TO THE", "MOON"], "barlow-black", PYR),
        "tile-high" => (&["HIGH", "NOTE"], "anton", PYR),
        "tile-grind" => (&["THE DAILY", "GRIND"], "fjalla", PYR),
        "tile-sticky" => (&["STICKY", "FINGERS"], "squada", PYR),
        "tile-asgard" => (&["FORTUNE OF", "ASGARD"], "archivo-black", PYR),
        "tile-garden" => (&["ROCK", "GARDEN"], "archivo-black", PYR),
        "tile-ember" => (&["EMBER", "DRAGON"], "anton", PYR),
        "tile-bluff" | "tile-bluff-own" => (&["PYR", "SEVENS"], "barlow-black", PYR),
        "reels-scoville-tile" => (&["SCOVILLE", "SLOTS"], "anton", CHIMBITA),
        "reels-deepsea-tile" => (&["DEEP SEA", "TREASURE"], "bebas", CHIMBITA),
        "reels-cosmic-tile" => (&["COSMIC", "JACKPOT"], "barlow-black", CHIMBITA),
        "reels-sugar-tile" => (&["SUGAR", "RUSH"], "squada", CHIMBITA),
        "reels-goldrush-tile" => (&["GOLD RUSH"], "fjalla", CHIMBITA),
        "reels-neon-tile" => (&["NEON", "NIGHTS"], "archivo-black", CHIMBITA),
        "reels-tomb-tile" => (&["TOMB", "OF RA"], "anton", CHIMBITA),
        "reels-frost-tile" => (&["FROSTBITE", "FORTUNE"], "bebas", CHIMBITA),
        "reels-cauldron-tile" => (&["MOONLIT", "CAULDRON"], "barlow-black", CHIMBITA),
        "reels-hoard-tile" => (&["DRAGON'S", "HOARD"], "squada", CHIMBITA),
        "reels-grind-tile" => (&["THE DAILY", "GRIND"], "fjalla", CHIMBITA),
        "reels-cabaret-tile" => (&["STARLIGHT", "CABARET"], "archivo-black", CHIMBITA),
        "tile-blackjack" => (&["BLACKJACK"], "bebas", PYR),
        "tile-roulette" => (&["ROULETTE"], "squada", PYR),
        "tile-baccarat" => (&["BACCARAT"], "barlow-black", PYR),
        "tile-craps" => (&["CRAPS"], "fjalla", PYR),
        "tile-plinko" => (&["PLINKO"], "anton", PYR),
        "tile-dice" => (&["DICE"], "fjalla", PYR),
        "tile-keno" => (&["KENO"], "fjalla", PYR),
        "tile-domino" => (&["DOMINÓ", "CUBANO"], "archivo-black", PYR),
        _ => (&[], "anton", PYR),
    }
}

impl PyrApp {
    pub fn casino_floor(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        self.casino_open(s);
        // The casino's state again on coming back to the floor, and every 45 seconds on it
        // (who's playing what), as 0.13.28 asks.
        let now = ui.input(|i| i.time);
        let c = &mut self.poker.casino;
        if c.floor_drawn > 0.0 && (now - c.floor_drawn > 1.0 || now - c.floor_asked > 45.0) {
            self.engine.casino_open(&s.key, true);
            self.poker.casino.floor_asked = now;
        } else if c.floor_drawn == 0.0 {
            c.floor_asked = now;
        }
        self.poker.casino.floor_drawn = now;
        let w = (ui.available_width() - 56.0).max(320.0);
        // (Once the lobby's been up a moment: what's on the pages beside it.)
        if look::up_for(ui.ctx(), egui::Id::new("the lobby's posters")) > 1.2
            && let Some(me) = &s.poker.me
        {
            super::pages::soon(ui.painter(), w, (me.tier as usize).min(9));
        }
        // The slots: Pyr Sevens, then Ember Dragon and Reel Row's machines (on a server that has
        // them).
        let reel_row = s.has(pyr_proto::control::CASINO_012_FEATURE);
        let v13 = s.has(pyr_proto::control::CASINO_013_FEATURE);
        let remastered = s.has(pyr_proto::control::REMASTER_FEATURE);
        // (The ones made anew first, where the server plays them.)
        let mut slots: Vec<Card> = Vec::new();
        for (m, th) in super::show::here(s) {
            let key = pyr_poker::casino::reels_key(m);
            slots.push(Card {
                opens: Opens::Machine(m),
                art: tile(th.id),
                badges: vec![("NEW", NEW), (super::show::badge(th), col::EMBER)],
                rtp: rtp_line(&key, Game::Reels),
                key,
                pitch: format!("{} Up to {}× your bet.", th.pitch, chips_text(th.most)),
            });
        }
        if !super::show::made_anew(s, "sevens") {
            slots.push(game_card(Game::Slots, "tile-sevens", vec![("JACKPOT", col::EMBER)]));
        }
        if reel_row {
            if !super::show::made_anew(s, "dragon") {
                slots.push(game_card(Game::Dragon, "tile-dragon", if v13 { vec![("JACKPOTS", col::EMBER), ("BONUS BUY", NEW)] } else { vec![("JACKPOTS", col::EMBER), ("NEW", NEW)] }));
            }
            for (m, th) in THEMES.iter().enumerate().filter(|(_, th)| !super::show::made_anew(s, th.id)) {
                let mut badges = Vec::new();
                if remastered {
                    // Its feature and its reach (0.13.28's).
                    badges.push(super::rmshow::feature_badge(m as u8));
                    badges.push(top_badge(m as u8));
                } else if v13 {
                    // Its reach: how far its top prize goes, or its progressive jackpot.
                    badges.push(top_badge(m as u8));
                    badges.push(("BONUS BUY", NEW));
                } else if rr::bonus_kind(m as u8) == rr::BonusKind::Wheel {
                    badges.push(("WHEEL", WHEEL));
                }
                if badges.is_empty() {
                    badges.push(("NEW", NEW));
                }
                let key = pyr_poker::casino::reels_key(m as u8);
                slots.push(Card {
                    opens: Opens::Machine(m as u8),
                    art: format!("reels-{}-tile", th.id),
                    badges,
                    rtp: rtp_line(&key, Game::Reels),
                    key,
                    pitch: if remastered {
                        let (g, _) = pyr_poker::casino::reelrow::GAMES[m];
                        format!("{} {} Ante, a feature to buy, and its own mini game, the {g}. {}", th.tagline, super::rmshow::feature_words(m as u8).0, top_words(s, m as u8))
                    } else if v13 {
                        let (g, what) = pyr_poker::casino::reelrow::GAMES[m];
                        format!("{} 243 ways, and its own mini game, the {g}: {what} {}", th.tagline, top_words(s, m as u8))
                    } else {
                        format!("{} 243 ways, {}.", th.tagline, if rr::bonus_kind(m as u8) == rr::BonusKind::Wheel { "and a prize wheel" } else { "and a pick-and-dodge bonus" })
                    },
                });
            }
        }
        // (On a 0.12.0 server: tables with seats for people and bots; roulette's on 0.13.0.)
        let seats = |n: &'static str| if reel_row { vec![(n, col::GOLD_DARK)] } else { vec![] };
        let roulette_seats = if v13 { vec![("5 SEATS", col::GOLD_DARK)] } else { vec![] };
        let mut tables = Vec::new();
        // (Dominó Cubano, 0.13.11: where the server has its tables, first, as 0.13.28 has it.)
        if s.has(pyr_proto::control::DOMINO_FEATURE) {
            tables.push(game_card(Game::Domino, "tile-domino", vec![("PAIRS OR SOLO", col::GOLD_DARK)]));
        }
        tables.extend([
            game_card(Game::Blackjack, "tile-blackjack", seats("7 SEATS")),
            game_card(Game::Roulette, "tile-roulette", roulette_seats),
            game_card(Game::Baccarat, "tile-baccarat", seats("5 SEATS")),
            game_card(Game::Craps, "tile-craps", seats("5 SEATS")),
        ]);
        let mut originals = Vec::new();
        // (Plinko, 0.13.5: where the server has it, first.)
        if s.has(pyr_proto::control::PLINKO_FEATURE) {
            originals.push(game_card(Game::Plinko, "tile-plinko", vec![("10,000×", col::EMBER)]));
        }
        originals.extend([game_card(Game::Dice, "tile-dice", vec![]), game_card(Game::Keno, "tile-keno", vec![])]);
        let note = (!reel_row).then_some("Twelve more machines come when this server's Pyr is updated to 0.12.");
        // The Bonfire and the Phoenix, wins as they happen, and the way to each kind of game.
        self.heroes(ui, s, w);
        ui.add_space(lobby::GAP);
        if let Some(me) = s.poker.me.clone().filter(|_| lobby::across(w) < 4) {
            self.levels_row(ui, s, &me);
            ui.add_space(lobby::GAP);
        }
        self.quick_row(ui, s, w);
        ui.add_space(lobby::GAP);
        self.live_wins(ui, s, w);
        ui.add_space(lobby::GAP);
        let poker = 3 + usize::from(s.has(pyr_proto::control::BOUNTY_POKER_FEATURE));
        self.chapter_bar(ui, [poker, slots.len(), tables.len(), originals.len()]);
        ui.add_space(26.0);
        // Poker, like every other game here: its tables, Bomb Pots and tournaments.
        self.chapter_head(ui, w, Chapter::Poker, "Cash tables, sit & go and tournaments, with friends and bots");
        ui.add_space(14.0);
        // (0.16.29: who I play as, where the server's Pyr knows them)
        if self.plays_as(s).is_some() {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                self.who_i_am(ui, s, w);
            });
            ui.add_space(18.0);
        }
        self.poker_sections(ui, s);
        ui.add_space(30.0);
        self.chapter(ui, s, w, Chapter::Slots, &format!("{} game{}, and every one pays back about 99%", slots.len(), if slots.len() == 1 { "" } else { "s" }), &slots, note);
        ui.add_space(22.0);
        self.chapter(ui, s, w, Chapter::Tables, "Dealt and rolled by the house, checked by your Pyr", &tables, None);
        ui.add_space(22.0);
        self.chapter(ui, s, w, Chapter::Originals, "Quick games: pick your odds", &originals, None);
        ui.add_space(20.0);
        if foot(ui, w, self.poker.casino.store.here) {
            self.poker.casino.fairness_open = true;
        }
    }

    /// Wins as they happen, scrolling by (smoothly: see `text_exact`).
    fn live_wins(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32) {
        let c = &s.poker.casino;
        // (Its own clock stops while Pyr's behind another window: the line does too, and nothing's drawn for it.)
        let (time, moves) = (self.ui.anim_clock, self.ui.anim_on);
        let t = time as f32;
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, 48.0), Sense::hover());
            let p = ui.painter();
            if look::off(p, r, 4.0) {
                return;
            }
            let line = lobby::ticker(p, r, "LIVE WINS", t);
            let clip = p.with_clip_rect(line);
            // (Nobody's told of a win on a slot that's closed.)
            let wins: Vec<_> = c.big_wins.iter().filter(|b| !super::show::closed(s, &b.key)).take(12).collect();
            if wins.is_empty() {
                clip.text(line.left_center(), Align2::LEFT_CENTER, "The board is all yours tonight. Be its first big win.", theme::font(15.0), col::MUTED);
            } else {
                let items: Vec<String> = wins.iter().map(|b| format!("{} won {} {}", b.name, chips_text(b.paid), super::cheer::where_and_what(b))).collect();
                // (A star after each, the last too: where the line comes round again looks like
                // anywhere else.)
                const SEP: &str = "      ★      ";
                let text = items.join(SEP) + SEP;
                let galley = clip.layout_no_wrap(text, theme::bold_font(15.5), col::GOLD2);
                let span = galley.size().x.max(1.0);
                // Where it's got to, worked out in full (a long-open Pyr's clock is too big for
                // an f32 to keep the fractions of a pixel), and as many times round as it takes
                // to fill the line. Its height on a whole pixel: only across does it move.
                let x = line.left() - ((time * 55.0) % span as f64) as f32;
                let ppp = ui.ctx().pixels_per_point();
                let y = ((line.center().y - galley.size().y / 2.0) * ppp).round() / ppp;
                let times = (line.width() / span).ceil() as usize + 1;
                for k in 0..times {
                    super::text_exact(&clip, pos2(x + k as f32 * span, y), &galley, col::GOLD2);
                }
                // Every frame (in step with the screen), not every so often.
                if moves {
                    ui.ctx().request_repaint();
                }
            }
        });
    }

    /// A kind of game: its heading, then its posters, each row filling the page (a short one has wider posters).
    #[allow(clippy::too_many_arguments)]
    fn chapter(&mut self, ui: &mut egui::Ui, s: &ServerView, w: f32, c: Chapter, sub: &str, cards: &[Card], note: Option<&str>) {
        self.chapter_head(ui, w, c, sub);
        ui.add_space(14.0);
        let gap = lobby::GAP;
        let most = (((w + gap) / (204.0 + gap)).floor() as usize).clamp(2, 8);
        let ch = ((w - gap * (most - 1) as f32) / most as f32 * 4.0 / 3.0).min(350.0);
        let mut left = cards;
        for n in lobby::rows(cards.len(), most) {
            let (row, rest) = left.split_at(n);
            left = rest;
            let cw = (w - gap * (n - 1) as f32) / n as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(lobby::SIDE);
                for (k, card) in row.iter().enumerate() {
                    if k > 0 {
                        ui.add_space(gap);
                    }
                    self.floor_card(ui, s, card, vec2(cw, ch), c.color());
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        if let Some(n) = note {
            ui.horizontal(|ui| {
                ui.add_space(lobby::SIDE);
                ui.label(RichText::new(n).color(col::MUTED).size(14.5));
            });
            ui.add_space(8.0);
        }
    }

    /// A game's poster: its picture, what it has, its name; pointed at, the way in, and what it pays back.
    fn floor_card(&mut self, ui: &mut egui::Ui, s: &ServerView, card: &Card, size: egui::Vec2, colour: Color32) {
        let ctx = ui.ctx().clone();
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        let p = ui.painter().clone();
        if look::off(&p, r, 40.0) {
            // (Off the page: not worked out. Its picture's got ready, so it's there when it's scrolled to: at once while it's near, and once the lobby's
            // been up a moment wherever it is.)
            if !look::off(&p, r, 500.0) || look::up_for(&ctx, egui::Id::new("the lobby's posters")) > 1.2 {
                lobby::poster_ready(&p, r, poster(&card.art));
            }
            return;
        }
        let (r, lift) = lobby::poster(&p, &ctx, &resp, r, poster(&card.art), colour);
        let at = look::tags(&p, r.min + vec2(10.0, 10.0), r.right() - 8.0, card.badges.iter().map(|(b, colour)| (b.as_ref(), *colour)));
        // Who's playing it now (from the server), if anybody is.
        let n = s.poker.casino.playing.get(&card.key).copied().unwrap_or(0);
        if n > 0 {
            playing(&p, r, at, n);
        }
        // Its name in its own lettering: as big as its lines leave it, at the poster's foot, the studio under it.
        let studio = lettering(&card.art).2;
        let ss = (r.height() * 0.032).clamp(8.5, 10.5);
        let top = name_on(&p, r, &card.art, 24.0);
        // (A jackpot that grows is on its card as it stands, at the bet I'd play it with.)
        if let (Some(top), Opens::Machine(rules::ASGARD)) = (top, card.opens) {
            let bet = self.poker.casino.show.bet;
            let since = s.poker.casino.pots.get(&(rules::ASGARD, bet)).copied().unwrap_or_default();
            grand(&p, r, top, rules::asgard::prizes(bet, since)[2]);
        }
        let mut job = egui::text::LayoutJob::default();
        job.append(studio, 0.0, egui::TextFormat { font_id: theme::display_font("barlow", ss), color: Color32::from_gray(200), extra_letter_spacing: ss * 0.16, ..Default::default() });
        let g = p.layout_job(job);
        p.galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 14.0 - g.size().y / 2.0), g, Color32::from_gray(200));
        // Pointed at: play, what it pays back, and my best win at it.
        let mark = r.center() - vec2(0.0, r.height() * 0.12);
        lobby::play_mark(&p, mark, lift);
        if lift > 0.01 {
            let mut line = card.rtp.clone();
            if let Some(st) = s.poker.casino.stats.get(&card.key).filter(|st| st.best_win > 0) {
                line += &format!(" · your best +{}", crate::poker::cards::chips_short(st.best_win));
            }
            let g = p.layout_no_wrap(line, theme::bold_font(13.5), col::GOLD2);
            let back = Rect::from_center_size(mark + vec2(0.0, 44.0), g.size() + vec2(16.0, 7.0));
            p.rect_filled(back, CornerRadius::same(10), Color32::from_black_alpha((170.0 * lift) as u8));
            p.galley(back.center() - g.size() / 2.0, g.clone(), col::GOLD2.gamma_multiply(lift));
        }
        if resp.on_hover_text(&card.pitch).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.floor_opens(s, card.opens);
        }
    }

    /// Goes where a card on the lobby goes.
    pub(super) fn floor_opens(&mut self, s: &ServerView, o: Opens) {
        match o {
            Opens::Game(g) => self.poker.casino.game = Some(g),
            Opens::Machine(m) => {
                self.reels_open(m);
                self.row_open(m);
            }
            Opens::Table(id) => self.open_table(&s.key, id),
            Opens::NewTable => self.start_a_table(s),
        }
    }
}

/// A game's name on its picture in its own lettering, as big as its lines leave it, `foot` over the picture's lower edge. Where it begins, if it has any.
pub(super) fn name_on(p: &egui::Painter, r: Rect, art: &str, foot: f32) -> Option<f32> {
    let (lines, family, _) = lettering(art);
    if lines.is_empty() {
        return None;
    }
    let base = r.height() * if lines.len() > 1 { 0.135 } else { 0.19 };
    let widest = lines.iter().map(|l| p.layout_no_wrap(l.to_string(), theme::display_font(family, base), Color32::PLACEHOLDER).size().x).fold(0.0f32, f32::max);
    let size = if widest > r.width() * 0.85 { base * r.width() * 0.85 / widest } else { base };
    let last = r.bottom() - foot - 0.47 * size;
    for (i, line) in lines.iter().enumerate() {
        let y = last - 0.94 * size * (lines.len() - 1 - i) as f32;
        look::metal(p, pos2(r.center().x, y), Align2::CENTER_CENTER, line, theme::display_font(family, size), &look::PEARL, 0.0, None);
    }
    Some(last - 0.94 * size * (lines.len() - 1) as f32 - 0.47 * size)
}

/// A jackpot as it stands, on a plate over a game's name (that begins at `foot`): it counts up as it grows.
fn grand(p: &egui::Painter, r: Rect, foot: f32, much: u64) {
    let h = (r.height() * 0.098).clamp(22.0, 36.0);
    let seen = p.ctx().animate_value_with_time(egui::Id::new("the Grand on its card"), much as f32, 0.9);
    let text = chips_text(if seen == much as f32 { much } else { seen as u64 });
    let (small, big) = (theme::bold_font(h * 0.40), theme::bold_font(h * 0.66));
    let wide = |t: &str, f: &egui::FontId| p.layout_no_wrap(t.into(), f.clone(), Color32::PLACEHOLDER).size().x;
    let (a, gap, b) = (wide("GRAND", &small), h * 0.30, wide(&chips_text(much), &big));
    let plate = Rect::from_center_size(pos2(r.center().x, foot - 0.5 * h - r.height() * 0.012), vec2((a + gap + b + h * 0.95).min(r.width() - 16.0), h));
    look::shadow(p, plate, h * 0.3, 0.5);
    look::fill(p, plate, h * 0.3, 1, |_, y| crate::theme::mix(Color32::from_rgb(34, 62, 140), Color32::from_rgb(10, 20, 58), y));
    look::gold_rim(p, plate, h * 0.3, (h * 0.055).max(1.5), 0.75);
    let x = plate.center().x - (a + gap + b) / 2.0;
    p.text(pos2(x, plate.center().y), Align2::LEFT_CENTER, "GRAND", small, col::GOLD2);
    look::metal(p, pos2(x + a + gap, plate.center().y), Align2::LEFT_CENTER, &text, big, &look::GOLD, 0.0, None);
}

/// The lobby's last words, `w` wide and on as many lines as that takes: what its chips are, and that every round's checked. Whether how it is gets asked.
/// (In a small window they ran off the page.)
fn foot(ui: &mut egui::Ui, w: f32, store: bool) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(28.0);
        ui.vertical(|ui| {
            ui.set_max_width(w);
            let said = |ui: &mut egui::Ui| {
                ui.label(RichText::new(format!("{} Every round is checked by your own Pyr.", super::store::only_play(store))).color(col::MUTED).size(14.5));
                ui.link(RichText::new("How?").color(col::GOLD).size(14.5)).clicked()
            };
            ui.horizontal_wrapped(said).inner
        })
        .inner
    })
    .inner
}

/// How many are playing a game now, at its poster's right: beside what else is on it, that ends at `at`, or under that.
pub(super) fn playing(p: &egui::Painter, r: Rect, at: egui::Pos2, n: u32) {
    let g = p.layout_no_wrap(format!("{n} playing"), theme::bold_font(12.5), Color32::WHITE);
    let w = g.size().x + 26.0;
    let y = if at.x + w > r.right() - 8.0 { at.y + 24.0 } else { at.y };
    let tag = Rect::from_min_size(pos2(r.right() - 10.0 - w, y), vec2(w, 19.0));
    p.rect_filled(tag, CornerRadius::same(9), Color32::from_black_alpha(170));
    p.circle_filled(tag.left_center() + vec2(10.0, 0.0), 3.5, SOMEONE);
    p.galley(pos2(tag.left() + 18.0, tag.center().y - g.size().y / 2.0), g, Color32::WHITE);
}

/// A slot's tile, as it is in this casino. (Pyr Sevens has people of the cast at its party, in both its pictures: once one of them is out, the ones with only its own six at it are up. A tile's poster goes by the tile.)
pub(super) fn tile(id: &str) -> String {
    /// Who of the cast is in the usual two.
    const AT_THE_PARTY: [&str; 7] = ["lamplighter", "ronin", "astronaut", "witch", "diva", "shark", "dragon"];
    let cast = crate::poker::cast::here();
    let own = id == "bluff" && AT_THE_PARTY.iter().any(|k| cast.is_out(k));
    format!("tile-{id}{}", if own { "-own" } else { "" })
}

/// The poster of the game whose picture is `art`.
pub(super) fn poster(art: &str) -> &'static str {
    match art {
        "tile-sevens" => "poster-sevens",
        "tile-dragon" => "poster-dragon",
        "tile-zeus" => "poster-zeus",
        "tile-candy" => "poster-candy",
        "tile-mole" => "poster-mole",
        "tile-fish" => "poster-fish",
        "tile-ronin" => "poster-ronin",
        "tile-lives" => "poster-lives",
        "tile-frost" => "poster-frostbeard",
        "tile-light" => "poster-light",
        "tile-double" => "poster-double",
        "tile-moon" => "poster-moon",
        "tile-high" => "poster-high",
        "tile-grind" => "poster-grinder",
        "tile-sticky" => "poster-sticky",
        "tile-asgard" => "poster-asgard",
        "tile-garden" => "poster-garden",
        "tile-ember" => "poster-ember",
        "tile-bluff" => "poster-bluff",
        "tile-bluff-own" => "poster-bluff-own",
        "reels-scoville-tile" => "poster-scoville",
        "reels-deepsea-tile" => "poster-deepsea",
        "reels-cosmic-tile" => "poster-cosmic",
        "reels-sugar-tile" => "poster-sugar",
        "reels-goldrush-tile" => "poster-goldrush",
        "reels-neon-tile" => "poster-neon",
        "reels-tomb-tile" => "poster-tomb",
        "reels-frost-tile" => "poster-frost",
        "reels-cauldron-tile" => "poster-cauldron",
        "reels-hoard-tile" => "poster-hoard",
        "reels-grind-tile" => "poster-grind",
        "reels-cabaret-tile" => "poster-cabaret",
        "tile-blackjack" => "poster-blackjack",
        "tile-roulette" => "poster-roulette",
        "tile-baccarat" => "poster-baccarat",
        "tile-craps" => "poster-craps",
        "tile-domino" => "poster-domino",
        "tile-plinko" => "poster-plinko",
        "tile-dice" => "poster-dice",
        _ => "poster-keno",
    }
}

/// A Reel Row machine's reach, as a badge: its top prize's size, or its progressive jackpot.
fn top_badge(machine: u8) -> (&'static str, Color32) {
    use pyr_poker::casino::reelrow::{TOPS, Top};
    let gold = Color32::from_rgb(0xb8, 0x7a, 0x10);
    match TOPS[machine as usize].top {
        Top::Progressive => ("PROGRESSIVE", col::EMBER),
        Top::Fixed(500_000) => ("500,000×", Color32::from_rgb(0x8a, 0x2a, 0xd0)),
        Top::Fixed(50_000) => ("50,000×", gold),
        Top::Fixed(25_000) => ("25,000×", gold),
        Top::Fixed(20_000) => ("20,000×", gold),
        Top::Fixed(10_000) => ("10,000×", gold),
        Top::Fixed(7_500) => ("7,500×", gold),
        Top::Fixed(_) => ("5,000×", gold),
    }
}

/// A Reel Row machine's top prize, in words (its progressive jackpot's pool as it stands).
pub(super) fn top_words(s: &ServerView, machine: u8) -> String {
    use pyr_poker::casino::reelrow::{TOPS, Top};
    let t = &TOPS[machine as usize];
    let odds = 1_000_000_000 / t.per_billion.max(1) as u64;
    match t.top {
        Top::Fixed(x) => format!("Its top prize, {}: {}× the bet, at the end of 1 bonus in {}.", t.name, crate::poker::cards::chips_text(x), crate::poker::cards::chips_text(odds)),
        Top::Progressive => {
            let pool = s.poker.casino.row_pools.get(&machine).copied().unwrap_or(pyr_poker::casino::reelrow::POOL_SEED);
            format!(
                "Its progressive jackpot, {}: {} chips now (all of it at the biggest bet, its share at smaller ones), at the end of 1 bonus in {}; every round here adds to it.",
                t.name,
                crate::poker::cards::chips_text(pool),
                crate::poker::cards::chips_text(odds)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Shape, vec2};

    /// (0.18.1) Pyr Sevens has a second tile and a second poster, with nobody of the cast's on them: they're up as soon as one of those at its party is out, and only then; and its name's on them as on the first.
    #[test]
    fn whoevers_out_is_at_no_party_in_the_lobby() {
        assert_eq!(tile("bluff"), "tile-bluff");
        for who in crate::poker::cast::here().everybody().iter().map(|a| a.key).collect::<Vec<_>>() {
            crate::poker::cast::as_if_out(&[who]);
            let there = ["lamplighter", "ronin", "astronaut", "witch", "diva", "shark", "dragon"].contains(&who);
            assert_eq!(tile("bluff"), if there { "tile-bluff-own" } else { "tile-bluff" }, "{who}");
            assert_eq!(tile("ronin"), "tile-ronin");
        }
        crate::poker::cast::as_if_out(&[]);
        for art in ["tile-bluff", "tile-bluff-own"] {
            assert!(super::super::pics::there(art) && super::super::pics::there(poster(art)) && poster(art) != art, "{art}");
            assert_eq!((named(art), lettering(art)), (named("tile-bluff"), lettering("tile-bluff")));
        }
    }

    /// The lobby's last words are all on its page, however narrow that is.
    #[test]
    fn its_last_words_stay_on_the_page() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for wide in [380.0f32, 600.0, 648.0, 760.0, 1290.0, 1900.0] {
            for store in [false, true] {
                let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(wide, 400.0))), max_texture_side: Some(8192), ..Default::default() };
                let draw = |ctx: &egui::Context| {
                    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| foot(ui, wide - 56.0, store));
                };
                let _ = ctx.run(input(), draw);
                let out = ctx.run(input(), draw);
                let said: Vec<_> = out.shapes.iter().filter_map(|c| if let Shape::Text(t) = &c.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
                assert!(said.iter().any(|(t, _)| t.contains("your own Pyr")) && said.iter().any(|(t, _)| t == "How?"), "{said:?}");
                for (t, r) in &said {
                    assert!(r.left() >= 27.0 && r.right() <= wide - 27.0, "{wide}: {t:?} at {r:?}");
                }
            }
        }
    }
}
