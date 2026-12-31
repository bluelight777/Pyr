//! Pyr Casino's control room (0.13.5), as 0.13.28 has it, for the Owner of the Game and whoever
//! they let in: the casino at a glance; every player, to look up and give or take chips; the
//! whole chips log (and a spreadsheet of it); a word to everyone in the casino; and who else may
//! open it. Everything that moves a chip is in the log.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_engine::poker_sfx::Cue;
use pyr_poker::avatars::{self, Avatar};
use pyr_poker::{levels, roster};
use pyr_poker::net::{CmsOverview, CmsPlayer, CmsReq, StaffLog, ToServer};

use super::cards::{chips_short, chips_text, count};
use super::own::Making;
use super::staff::typed_chips;
use crate::app::{Act, PyrApp};
use crate::casino::levels::{crest, tier_color};
use crate::casino::lobby::{self, GAP, SIDE, fitted};
use crate::casino::pages::{room, side_by_side, stripe};
use crate::casino::{col, look};
use crate::theme;

// 0.13.28's colors, read off its control room. (The rest of it's in the casino's look since 0.16.29.)
const BLUE: Color32 = Color32::from_rgb(0x6a, 0xa8, 0xff);
const GOLD: Color32 = Color32::from_rgb(0xff, 0xe2, 0x9a);
const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x2a);
const GREEN: Color32 = Color32::from_rgb(0x3a, 0xe0, 0x7a);
const RAKE: Color32 = Color32::from_rgb(0xd8, 0x3a, 0x4a);
const FRIDAY: Color32 = Color32::from_rgb(0x9f, 0xc0, 0xff);
const PHOENIX: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2a);
const PURPLE: Color32 = Color32::from_rgb(0x9a, 0x6a, 0xf0);
const TOOK: Color32 = Color32::from_rgb(0xff, 0x6a, 0x6a);
const WON: Color32 = Color32::from_rgb(0x6a, 0xe8, 0x8a);
const TAKE_NOW: Color32 = Color32::from_rgb(0xb0, 0x20, 0x2a);

/// The most of the log shown at once (the download has it all).
const LOG_SHOWN: usize = 500;

/// The control room's pages.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum CmsPage {
    #[default]
    Overview,
    Players,
    Log,
    Announce,
    Face,
    Cast,
    Access,
}

/// Which of the cast its list has.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum CastShow {
    #[default]
    Everybody,
    In,
    Out,
    /// Whoever's been added here.
    Added,
}

/// How long somebody's shown as I've just asked for them to be, taken out or put back, till the server's said so.
const CAST_SOON: Duration = Duration::from_secs(4);
/// The colour of what goes with somebody: the slot they host.
pub(super) const SLOT: Color32 = Color32::from_rgb(0xff, 0xb4, 0x5e);

/// What goes with somebody who's taken out, besides themselves: the slot they host.
pub(super) fn goes_too(who: &Avatar) -> Option<String> {
    slot_of(who.key).map(|slot| format!("Hosts {slot}. Taken out, their slot closes for everybody till they're put back."))
}

fn slot_of(key: &str) -> Option<&'static str> {
    let id = roster::hosts(key)?;
    pyr_poker::casino::show::MACHINES.iter().find(|m| m.id == id).map(|m| m.name)
}

/// The pages there are here: who has the front seat, and who's in the cast, only where the server keeps it.
fn pages(s: &ServerView) -> Vec<(CmsPage, &'static str)> {
    let mut all = vec![(CmsPage::Overview, "Overview"), (CmsPage::Players, "Players"), (CmsPage::Log, "Chips log"), (CmsPage::Announce, "Announce")];
    if s.has(pyr_proto::control::FRONT_SEAT_FEATURE) {
        all.push((CmsPage::Face, "Front seat"));
    }
    if s.has(pyr_proto::control::CAST_FEATURE) {
        all.push((CmsPage::Cast, "Characters"));
    }
    all.push((CmsPage::Access, "Access"));
    all
}

/// The control room on screen.
#[derive(Default)]
pub struct CmsUi {
    pub page: CmsPage,
    /// The page last asked for (asked again when another opens, or something's been done).
    pub asked: Option<CmsPage>,
    /// Looking for a player: what's typed, what was last asked for, and when it was last typed
    /// (it's asked for a moment after the typing stops).
    pub query: String,
    pub query_sent: String,
    pub query_typed: Option<Instant>,
    /// The player picked, to give or take chips: their id; how many and the note for the log.
    pub picked: Option<String>,
    pub amount: String,
    pub note: String,
    /// "Take N away now": clicked once, for N chips (a second click takes them).
    pub take_armed: Option<u64>,
    pub filter: String,
    /// What it finds: in the how manyeth log that's come, by which words, and which of its entries those are.
    found: Option<(u64, String, std::sync::Arc<[usize]>)>,
    /// A word to everyone in the casino, being written.
    pub text: String,
    /// Someone picked to let in.
    pub grant: Option<String>,
    /// The "done" lines already said.
    pub done_seen: usize,
    /// Which of the cast are listed; and whoever I've just taken out or put back, till the server's said so.
    pub cast_show: CastShow,
    cast_asked: Vec<(&'static str, bool, Instant)>,
    /// Whoever's being made for a casino's cast, or made anew: by its server and by their key there (nobody's, for somebody new). What's been begun is kept, whatever's looked at meanwhile.
    pub(super) drafts: HashMap<(String, String), Making>,
    /// Somebody who's just gone in, as they were written: shown whole as soon as the server's told of them.
    meet: Option<(roster::Own, Instant)>,
}

impl CmsUi {
    /// Another server's, on the page this one's on.
    pub(super) fn elsewhere(&mut self) -> CmsUi {
        CmsUi { page: self.page, cast_show: self.cast_show, drafts: std::mem::take(&mut self.drafts), ..Default::default() }
    }

    /// Which entries of the log the filter finds, by their places in it (`seq`: the how manyeth that's come). It's gone through once for each that comes and for each word that's typed. (Before 0.18.1 was out
    /// it was for every picture drawn, with each entry's time written out twice: there are ten thousand of them where a casino's been open for months.)
    fn finds(&mut self, log: &[StaffLog], seq: u64) -> std::sync::Arc<[usize]> {
        let words = self.filter.trim().to_lowercase();
        if let Some((of, by, found)) = &self.found && *of == seq && *by == words {
            return found.clone();
        }
        let now = chrono::Local::now();
        let has = |text: &str| text.to_lowercase().contains(&words);
        let is = |l: &StaffLog| words.is_empty() || has(&l.by) || has(&l.what) || has(&utc(l.at_ms)) || has(&by_my_clock(l.at_ms, now));
        let found: std::sync::Arc<[usize]> = (0..log.len()).filter(|i| is(&log[*i])).collect();
        self.found = Some((seq, words, found.clone()));
        found
    }

    /// Whether somebody's in the cast here: as the server says, or as I've only just asked.
    pub(super) fn in_the_cast(&self, s: &ServerView, key: &str) -> bool {
        self.cast_asked.iter().find(|(k, _, at)| *k == key && at.elapsed() < CAST_SOON).map_or(!s.poker.cast.is_out(key), |(_, on, _)| *on)
    }
}

/// Which log a download is: the staff page's or the control room's (they say it their own way).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFile {
    Staff,
    Chips,
}

impl LogFile {
    /// What goes in it, of the whole log: all of it from the control room, and from the staff's page all but who there is to play as ([`StaffLog::of_the_cast`]).
    fn of(self, mut log: Vec<StaffLog>) -> Vec<StaffLog> {
        log.retain(|l| self == LogFile::Chips || !l.of_the_cast());
        log
    }
}

/// When, as the log's spreadsheet has it: "2026-11-11 06:37:25" (UTC).
pub fn utc(at_ms: u64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(at_ms as i64).map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}

/// When, by one's own clock, as the page has it: "Dec 31, 12:51 AM", with the year where it isn't this one. (It had the spreadsheet's there, hours off.)
fn by_my_clock(at_ms: u64, now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::Datelike;
    let Some(t) = chrono::DateTime::from_timestamp_millis(at_ms as i64).map(|t| t.with_timezone(&chrono::Local)) else { return String::new() };
    t.format(if t.year() == now.year() { "%b %-d, %-I:%M %p" } else { "%b %-d, %Y, %-I:%M %p" }).to_string()
}

/// The log as a spreadsheet file (CSV), as 0.13.28 writes it: `When (UTC),By,What`, then a row
/// for each entry (newest first), every field quoted.
pub fn log_csv(log: &[StaffLog]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("When (UTC),By,What\r\n");
    for l in log {
        out.push_str(&format!("{},{},{}\r\n", q(&utc(l.at_ms)), q(&l.by), q(&l.what)));
    }
    out
}

/// The file's name: "Pyr staff log - Test Camp - 2026-11-11 06-37-40.csv" (the time UTC; what a
/// file name can't have in it, out of the server's name).
pub fn log_file_name(server: &str, now_ms: u64) -> String {
    let name: String = server.chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '-' } else { c }).collect();
    let name = name.trim().trim_end_matches('.');
    let when = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(now_ms as i64).map(|t| t.format("%Y-%m-%d %H-%M-%S").to_string()).unwrap_or_default();
    format!("Pyr staff log - {} - {when}.csv", if name.is_empty() { "Pyr" } else { name })
}

/// Saves the log in Downloads (where there's none, the temporary folder).
fn save_log(server: &str, log: &[StaffLog]) -> std::io::Result<PathBuf> {
    let dir = directories::UserDirs::new().and_then(|u| u.download_dir().map(|d| d.to_path_buf())).unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(log_file_name(server, pyr_proto::now_ms().max(0) as u64));
    std::fs::write(&path, log_csv(log))?;
    Ok(path)
}

/// A log entry's color: green for chips given, red for chips taken, blue for the rest.
fn log_color(what: &str) -> Color32 {
    if what.starts_with("gave") {
        GREEN
    } else if what.starts_with("took") {
        TOOK
    } else {
        BLUE
    }
}

/// A line of text with its capitals' middle at `y` (as egui sets Inter, it's the row's middle).
fn text(p: &egui::Painter, x: f32, y: f32, align: Align2, words: impl ToString, font: FontId, color: Color32) -> Rect {
    p.text(pos2(x, y), align, words, font, color)
}

/// What a card's of, over it.
fn caption(p: &egui::Painter, r: Rect, words: &str, color: Color32) {
    text(p, r.left() + 20.0, r.top() + 25.0, Align2::LEFT_CENTER, words, theme::display_font("bebas", 17.0), crate::casino::mix(color, Color32::WHITE, 0.2));
}

/// Something being waited for.
fn waiting(ui: &mut egui::Ui, words: &str) {
    room(ui, 60.0, |ui, r| {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, words, theme::font(16.5), col::MUTED);
    });
}

/// What's on a page of it that's egui's own (`look::dress`), in from its edges.
fn form(ui: &mut egui::Ui, inside: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(SIDE);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - SIDE).max(320.0));
            look::dress(ui);
            inside(ui);
        });
    });
}

/// So many of them in each row of at most `room`, as full as they get, `gap` between them.
fn in_rows(wide: &[f32], gap: f32, room: f32) -> Vec<usize> {
    let mut rows = vec![0];
    let mut x = 0.0;
    for w in wide {
        if *rows.last().unwrap() > 0 && x + gap + w > room {
            rows.push(0);
            x = 0.0;
        }
        x += w + if x > 0.0 { gap } else { 0.0 };
        *rows.last_mut().unwrap() += 1;
    }
    rows
}

/// How big somebody's card is on the list of the cast: so many in a row, as wide as fills it, and as tall as shows all of them well.
struct CastCard {
    cols: usize,
    fig: f32,
}

impl CastCard {
    fn across(w: f32) -> CastCard {
        let cols = ((w + GAP) / (184.0 + GAP)).floor().clamp(2.0, 8.0) as usize;
        let each = (w - (cols - 1) as f32 * GAP) / cols as f32;
        CastCard { cols, fig: (each * 1.5).clamp(276.0, 400.0).round() }
    }

    fn high(&self) -> f32 {
        // (Over their head, them, their name, three lines, and the button.)
        16.0 + self.fig + 12.0 + 24.0 + 57.0 + 8.0 + 50.0
    }
}

impl PyrApp {
    /// The control room's tab: it's asked for afresh.
    pub(crate) fn cms_opened(&mut self) {
        self.poker.cms.asked = None;
    }

    /// What the control room's page needs, asked for when it opens (and again when something's
    /// been done there); a look-up a moment after the typing stops.
    fn cms_ask(&mut self, s: &ServerView) {
        let c = &mut self.poker.cms;
        if c.asked != Some(c.page) {
            c.asked = Some(c.page);
            match c.page {
                CmsPage::Overview => self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Overview }),
                CmsPage::Players => {
                    c.query_sent = c.query.trim().to_string();
                    self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Players { query: c.query_sent.clone() } });
                }
                CmsPage::Log => self.engine.poker(&s.key, ToServer::StaffLogAll),
                CmsPage::Announce | CmsPage::Face | CmsPage::Cast => {}
                CmsPage::Access => self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Access }),
            }
        }
        if c.page == CmsPage::Players && c.query_typed.is_some_and(|t| t.elapsed().as_secs_f32() > 0.3) && c.query.trim() != c.query_sent {
            c.query_typed = None;
            c.query_sent = c.query.trim().to_string();
            self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Players { query: c.query_sent.clone() } });
        }
    }

    /// What the control room did, said in a toast (the server's words); the page is asked for
    /// again, its numbers having moved.
    pub(crate) fn cms_done(&mut self, s: &ServerView, acts: &mut Vec<Act>) {
        let done = &s.poker.cms.done;
        if done.is_empty() {
            self.poker.cms.done_seen = 0;
            return;
        }
        self.engine.take_cms_done(&s.key);
        if self.poker.cms.done_seen == done.len() {
            return;
        }
        self.poker.cms.done_seen = done.len();
        for d in done {
            acts.push(Act::Toast(d.clone(), false));
        }
        let c = &mut self.poker.cms;
        c.amount.clear();
        c.take_armed = None;
        c.asked = None;
        // (Who has the front seat comes with the lobby: that's asked for at once too.)
        self.poker.lobby_asked = None;
    }

    /// "Download the whole log": the whole log asked for, and saved when it comes.
    pub(crate) fn download_staff_log(&mut self, s: &ServerView, kind: LogFile) {
        self.poker.log_download = Some((s.key.clone(), s.poker.staff_log_seq, Instant::now(), kind));
        self.engine.poker(&s.key, ToServer::StaffLogAll);
    }

    /// The log asked for has come: saved in Downloads, said in a toast, its folder opened.
    pub(crate) fn staff_log_saved(&mut self, s: &ServerView, acts: &mut Vec<Act>) {
        let Some((key, seq, at, kind)) = self.poker.log_download.clone() else { return };
        if key != s.key {
            return;
        }
        if s.poker.staff_log_seq <= seq {
            // (Refused, or lost: the server's said why, if it could.)
            if at.elapsed().as_secs() >= 20 {
                self.poker.log_download = None;
            }
            return;
        }
        self.poker.log_download = None;
        let log = kind.of(s.poker.staff_log_all.clone().unwrap_or_default());
        match save_log(&s.name, &log) {
            Ok(path) => {
                let n = chips_text(log.len() as u64);
                let words = match kind {
                    LogFile::Staff => format!("Saved the staff log ({n} entries) in Downloads: {}", path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()),
                    LogFile::Chips => format!("Saved the chips log ({n} entries) in Downloads"),
                };
                acts.push(Act::Toast(words, false));
                crate::settings::show_in_folder(&path);
            }
            Err(e) => {
                let words = match kind {
                    LogFile::Staff => format!("Couldn't save the staff log: {e}"),
                    LogFile::Chips => format!("Couldn't save the log: {e}"),
                };
                acts.push(Act::Toast(words, true));
            }
        }
    }

    /// The casino's Control room (0.16.29: in the casino's look, as its other pages are).
    pub(crate) fn cms_page(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        // (It's left on the page it was on, and another server may not have that one.)
        if !pages(s).iter().any(|(p, _)| *p == self.poker.cms.page) {
            self.poker.cms.page = CmsPage::Overview;
        }
        self.cms_ask(s);
        self.cms_header(ui, s);
        ui.add_space(18.0);
        match self.poker.cms.page {
            CmsPage::Overview => self.cms_overview(ui, s),
            CmsPage::Players => self.cms_players(ui, s),
            CmsPage::Log => self.cms_log(ui, s),
            CmsPage::Announce => self.cms_announce(ui, s),
            CmsPage::Face => self.cms_face(ui, s),
            CmsPage::Cast => self.cms_cast(ui, s),
            CmsPage::Access => self.cms_access(ui, s),
        }
    }

    /// What it is, and the pages to pick from.
    fn cms_header(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let pages = pages(s);
        let wide = |p: &egui::Painter| -> Vec<f32> { pages.iter().map(|(_, n)| p.layout_no_wrap(n.to_string(), theme::bold_font(15.5), Color32::WHITE).size().x + 32.0).collect() };
        // (The pages beside its name, or under it in a narrow window.)
        let each = wide(ui.painter());
        let total = each.iter().sum::<f32>() + 8.0 * (pages.len() - 1) as f32;
        let all = (ui.available_width() - 2.0 * SIDE).max(320.0);
        let beside = all >= total + 340.0;
        // (In two rows where one's too narrow for them all at their own size.)
        let rows = if beside { vec![pages.len()] } else { in_rows(&each, 8.0, all - 44.0) };
        room(ui, if beside { 116.0 } else { 116.0 + 50.0 * rows.len() as f32 }, |ui, r| {
            let p = ui.painter().clone();
            look::shadow(&p, r, look::ROUND, 0.8);
            look::panel(&p, r, look::ROUND, BLUE, 0.35);
            let x = r.left() + 26.0;
            text(&p, x, r.top() + 27.0, Align2::LEFT_CENTER, "PYR CASINO", theme::display_font("bebas", 17.0), crate::casino::mix(BLUE, Color32::WHITE, 0.25));
            look::metal(&p, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, "CONTROL ROOM", theme::display_font("anton", 33.0), &look::GOLD, 0.6, None);
            text(&p, x, r.top() + 92.0, Align2::LEFT_CENTER, "Everything that moves a chip is in the log.", theme::font(15.0), col::MUTED);
            let from = if beside { pos2(r.right() - 22.0 - total, r.center().y - 21.0) } else { pos2(r.left() + 22.0, r.bottom() - 6.0 - 50.0 * rows.len() as f32) };
            let mut i = 0;
            for (down, n) in rows.iter().enumerate() {
                let mut at = from + vec2(0.0, 50.0 * down as f32);
                // (On a quarter of a small window they're all a little smaller.)
                let k = ((r.width() - 44.0) / (each[i..i + n].iter().sum::<f32>() + 8.0 * (n - 1) as f32)).min(1.0);
                for (w, (page, name)) in each[i..i + n].iter().zip(&pages[i..]) {
                    let tab = Rect::from_min_size(at, vec2(w * k, 42.0));
                    let on = self.poker.cms.page == *page;
                    let hit = if on { look::gold_button(ui, tab, ("cms", *name), name, 15.5 * k) } else { look::dark_button(ui, tab, ("cms", *name), name, 15.5 * k) };
                    if hit.clicked() && !on {
                        self.poker.cms.page = *page;
                    }
                    at.x += (w + 8.0) * k;
                }
                i += n;
            }
        });
    }

    /// The casino at a glance.
    fn cms_overview(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let Some(o) = s.poker.cms.overview.clone() else { return waiting(ui, "Opening the control room…") };
        let staff = chips_text(o.staff);
        let paid_back = if o.wagered == 0 { 0.0 } else { o.paid as f64 * 100.0 / o.wagered as f64 };
        let stats: [(&str, String, String, Color32); 8] = [
            ("PLAYERS", chips_text(o.players), format!("{staff} staff"), BLUE),
            ("CHIPS IN PLAY", chips_short(o.chips), format!("{} at tables", chips_short(o.at_tables)), GOLD),
            ("BET IN THE CASINO", chips_short(o.wagered), format!("{} rounds", chips_text(o.rounds)), ORANGE),
            ("PAID BACK", format!("{paid_back:.2}%"), format!("{} paid", chips_short(o.paid)), GREEN),
            ("RAKE THIS WEEK", chips_short(o.rake_week), "poker's cash tables".into(), RAKE),
            ("FRIDAY NIGHT POOL", chips_short(o.friday_pool), "the next Friday's prize".into(), FRIDAY),
            ("PHOENIX JACKPOT", chips_short(o.jackpot), "Pyr Sevens".into(), PHOENIX),
            ("TABLES", chips_text(o.tables), format!("{} · {}", count(o.tourneys, "tournament", "tournaments"), count(o.log, "log entry", "log entries")), PURPLE),
        ];
        let across = if ui.available_width() - 2.0 * SIDE >= 900.0 { 4 } else { 2 };
        for some in stats.chunks(across) {
            room(ui, 118.0, |ui, row| {
                let p = ui.painter();
                for (i, (what, value, sub, color)) in some.iter().enumerate() {
                    let r = side_by_side(row, across, i);
                    look::shadow(p, r, 14.0, 0.7);
                    look::panel(p, r, 14.0, *color, 0.2);
                    caption(p, r, what, *color);
                    look::metal(p, pos2(r.left() + 20.0, r.top() + 58.0), Align2::LEFT_CENTER, value, theme::display_font("anton", 30.0), &look::GOLD, 0.3, None);
                    let sub = lobby::whole(p, &lobby::clauses(sub), theme::font(14.5), col::MUTED, r.width() - 36.0, 1);
                    p.galley(pos2(r.left() + 20.0, r.bottom() - 21.0 - sub.size().y / 2.0), sub, col::MUTED);
                }
            });
            ui.add_space(GAP);
        }
        self.cms_tiers(ui, &o);
        ui.add_space(GAP);
        // The biggest wins, and the latest in the log: side by side, as tall as the longer. (A line of the log takes a
        // second row where one isn't enough. What two have no room for is in fewer words: all of them are there by
        // pointing at it, and in the log itself.)
        let wide = (ui.available_width() - 2.0 * SIDE - GAP) / 2.0 - 40.0;
        let told: Vec<_> = o.recent.iter().map(|l| format!("{} {}", l.by, l.what)).map(|line| {
            let g = lobby::whole(ui.painter(), &lobby::clauses(&line), theme::font(15.0), look::SAID, wide, 2);
            (line, g)
        }).collect();
        let high = |g: &egui::Galley| 30.0 + g.size().y * (1.0 - 1.0 / g.rows.len().max(1) as f32);
        let rows = o.big_wins.len().max(1) as f32 * 30.0;
        room(ui, 58.0 + rows.max(told.iter().map(|(_, g)| high(g)).sum()), |ui, both| {
            let p = ui.painter();
            let (wins, latest) = (side_by_side(both, 2, 0), side_by_side(both, 2, 1));
            for (r, words, color) in [(wins, "BIG WINS", GOLD), (latest, "THE LATEST IN THE LOG", BLUE)] {
                look::shadow(p, r, 14.0, 0.7);
                look::panel(p, r, 14.0, color, 0.1);
                caption(p, r, words, color);
            }
            let y = |r: Rect, i: usize| r.top() + 60.0 + i as f32 * 30.0;
            let none = |r: Rect, words: &str| _ = text(p, r.left() + 20.0, y(r, 0), Align2::LEFT_CENTER, words, theme::font(15.0), col::MUTED);
            if o.big_wins.is_empty() {
                none(wins, "None yet.");
            }
            if o.recent.is_empty() {
                none(latest, "Nothing yet.");
            }
            for (i, b) in o.big_wins.iter().enumerate() {
                // (Which slot it was, by its own name; and the chips said short where that and all their figures have no room beside each other.)
                let who = format!("{} · {}", b.name, lobby::machine_of(&b.key).map_or(b.game.name(), |m| m.name));
                let (more, times) = (b.paid.saturating_sub(b.wagered), b.paid / b.wagered.max(1));
                let ways = [format!("+{} ({times}×)", chips_text(more)), format!("+{} ({times}×)", chips_short(more)), format!("+{}", chips_short(more))];
                let all = wins.width() - 40.0;
                let beside = p.layout_no_wrap(who.clone(), theme::font(15.0), look::SAID).size().x + 14.0;
                let (won, _) = lobby::as_it_fits(p, &ways, theme::bold_font, (15.0, 14.9), (all - beside).max(0.34 * all));
                let won = text(p, wins.right() - 20.0, y(wins, i), Align2::RIGHT_CENTER, won, theme::bold_font(15.0), WON);
                let who = lobby::whole(p, &lobby::clauses(&who), theme::font(15.0), look::SAID, won.left() - 14.0 - wins.left() - 20.0, 1);
                p.galley(pos2(wins.left() + 20.0, y(wins, i) - who.size().y / 2.0), who, look::SAID);
            }
            let mut top = latest.top() + 45.0;
            for (i, (line, g)) in told.into_iter().enumerate() {
                let h = high(&g);
                let at = Rect::from_min_size(pos2(latest.left() + 20.0, top + (h - g.size().y) / 2.0), g.size());
                if g.text() != line || g.elided {
                    ui.interact(at, ui.id().with(("latest", i)), Sense::hover()).on_hover_text(line);
                }
                p.galley(at.min, g, look::SAID);
                top += h;
            }
        });
    }

    /// The VIP Club: how many players are at each tier (bars), and the chips they hold.
    fn cms_tiers(&mut self, ui: &mut egui::Ui, o: &CmsOverview) {
        // (On a narrow page a tier's name of two words is over two lines, all of them as big as the longest word has room for.)
        let each = (ui.available_width() - 2.0 * SIDE - 28.0) / levels::TIERS.len() as f32 - 6.0;
        let wide = |words: &str, size: f32| ui.painter().layout_no_wrap(words.to_string(), theme::font(size), Color32::WHITE).size().x;
        let longest = levels::TIERS.iter().flat_map(|t| t.0.split(' ')).map(|w| wide(w, 14.0)).fold(1.0, f32::max);
        let size = 14.0 * ((each - 0.5) / longest).min(1.0);
        let more = if levels::TIERS.iter().any(|t| wide(t.0, size) > each) { 1.25 * size } else { 0.0 };
        room(ui, 268.0 + more, |ui, r| {
            let p = ui.painter();
            look::shadow(p, r, 14.0, 0.7);
            look::panel(p, r, 14.0, GOLD, 0.15);
            caption(p, r, "THE VIP CLUB · PLAYERS AT EACH TIER, AND THEIR CHIPS", GOLD);
            let n = levels::TIERS.len();
            let across = (r.width() - 28.0) / n as f32;
            let base = r.top() + 180.0;
            let most = o.tier_players.iter().copied().max().unwrap_or(0).max(1);
            for t in 0..n {
                let cx = r.left() + 14.0 + (t as f32 + 0.5) * across;
                let players = o.tier_players.get(t).copied().unwrap_or(0);
                let chips = o.by_tier.get(t).copied().unwrap_or(0);
                let c = tier_color(t);
                let half = (across * 0.3).min(27.0);
                let high = if players == 0 { 3.0 } else { (106.0 * players as f32 / most as f32).max(10.0) };
                let bar = Rect::from_min_max(pos2(cx - half, base - high), pos2(cx + half, base));
                look::fill(p, bar, 5.0, 6, |x, y| crate::casino::mix(crate::casino::mix(c, Color32::BLACK, 0.55 * y), Color32::WHITE, 0.30 * (1.0 - ((x - 0.3) / 0.3).abs()).max(0.0) * (1.0 - 0.6 * y)));
                text(p, cx, bar.top() - 13.0, Align2::CENTER_CENTER, chips_text(players), theme::bold_font(15.0), if players > 0 { look::SAID } else { col::MUTED });
                crest(p, t, Rect::from_center_size(pos2(cx, base + 24.0), vec2(38.0, 38.0) * lobby::WEIGHT[t].min(1.12)));
                let name: Vec<&str> = if more > 0.0 { levels::TIERS[t].0.split(' ').collect() } else { vec![levels::TIERS[t].0] };
                for (k, words) in name.into_iter().enumerate() {
                    text(p, cx, base + 55.0 + k as f32 * more, Align2::CENTER_CENTER, words, theme::font(size), look::QUIET);
                }
                text(p, cx, base + 73.0 + more, Align2::CENTER_CENTER, chips_short(chips), theme::bold_font(14.0), GOLD);
            }
        });
    }

    /// Every player (most chips first), to look up; one picked, to give or take chips.
    fn cms_players(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        form(ui, |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.poker.cms.query).margin(egui::Margin::symmetric(12, 9)).hint_text("Look for a player").desired_width(300.0));
                if r.changed() {
                    self.poker.cms.query_typed = Some(Instant::now());
                }
                if let Some(rows) = &s.poker.cms.players {
                    // (As much of it as there's room for beside the box: with more, the whole list was wider than a small window.)
                    let n = chips_text(rows.len() as u64);
                    let ways = [format!("{n} shown, most chips first. Click one to give or take chips."), format!("{n} shown. Click one for their chips."), format!("{n} shown")];
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    ui.label(lobby::whole(ui.painter(), &ways, font, look::QUIET, ui.available_width(), 1));
                }
            });
        });
        ui.add_space(10.0);
        let Some(rows) = s.poker.cms.players.clone() else { return waiting(ui, "Finding everybody…") };
        if self.poker.cms.query_typed.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
        for (i, row) in rows.iter().enumerate() {
            let picked = self.poker.cms.picked.as_deref() == Some(row.uid.as_str());
            let mut clicked = false;
            room(ui, 62.0, |ui, r| {
                let resp = ui.interact(r, ui.id().with(("cms-player", &row.uid)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                self.cms_player_row(ui, r, row, i, picked, resp.hovered());
                clicked = resp.clicked();
            });
            if clicked {
                let c = &mut self.poker.cms;
                c.picked = if picked { None } else { Some(row.uid.clone()) };
                c.take_armed = None;
            }
            ui.add_space(5.0);
            if picked {
                form(ui, |ui| self.cms_adjust(ui, s, row));
                ui.add_space(8.0);
            }
        }
    }

    fn cms_player_row(&self, ui: &egui::Ui, r: Rect, row: &CmsPlayer, i: usize, picked: bool, hot: bool) {
        let p = ui.painter();
        if picked {
            look::panel(p, r, 12.0, col::GOLD, 0.6);
        } else {
            look::fill(p, r, 12.0, 1, |_, _| crate::casino::mix(stripe(i), col::GOLD_DARK, if hot { 0.25 } else { 0.0 }));
        }
        let t = levels::tier(row.level);
        crest(p, t, Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), vec2(44.0, 44.0) * lobby::WEIGHT[t].min(1.12)));
        let mut line = format!("Level {} · {}", row.level, levels::title(row.level));
        if let Some(role) = row.role {
            line.push_str(&format!(" · {}", role.name()));
        }
        // (As many of their numbers as there's room for, the chips first.)
        let all: [(&str, u64, bool); 6] = [
            ("CHIPS", row.chips, true),
            ("AT TABLES", row.at_tables, false),
            ("HANDS", row.hands, true),
            ("ROUNDS", row.rounds, true),
            ("BET", row.wagered, false),
            ("PAID", row.paid, false),
        ];
        let from = r.left() + 300.0;
        let shown = (((r.right() - from) / 112.0).floor().max(1.0) as usize).min(all.len());
        for (y, words, font, color) in [(21.0, &row.name, theme::bold_font(16.5), if picked { col::GOLD2 } else { look::SAID }), (42.0, &line, theme::font(14.0), tier_color(t))] {
            let g = fitted(p, words, font, color, from - r.left() - 82.0, 1);
            p.galley(pos2(r.left() + 68.0, r.top() + y - g.size().y / 2.0), g, color);
        }
        let step = (r.right() - from) / shown as f32;
        for (i, (what, n, whole)) in all.into_iter().take(shown).enumerate() {
            let ways = if whole { vec![chips_text(n), chips_short(n)] } else { vec![chips_short(n)] };
            let (value, size) = lobby::as_it_fits(p, &ways, theme::bold_font, (15.5, 13.0), step - 12.0);
            let x = from + i as f32 * step;
            text(p, x, r.top() + 21.0, Align2::LEFT_CENTER, what, theme::display_font("bebas", 14.0), col::MUTED);
            text(p, x, r.top() + 42.0, Align2::LEFT_CENTER, value, theme::bold_font(size), if i == 0 { GOLD } else { look::SAID });
        }
    }

    /// Under the player picked: chips to give or take (taking is clicked twice), and a note for
    /// the log.
    fn cms_adjust(&mut self, ui: &mut egui::Ui, s: &ServerView, row: &CmsPlayer) {
        let c = &mut self.poker.cms;
        let n = typed_chips(&c.amount);
        if c.take_armed.is_some_and(|a| a != n) {
            c.take_armed = None;
        }
        let mut send: Option<i64> = None;
        // (The note's as wide as the two buttons leave room for; on a page with none for all of it, what's too much goes under.)
        ui.horizontal_wrapped(|ui| {
            let words = c.take_armed.map_or("Take away".to_string(), |a| format!("Take {} away now", chips_text(a)));
            let wide = ui.painter().layout_no_wrap(words.clone(), theme::bold_font(17.0), Color32::WHITE).size().x + 34.0;
            let note = (ui.available_width() - 12.0 - 174.0 - 24.0 - 72.0 - wide - 4.0 * ui.spacing().item_spacing.x).clamp(110.0, 260.0);
            ui.add_space(12.0);
            ui.add(egui::TextEdit::singleline(&mut c.amount).margin(egui::Margin::symmetric(12, 9)).hint_text("How many chips").desired_width(150.0));
            ui.add(egui::TextEdit::singleline(&mut c.note).margin(egui::Margin::symmetric(12, 9)).hint_text("A note for the log (optional)").desired_width(note).char_limit(140));
            if look::line_button(ui, "Give", n > 0) {
                send = Some(n.min(i64::MAX as u64) as i64);
            }
            let (r, _) = ui.allocate_exact_size(vec2(wide, 36.0), Sense::hover());
            if look::action(ui, r, "cms-take", &words, None, if c.take_armed.is_some() { TAKE_NOW } else { Color32::from_white_alpha(18) }, n > 0) {
                match c.take_armed {
                    Some(a) => send = Some(-(a.min(i64::MAX as u64) as i64)),
                    None => c.take_armed = Some(n),
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(RichText::new("Both go in the log, with their balance before and after.").color(look::QUIET).size(14.5));
        });
        if let Some(delta) = send {
            c.take_armed = None;
            self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Adjust { uid: row.uid.clone(), delta, note: c.note.trim().to_string() } });
        }
    }

    /// The whole log, newest first (the first 500 shown), to filter; and the lot as a
    /// spreadsheet.
    fn cms_log(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let now = chrono::Local::now();
        let filtered = !self.poker.cms.filter.trim().is_empty();
        let shown = s.poker.staff_log_all.as_ref().map(|log| (log, self.poker.cms.finds(log, s.poker.staff_log_seq)));
        form(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.poker.cms.filter).margin(egui::Margin::symmetric(12, 9)).hint_text("Filter: a name, \"took\", \"gave\"…").desired_width(300.0));
                if ui.button("Download the whole log").on_hover_text("A spreadsheet file (CSV) in your Downloads").clicked() {
                    self.download_staff_log(s, LogFile::Chips);
                }
                if let Some((_, shown)) = &shown {
                    let more = if shown.len() > LOG_SHOWN { " (the first 500 shown)" } else { "" };
                    let words = if filtered { format!("{} matching{more}", chips_text(shown.len() as u64)) } else { format!("{}{more}", count(shown.len() as u64, "entry", "entries")) };
                    ui.label(RichText::new(words).color(look::QUIET));
                }
            });
        });
        ui.add_space(12.0);
        let Some((log, shown)) = shown else { return waiting(ui, "Reading the log…") };
        let w = ui.available_width() - 2.0 * SIDE;
        for (i, l) in shown.iter().take(LOG_SHOWN).filter_map(|i| log.get(*i)).enumerate() {
            // (All that's written there, on as many lines as it takes: what somebody was given ended in dots, with what they have since.)
            let what = ui.painter().layout(l.what.clone(), theme::font(14.5), look::SAID, w - 344.0);
            room(ui, (what.size().y + 18.0).max(36.0), |ui, r| {
                if !ui.is_rect_visible(r) {
                    return;
                }
                let p = ui.painter();
                look::fill(p, r, 9.0, 1, |_, _| stripe(i));
                p.rect_filled(Rect::from_min_max(pos2(r.left() + 6.0, r.top() + 9.0), pos2(r.left() + 9.0, r.bottom() - 9.0)), theme::r(1), log_color(&l.what));
                let y = r.top() + 18.0;
                let (when, size) = lobby::as_it_fits(p, &[by_my_clock(l.at_ms, now)], theme::font, (14.0, 12.0), 148.0);
                text(p, r.left() + 20.0, y, Align2::LEFT_CENTER, when, theme::font(size), look::FAINT);
                let by = fitted(p, &l.by, theme::bold_font(14.5), col::GOLD2, 140.0, 1);
                p.galley(pos2(r.left() + 178.0, y - by.size().y / 2.0), by, col::GOLD2);
                p.galley(pos2(r.left() + 330.0, r.center().y - what.size().y / 2.0), what, look::SAID);
            });
            ui.add_space(4.0);
        }
    }

    /// A word to everyone in the casino.
    fn cms_announce(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        form(ui, |ui| {
            look::card(ui, "cms-announce", BLUE, |ui| {
                look::chapter(ui, "Say something to everybody", true);
                ui.label(RichText::new("It's shown big at the top of the casino to everyone who's in it now, and it goes in the log.").color(look::QUIET));
                ui.add_space(4.0);
                let c = &mut self.poker.cms;
                ui.add(egui::TextEdit::multiline(&mut c.text).margin(egui::Margin::symmetric(12, 9)).hint_text("Happy Friday! Pyr Friday Night starts at 10 PM…").desired_width(ui.available_width().min(760.0)).desired_rows(3).char_limit(280));
                ui.add_space(6.0);
                if look::main_button(ui, "Send to everyone", !c.text.trim().is_empty()) {
                    let text = std::mem::take(&mut c.text).trim().to_string();
                    self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Announce { text } });
                }
            });
        });
    }

    /// Who else may open the control room (the Owner of the Game lets them in, and out).
    /// Who has the front seat in the lobby's Poker Room: whoever hasn't picked a character of their own sees them in the middle of it. One click, and it's so for
    /// everybody. (0.16.31. It was part of the program, and a new face took a release: "You're telling me it takes you about 1 hour to move one character
    /// around?")
    fn cms_face(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let now = s.poker.cast.front_seat(&s.poker.face);
        let house = s.poker.cast.front_seat("");
        let mut pick: Option<&'static str> = None;
        room(ui, 230.0, |ui, r| {
            let p = ui.painter().clone();
            look::shadow(&p, r, look::ROUND, 0.8);
            look::panel(&p, r, look::ROUND, ORANGE, 0.45);
            // Them, from the waist up, out of the card's foot.
            let side = (r.width() * 0.34).min(270.0);
            let inside = p.with_clip_rect(r.shrink(2.0).intersect(p.clip_rect()));
            // (Clear of its edge, whoever they are: the Salamander's elbow was over the corner.)
            super::cast::standing(&inside, now, pos2(r.left() + 16.0 + side * 0.5, r.bottom()), r.height() * 0.90, 0.0, 7);
            let (x, w) = (r.left() + side + 22.0, r.width() - side - 48.0);
            text(&p, x, r.top() + 34.0, Align2::LEFT_CENTER, "IN THE FRONT SEAT", theme::display_font("bebas", 18.0), crate::casino::mix(ORANGE, Color32::WHITE, 0.25));
            let mut size = 40.0;
            let name = now.name.to_uppercase();
            size *= (w / p.layout_no_wrap(name.clone(), theme::display_font("anton", size), Color32::WHITE).size().x).min(1.0);
            look::metal(&p, pos2(x, r.top() + 72.0), Align2::LEFT_CENTER, &name, theme::display_font("anton", size), &look::GOLD, 0.7, None);
            let about = p.layout("In the middle of the lobby, for everyone who hasn't picked a character of their own. Click anybody below, and it's them for everybody here within seconds.".into(), theme::font(15.5), look::SAID, w);
            p.galley(pos2(x, r.top() + 102.0), about, look::SAID);
            if now.key != house.key {
                let b = Rect::from_min_size(pos2(x, r.bottom() - 58.0), vec2(240.0f32.min(w), 40.0));
                if look::dark_button(ui, b, "the house's own", &format!("Back to {}", house.name), 15.5).clicked() {
                    pick = Some("");
                }
            }
        });
        let w = ui.available_width() - 2.0 * SIDE;
        let cols = ((w + 10.0) / 128.0).floor().clamp(3.0, 10.0) as usize;
        let cw = w / cols as f32;
        for (set, them) in s.poker.cast.companies() {
            ui.add_space(20.0);
            lobby::part_head(ui, set.name, set.line, None);
            for row in them.chunks(cols) {
                room(ui, 148.0, |ui, r| {
                    for (k, who) in row.iter().enumerate() {
                        let at = Rect::from_min_size(r.min + vec2(k as f32 * cw, 0.0), vec2(cw, r.height()));
                        let resp = ui.interact(at.shrink(2.0), ui.id().with(("front seat", who.key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        let near = ui.ctx().animate_bool_with_time(resp.id.with("near"), resp.hovered(), 0.12);
                        let on = who.key == now.key;
                        let p = ui.painter();
                        super::cast::small(p, who, at.center_top() + vec2(0.0, 66.0), 40.0, if on { col::GOLD } else { Color32::from_rgb(0x4a, 0x3d, 0x3a) }, near);
                        let (name, size) = lobby::as_it_fits(p, &[who.name.to_string()], theme::bold_font, (14.0, 11.0), cw - 4.0);
                        let name = p.layout_no_wrap(name, theme::bold_font(size), if on { col::GOLD2 } else { look::SAID });
                        p.galley(pos2(at.center().x - name.size().x / 2.0, at.bottom() - 25.0 - name.size().y / 2.0), name, look::SAID);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, who.name));
                        if resp.on_hover_text(who.line).clicked() && !on {
                            pick = Some(who.key);
                        }
                    }
                });
            }
        }
        if let Some(key) = pick {
            self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Face { key: key.into() } });
        }
    }

    /// Somebody's taken out of the casino's cast, or put back: the server's asked, and they're shown so at once.
    pub(super) fn cast_puts(&mut self, s: &ServerView, who: &'static Avatar, on: bool) {
        let c = &mut self.poker.cms;
        c.cast_asked.retain(|(k, _, at)| *k != who.key && at.elapsed() < CAST_SOON);
        c.cast_asked.push((who.key, on, Instant::now()));
        self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::Cast { key: who.key.into(), on } });
        self.poker.casino.sound_in(0.0, Cue::Card, 0.0, 0.5);
    }

    /// Whoever's being made goes to the server once their picture's small enough, and what it says of them is heard, whatever page of the casino I'm on by then. (Each frame it's drawn.)
    pub(super) fn own_heard(&mut self, ctx: &egui::Context, s: &ServerView) {
        let here = |id: &(String, String)| id.0 == s.key;
        for (_, m) in self.poker.cms.drafts.iter_mut().filter(|(id, _)| here(id)) {
            m.step(ctx);
            m.sends(&self.engine, &s.key);
        }
        for (n, said) in &s.poker.cms.own {
            // (Each to the one it was asked of: two may have been on their way at once, and the first to be answered isn't always the first that was asked for.)
            self.engine.take_cast_own(&s.key, *n);
            let id = self.poker.cms.drafts.iter().find(|(id, m)| here(id) && m.asked(*n)).map(|(id, _)| id.clone());
            match (said, id) {
                (Ok(()), Some(id)) => {
                    let m = self.poker.cms.drafts.remove(&id);
                    // (Their card's still up: they're seen whole next. Shut meanwhile, it's only said, as everything that's done here is.)
                    if self.poker.cast.making.as_ref() == Some(&id.1) {
                        self.poker.cast.making = None;
                        self.poker.cms.meet = m.map(|m| (m.written(), Instant::now()));
                    }
                }
                (Err(why), Some(id)) => {
                    if let Some(m) = self.poker.cms.drafts.get_mut(&id) {
                        m.refused(why);
                    }
                }
                _ => {}
            }
        }
        let Some((who, since)) = &self.poker.cms.meet else { return };
        // (As they were written: a new one's key and any new picture's are the server's to give.)
        let same = |o: &&roster::Own| (who.key.is_empty() || o.key == who.key) && roster::Own { key: who.key.clone(), pic: who.pic.clone(), ..(*o).clone() } == *who;
        if let Some(key) = s.poker.cast.added().iter().rev().find(same).map(|o| o.key.clone()) {
            self.poker.cms.meet = None;
            let all: std::sync::Arc<[&'static Avatar]> = s.poker.cast.ever().into();
            if let Some(who) = all.iter().copied().find(|a| a.key == key) {
                self.poker.cast.one = Some(super::cast::One::out_of(all, who));
                self.poker.casino.sound_in(0.0, Cue::WinSmall, 0.0, 0.5);
            }
        } else if since.elapsed() > Duration::from_secs(10) {
            self.poker.cms.meet = None;
        }
    }

    /// Who's in the casino's cast here, and who's been taken out of it (0.18.1). Blue, Dec 30, 2026: "allow me to delete characters that can be played with deleted from added in the the CMS menu", and
    /// "when a character is removed, I want no evidence of them in Pyr Casino other than in the CMS". Everybody there ever was stands here from hat to shoes, by their company, with a button each: it takes
    /// them out of the whole casino but this page, or puts them back as they were. What goes with them, the slot they host, is on their card before it's pressed. A click on somebody shows them as big as
    /// the window, the arrow keys the next. And somebody new comes in from here, with a picture, a name and a story of the owner's own (`own`): from then on they're one of these, with a button to change
    /// them beside the one that takes them out.
    fn cms_cast(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let all: std::sync::Arc<[&'static Avatar]> = s.poker.cast.ever().into();
        let is_in: Vec<bool> = all.iter().map(|a| self.poker.cms.in_the_cast(s, a.key)).collect();
        let out = is_in.iter().filter(|x| !**x).count();
        let added = all.iter().filter(|a| s.poker.cast.own(a.key).is_some()).count();
        if added == 0 && self.poker.cms.cast_show == CastShow::Added {
            self.poker.cms.cast_show = CastShow::Everybody;
        }
        let w = (ui.available_width() - 2.0 * SIDE).max(320.0);
        let about = "Take somebody out and they leave the whole casino: the picker, the tables, the bots, the album, the store's packs and everybody else's stories. This page keeps them, and one click puts them back as they were. Click anybody to look at them from head to toe. Somebody new takes a picture, a name and a story, and they're one of these from then on.";
        let about = ui.painter().layout(about.into(), theme::font(15.5), look::SAID, (w - 52.0).min(1_000.0));
        room(ui, 162.0 + about.size().y, |ui, r| {
            let p = ui.painter().clone();
            look::shadow(&p, r, look::ROUND, 0.8);
            look::panel(&p, r, look::ROUND, ORANGE, 0.45);
            let x = r.left() + 26.0;
            text(&p, x, r.top() + 27.0, Align2::LEFT_CENTER, "WHO CAN BE PLAYED AS", theme::display_font("bebas", 17.0), crate::casino::mix(ORANGE, Color32::WHITE, 0.25));
            let head = if out == 0 { format!("ALL {} ARE IN", all.len()) } else { format!("{} IN, {out} TAKEN OUT", all.len() - out) };
            look::metal(&p, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, &head, theme::display_font("anton", 33.0), &look::GOLD, 0.6, None);
            p.galley(pos2(x, r.top() + 84.0), about, look::SAID);
            // (Somebody who's been begun: on with them.)
            let begun = self.poker.cms.drafts.get(&(s.key.clone(), String::new())).map(|m| m.called());
            let ways = match begun {
                None => vec!["Add a character".to_string()],
                Some("") => vec!["Go on with your character".to_string(), "Go on with them".to_string()],
                Some(name) => vec![format!("Go on with {name}"), "Go on with them".to_string()],
            };
            let wide = |t: &str| p.layout_no_wrap(t.to_string(), theme::bold_font(16.5), Color32::WHITE).size().x + 36.0;
            let title = p.layout_no_wrap(head, theme::display_font("anton", 33.0), Color32::WHITE).size().x;
            let words = ways.iter().find(|t| wide(t) <= r.width() - 52.0 - title - 24.0).or(ways.last()).unwrap();
            let b = Rect::from_min_size(pos2(r.right() - 26.0 - wide(words), r.top() + 22.0), vec2(wide(words), 46.0));
            if look::gold_button(ui, b, "cast add", words, 16.5).clicked() {
                self.poker.cast.making = Some(String::new());
            }
            let mut at = pos2(x, r.bottom() - 58.0);
            let mut shows = vec![(CastShow::Everybody, format!("Everybody {}", all.len())), (CastShow::In, format!("In {}", all.len() - out)), (CastShow::Out, format!("Taken out {out}"))];
            if added > 0 {
                shows.push((CastShow::Added, format!("Added {added}")));
            }
            for (which, words) in shows {
                let wide = p.layout_no_wrap(words.clone(), theme::bold_font(15.0), Color32::WHITE).size().x + 34.0;
                let b = Rect::from_min_size(at, vec2(wide, 40.0));
                let on = self.poker.cms.cast_show == which;
                let hit = if on { look::gold_button(ui, b, ("cast shows", which as u8), &words, 15.0) } else { look::dark_button(ui, b, ("cast shows", which as u8), &words, 15.0) };
                if hit.clicked() {
                    self.poker.cms.cast_show = which;
                }
                at.x += wide + 8.0;
            }
        });
        let show = self.poker.cms.cast_show;
        let card = CastCard::across(w);
        let mut any = false;
        for (i, set) in avatars::SETS.iter().enumerate() {
            let them: Vec<(&'static Avatar, bool)> = all.iter().copied().zip(is_in.iter().copied()).filter(|(a, on)| {
                let shown = match show {
                    CastShow::Everybody => true,
                    CastShow::In => *on,
                    CastShow::Out => !*on,
                    CastShow::Added => s.poker.cast.own(a.key).is_some(),
                };
                a.set == Some(i as u8) && shown
            }).collect();
            if them.is_empty() {
                continue;
            }
            any = true;
            ui.add_space(20.0);
            lobby::part_head(ui, set.name, set.line, None);
            for row in them.chunks(card.cols) {
                room(ui, card.high(), |ui, r| {
                    for (k, (who, on)) in row.iter().enumerate() {
                        self.cast_card(ui, s, who, *on, side_by_side(r, card.cols, k), &card, &all);
                    }
                });
                ui.add_space(GAP);
            }
        }
        if !any {
            waiting(ui, "Everybody's in. Whoever you take out waits here till you put them back.");
        }
    }

    /// One of them on that list.
    #[allow(clippy::too_many_arguments)]
    fn cast_card(&mut self, ui: &mut egui::Ui, s: &ServerView, who: &'static Avatar, on: bool, c: Rect, card: &CastCard, all: &std::sync::Arc<[&'static Avatar]>) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        if look::off(&p, c, 40.0) {
            // (The next ones down are got ready: they're there as they come in sight.)
            if !look::off(&p, c, 900.0) {
                super::cast::stands_soon(&ctx, who, card.fig);
            }
            return;
        }
        let resp = ui.interact(c, ui.id().with(("cast card", who.key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let near = ctx.animate_bool_with_time(resp.id.with("near"), resp.hovered(), 0.12);
        let dark = ctx.animate_bool_with_time(resp.id.with("out"), !on, 0.25);
        look::panel(&p, c, 14.0, if on { col::GOLD } else { col::MUTED }, 0.15 + 0.45 * near);
        let inside = p.with_clip_rect(c.shrink(2.0).intersect(p.clip_rect()));
        super::cast::from_head_to_toe(&inside, who, pos2(c.center().x, c.top() + 16.0 + card.fig), vec2(c.width() - 20.0, card.fig), near, dark);
        if near > 0.6 {
            super::cast::whole_soon(&ctx, who);
        }
        if dark > 0.0 {
            let g = p.layout_no_wrap("TAKEN OUT".into(), theme::display_font("bebas", 17.0), Color32::WHITE);
            let tag = Rect::from_min_size(c.left_top() + vec2(12.0, 12.0), g.size() + vec2(18.0, 6.0));
            p.rect_filled(tag, theme::r(8), Color32::from_rgb(0x7c, 0x24, 0x22).gamma_multiply(dark));
            p.galley_with_override_text_color(tag.min + vec2(9.0, 4.0), g, Color32::WHITE.gamma_multiply(dark));
        }
        let (x, wide) = (c.left() + 14.0, c.width() - 28.0);
        let name = fitted(&p, who.name, theme::bold_font(17.0), if on { col::GOLD2 } else { look::SAID }, wide, 1);
        let under = c.top() + 16.0 + card.fig + 12.0;
        p.galley(pos2(x, under), name, look::SAID);
        // (What goes with them, for whoever hosts a slot; for the others what they're like.)
        let slot = slot_of(who.key);
        let line = match slot {
            Some(slot) if on => format!("{slot} closes with them"),
            Some(slot) => format!("{slot} is closed till they're back"),
            None => who.line.to_string(),
        };
        let ink = if slot.is_some() { SLOT } else { col::MUTED };
        // (All of it: some were cut short after two lines, and it's here that they're judged.)
        let line = fitted(&p, &line, theme::font(14.0), ink, wide, 3);
        p.galley(pos2(x, under + 24.0), line, ink);
        let mut b = Rect::from_min_max(pos2(c.left() + 12.0, c.bottom() - 50.0), c.right_bottom() - vec2(12.0, 12.0));
        let mut size = 15.5;
        // (Whoever was added here can be changed, too.)
        if s.poker.cast.own(who.key).is_some() {
            size = 14.5;
            let half = (b.width() - 6.0) / 2.0;
            let change = look::dark_button(ui, Rect::from_min_size(pos2(b.left() + half + 6.0, b.top()), vec2(half, b.height())), ("cast change", who.key), "Change", size);
            change.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Change {}", who.name)));
            if change.clicked() {
                self.poker.cast.making = Some(who.key.to_string());
            }
            b.max.x = b.left() + half;
        }
        let hit = if on { look::dark_button(ui, b, ("cast out", who.key), "Take out", size) } else { look::gold_button(ui, b, ("cast in", who.key), "Put back", size) };
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {}", if on { "Take out" } else { "Put back" }, who.name)));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, who.name));
        if hit.clicked() {
            self.cast_puts(s, who, !on);
        } else if resp.on_hover_text("Look at them from head to toe").clicked() {
            self.poker.cast.one = Some(super::cast::One::out_of(all.clone(), who));
        }
    }

    fn cms_access(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        let Some((owner, people)) = s.poker.cms.access.clone() else { return waiting(ui, "Asking who's let in…") };
        form(ui, |ui| {
            look::card(ui, "cms-access", BLUE, |ui| {
                look::chapter(ui, "Who can open the control room", true);
                ui.label(RichText::new("Besides the Owner of the Game. They see everything here and can give and take chips, all of it in the log. Only the owner lets people in or out.").color(look::QUIET));
                ui.add_space(4.0);
                if people.is_empty() {
                    ui.label(RichText::new("Nobody yet.").color(look::SAID));
                }
                for (name, uid) in &people {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).font(theme::bold_font(16.0)).color(look::SAID));
                        if owner && ui.small_button("Take out").clicked() {
                            self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::SetAccess { uid: uid.clone(), on: false } });
                        }
                    });
                }
                if !owner {
                    return;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let pick = &mut self.poker.cms.grant;
                    let who = pick.as_ref().and_then(|u| s.members.get(u.as_str())).map(|m| m.name.clone()).unwrap_or_else(|| "Pick someone".into());
                    egui::ComboBox::from_id_salt("cms-grant").selected_text(who).width(240.0).show_ui(ui, |ui| {
                        let mut ms: Vec<_> = s.members.iter().filter(|(u, _)| !s.is_bot(u) && !people.iter().any(|(_, p)| p == *u)).collect();
                        ms.sort_by_key(|(_, m)| m.name.to_lowercase());
                        for (u, m) in ms {
                            ui.selectable_value(pick, Some(u.to_string()), &m.name);
                        }
                    });
                    if look::line_button(ui, "Let them in", pick.is_some())
                        && let Some(uid) = pick.take()
                    {
                        self.engine.poker(&s.key, ToServer::Cms { req: CmsReq::SetAccess { uid, on: true } });
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spreadsheet is 0.13.28's to the byte (its quotes and line ends).
    #[test]
    fn the_log_saves_as_0_13_28s() {
        let log = vec![
            StaffLog { at_ms: 1_794_379_045_000, by: "Olive".into(), what: "took 1,000 chips from Sweep (control room) (\u{201c}test take\u{201d}) · 247,153 → 246,153".into(), cast: false, extra: Default::default() },
            StaffLog { at_ms: 1_794_379_018_000, by: "Ol\"ive".into(), what: "gave 5,000 chips".into(), cast: false, extra: Default::default() },
        ];
        // (Who there is to play as is in the control room's, not in the staff's page's.)
        let all: Vec<StaffLog> = log.iter().cloned().chain([StaffLog { what: "took The Fox out of the casino".into(), cast: true, ..log[1].clone() }]).collect();
        assert!(LogFile::Staff.of(all.clone()) == log && LogFile::Chips.of(all.clone()) == all);
        let csv = log_csv(&log);
        assert_eq!(
            csv,
            "When (UTC),By,What\r\n\"2026-11-11 06:37:25\",\"Olive\",\"took 1,000 chips from Sweep (control room) (\u{201c}test take\u{201d}) · 247,153 → 246,153\"\r\n\"2026-11-11 06:36:58\",\"Ol\"\"ive\",\"gave 5,000 chips\"\r\n"
        );
        assert_eq!(log_file_name("Test Camp", 1_794_379_060_000), "Pyr staff log - Test Camp - 2026-11-11 06-37-40.csv");
        assert_eq!(log_file_name("a/b: c?", 1_794_379_060_000), "Pyr staff log - a-b- c- - 2026-11-11 06-37-40.csv");
    }

    /// The page's log says when by one's own clock: what was done at nine to one said nine to six.
    #[test]
    fn the_log_goes_by_my_own_clock() {
        use chrono::TimeZone;
        let at = |y, m, d, h| chrono::Local.with_ymd_and_hms(y, m, d, h, 51, 28).unwrap();
        let done = at(2026, 12, 31, 0);
        assert_eq!(by_my_clock(done.timestamp_millis() as u64, done), "Dec 31, 12:51 AM");
        assert_eq!(by_my_clock(done.timestamp_millis() as u64, at(2027, 1, 2, 13)), "Dec 31, 2026, 12:51 AM");
    }

    /// It's gone through for what's typed once, not for every picture of the page; and anew as soon as there's another log, or another word.
    #[test]
    fn the_log_is_gone_through_once() {
        let day = 86_400_000u64;
        let entry = |at_ms: u64, by: &str, what: &str| StaffLog { at_ms, by: by.into(), what: what.into(), cast: false, extra: Default::default() };
        let mut log = vec![entry(400 * day, "Mara", "gave Theo 50 chips"), entry(300 * day, "Juno", "took 5 chips from Mara"), entry(200 * day, "Theo", "announced: hello")];
        let mut c = CmsUi::default();
        assert_eq!(c.finds(&log, 1)[..], [0, 1, 2]);
        c.filter = " MARA ".into();
        let found = c.finds(&log, 1);
        assert_eq!(found[..], [0, 1]);
        assert!(std::sync::Arc::ptr_eq(&found, &c.finds(&log, 1)), "that was known");
        // (By when it was, as the page has it, and as the spreadsheet does.)
        for when in [utc(log[2].at_ms), by_my_clock(log[2].at_ms, chrono::Local::now())] {
            c.filter = when;
            assert_eq!(c.finds(&log, 1)[..], [2]);
        }
        c.filter = "mara".into();
        log.insert(0, entry(401 * day, "Mara", "gave Juno 9 chips"));
        assert_eq!(c.finds(&log, 2)[..], [0, 1, 2]);
    }

    #[test]
    fn log_entries_are_colored_as_0_13_28s() {
        assert_eq!(log_color("gave Probe 50 chips"), GREEN);
        assert_eq!(log_color("took 0 chips from Probe"), TOOK);
        assert_eq!(log_color("took Probe out of the control room"), TOOK);
        assert_eq!(log_color("let Probe into the control room"), BLUE);
        assert_eq!(log_color("announced: \u{201c}probe\u{201d}"), BLUE);
    }
}
