//! What's just been earned or sent me, in the casino's own look (0.16.29): an achievement, a mission, chips back, a gift, a drink. They were
//! Pyr's plain grey notices at the foot of the page, which at a poker table is right over what I'm betting with. Each comes in from the
//! right, under the page's bar: its seal, its name, what it paid. The next goes under it. Each goes by itself, or when it's clicked, and
//! stays while the mouse is on it.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Galley, Pos2, Rect, Sense, pos2, vec2};
use pyr_engine::poker::Notice;
use pyr_engine::poker_sfx::Cue;
use pyr_poker::levels;
use pyr_poker::net::GainsView;
use pyr_poker::progress;

use super::{chips_text, col, ease_out, lobby, look, mix, radial};
use crate::app::PyrApp;
use crate::{icons, theme};

/// How many are up at once, and how many more wait (the oldest go first, past that).
const MOST: usize = 3;
const WAITING: usize = 12;
/// How long one's up, coming and going counted, and how far apart they come.
const STAYS: f32 = 6.0;
const APART: Duration = Duration::from_millis(450);
const COMES: f32 = 0.36;
const GOES: f32 = 0.30;
/// How wide they are, how far from the page's side, and from its top (its bar's over them).
pub(crate) const WIDE: f32 = 356.0;
pub(crate) const SIDE: f32 = 16.0;
const TOP: f32 = 70.0;
const BETWEEN: f32 = 10.0;
/// How high most of them are.
const TALL: f32 = 98.0;
const ROUND: f32 = 14.0;
/// Its seal's middle from its left, and how big it is; where its words begin.
const SEAL: f32 = 40.0;
const SEAL_R: f32 = 25.0;
const WORDS: f32 = 78.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Achievement,
    Level,
    Mission,
    /// The day's chest: all three missions done.
    Chest,
    Star,
    /// A bigger spin's open to me on the slots (0.18.1).
    Stake,
    /// Ember Back, claimed.
    Back,
    Gift,
    /// Someone's "Congrats!" for a win of mine; and a drink bought me.
    Cheer,
    Drink,
    /// Something said to the whole casino; a table closed.
    Said,
    Closed,
    /// A pot won with a flush in a suit that's new to me, on the way to the Four Houses (0.16.32). And which suit.
    Flush(u8),
    /// What the house won't do (not enough chips, more than the table takes).
    No,
    /// A word on what I've just done: a bet brought to what the table takes, a setting of mine, somebody invited (0.18.1).
    Note,
}

impl Kind {
    /// Its colour: its seal's light, and its small words.
    fn ink(self) -> Color32 {
        match self {
            Kind::Achievement | Kind::Chest | Kind::Level | Kind::Stake => Color32::from_rgb(255, 196, 92),
            Kind::Mission => Color32::from_rgb(112, 218, 142),
            Kind::Star | Kind::Back => Color32::from_rgb(255, 146, 58),
            Kind::Gift | Kind::Cheer => Color32::from_rgb(255, 138, 160),
            Kind::Drink => Color32::from_rgb(110, 206, 226),
            Kind::Said | Kind::Closed | Kind::Note => Color32::from_rgb(226, 188, 128),
            Kind::Flush(suit) => super::pages::LIT[suit as usize & 3],
            Kind::No => Color32::from_rgb(255, 104, 96),
        }
    }

    /// Whether it's something won (it rings, and a light goes over it).
    fn won(self) -> bool {
        !matches!(self, Kind::Said | Kind::Closed | Kind::No | Kind::Note)
    }

    fn icon(self, p: &egui::Painter, r: Rect, c: Color32) {
        match self {
            Kind::Achievement | Kind::Level => icons::trophy(p, r, c),
            Kind::Mission => icons::tick(p, r, c),
            Kind::Chest => icons::chest(p, r, c),
            Kind::Star | Kind::Cheer => icons::star(p, r, c, true),
            Kind::Stake => icons::crown(p, r, c),
            Kind::Back => icons::flame(p, r),
            Kind::Gift => icons::gift(p, r, c),
            Kind::Drink => icons::glass(p, r, c),
            Kind::Said => icons::speaker(p, r, c),
            Kind::Closed | Kind::Note => icons::info(p, r, c),
            Kind::Flush(suit) => crate::poker::cards::suit(p, r, suit & 3, c),
            Kind::No => icons::block(p, r, c),
        }
    }
}

/// One of them.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub kind: Kind,
    /// What it is, small over its name.
    pub over: String,
    pub name: String,
    pub about: String,
    /// What it paid, and of what.
    pub paid: Option<(u64, &'static str)>,
    /// The slot it's about (its machine's id), if it's about one: once that's closed, this isn't told any more (0.18.1).
    pub slot: Option<&'static str>,
}

impl News {
    pub fn new(kind: Kind, over: impl Into<String>, name: impl Into<String>) -> News {
        News { kind, over: over.into(), name: name.into(), about: String::new(), paid: None, slot: None }
    }

    pub fn about(mut self, about: impl Into<String>) -> News {
        self.about = about.into();
        self
    }

    pub fn paid(mut self, n: u64, what: &'static str) -> News {
        self.paid = (n > 0).then_some((n, what));
        self
    }
}

/// The slot an achievement's about, if it's about one: what's to be done for it says where. (One of the three the first Ember Dragon gave says what was played for there instead.)
pub(super) fn slot_of(a: &progress::Achievement) -> Option<&'static str> {
    pyr_poker::casino::show::MACHINES.iter().find(|m| a.about.contains(m.name) || m.id == "ember" && a.id == "full_board").map(|m| m.id)
}

/// What a round of play, or a claim, brought besides its winnings. `missions`: today's, and what each pays.
pub fn of_gains(g: &GainsView, missions: &[(String, u64)]) -> Vec<News> {
    let mut all: Vec<News> = g
        .achievements
        .iter()
        .filter_map(|a| progress::achievement(a))
        .map(|a| News { slot: slot_of(a), ..News::new(Kind::Achievement, "Achievement", a.name).about(a.about).paid(a.xp, "XP") })
        .collect();
    for m in &g.missions {
        let pays = missions.iter().find(|(text, _)| text == m).map_or(0, |(_, chips)| *chips);
        all.push(News::new(Kind::Mission, "Mission done", m.clone()).paid(pays, "chips"));
    }
    if g.all_missions {
        all.push(News::new(Kind::Chest, "All three of today's missions", "The day's chest is yours").paid(levels::MISSIONS_CHEST_CHIPS, "chips"));
    }
    if let Some(n) = g.star {
        all.push(News::new(Kind::Star, "Past the last level", format!("Ember Star {n}")).paid(levels::STAR_PAYS, "chips"));
    }
    // (Ember Back and the weekly bonus claimed: chips and nothing else.)
    if g.chips > 0 && g.level_up.is_none() && all.is_empty() {
        all.push(News::new(Kind::Back, "Claimed", "Ember Back").paid(g.chips, "chips"));
    }
    if let Some(n) = g.stake {
        all.push(News::new(Kind::Stake, "A bigger spin", format!("Up to {} a spin", chips_text(n))).about("It's open to you now, on every slot."));
    }
    all
}

/// A pot won with a flush in a suit I hadn't won with one in: which of the four the Four Houses take I `had` till now, and what I've `got`.
/// (The last of them brings the achievement and the deck itself: that says it.)
pub fn of_flushes(had: u8, got: u8) -> Option<News> {
    let new = got & !had & progress::EVERY_SUIT;
    if new == 0 || got & progress::EVERY_SUIT == progress::EVERY_SUIT {
        return None;
    }
    let suit = new.trailing_zeros() as u8;
    Some(News::new(Kind::Flush(suit), "For the Four Houses", format!("A flush in {}", super::pages::SUITS[suit as usize])).about(super::pages::still_to_win(got)))
}

/// What I asked for hasn't been done, and why: the house's own "no", or only the way there lost for a moment, which is nobody's no and mends itself.
pub fn of_no(why: &str) -> News {
    if pyr_engine::server::only_lost(why) {
        return News::new(Kind::Closed, "Lost touch with the casino", "Getting you back in").about("Your chips are safe with the house.");
    }
    News::new(Kind::No, "A word from the house", crate::tips::first_up(why))
}

/// Something the casino has told me.
pub fn of_notice(n: &Notice) -> News {
    match n {
        Notice::Said { from, text } => News::new(Kind::Said, "To the whole casino", from.clone()).about(text.clone()),
        Notice::Gift { from, what, note } => {
            let note = if note.is_empty() { String::new() } else { format!("\u{201c}{note}\u{201d}") };
            News::new(Kind::Gift, format!("A gift from {from}"), what.clone()).about(note)
        }
        Notice::Box { name, what } => News::new(Kind::Gift, "The prize box", format!("{name} won it")).about(what.clone()),
        Notice::Closed { table } => News::new(Kind::Closed, "Table closed", table.clone()).about("The chips at it went back to whoever had them."),
    }
}

struct Up {
    id: u64,
    news: News,
    /// How long it's been up, in seconds, not counting while the mouse is on it.
    age: f32,
    pointed: bool,
}

/// Those that are up, and those to come.
#[derive(Default)]
pub struct Desk {
    waiting: VecDeque<(News, Instant)>,
    up: Vec<Up>,
    last: Option<Instant>,
    count: u64,
}

/// How many are up at once where the page's right side is clear `to` so far down from its top: one whatever's there, and more where there's room for them.
/// (Dec 29: in a small window two of them hid whoever sat at a poker table's top right, and what they did, as I was to play.)
pub(crate) fn at_once(to: f32) -> usize {
    1 + ((to - TOP - TALL) / (TALL + BETWEEN)).clamp(0.0, MOST as f32 - 1.0) as usize
}

/// How long one's up before it makes room for the next that's waiting: as long as its words take to read.
fn read_in(n: &News) -> f32 {
    let words = [&n.over, &n.name, &n.about].into_iter().flat_map(|t| t.split_whitespace()).count();
    (1.8 + 0.24 * words as f32).clamp(3.2, STAYS - GOES)
}

impl Desk {
    /// Whether there's nothing up and nothing to come.
    pub(crate) fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.up.is_empty()
    }

    /// Whatever's `of` that isn't told any more, and is gone where it's up (0.18.1: of a slot that's closed).
    pub(crate) fn forgets(&mut self, of: impl Fn(&News) -> bool) {
        self.waiting.retain(|(n, _)| !of(n));
        self.up.retain(|u| !of(&u.news));
    }

    /// All that's up or to come.
    #[cfg(test)]
    pub(crate) fn told(&self) -> impl Iterator<Item = &News> {
        self.up.iter().map(|u| &u.news).chain(self.waiting.iter().map(|(n, _)| n))
    }

    /// Something to say, `after` so long.
    pub fn tell(&mut self, news: News, after: Duration) {
        // (A setting turned one way and then the other: the last word on it takes the place of the one before.)
        if news.kind == Kind::Note {
            self.waiting.retain(|(w, _)| w.kind != Kind::Note || w.over != news.over);
            if let Some(u) = self.up.iter_mut().find(|u| u.news.kind == Kind::Note && u.news.over == news.over) {
                (u.news, u.age) = (news, u.age.min(COMES));
                return;
            }
        }
        // (The same "no", or the same word of how things are, again and again, as something's pressed again and again: it's up already, or about to be.)
        if matches!(news.kind, Kind::No | Kind::Said) {
            if let Some(u) = self.up.iter_mut().find(|u| u.news == news) {
                u.age = u.age.min(COMES);
                return;
            }
            if self.waiting.iter().any(|(w, _)| *w == news) {
                return;
            }
        }
        self.waiting.push_back((news, Instant::now() + after));
        while self.waiting.len() > WAITING {
            self.waiting.pop_front();
        }
    }

    /// `dt` seconds on: those whose time's up go, and the next comes, if there's room for it (`most` at once; and not while they're `held`). What came.
    fn step(&mut self, now: Instant, dt: f32, held: bool, most: usize) -> Option<Kind> {
        for u in &mut self.up {
            // (Under the mouse it's read: it waits, once it's in.)
            if !(u.pointed && (COMES..STAYS - GOES).contains(&u.age)) {
                u.age += dt;
            }
        }
        self.up.retain(|u| u.age < STAYS);
        let ready = self.waiting.front().is_some_and(|(_, at)| *at <= now) && self.last.is_none_or(|at| now >= at + APART);
        if held || !ready {
            return None;
        }
        if self.up.len() >= most {
            // (The first of them that's been read makes room for it.)
            if let Some(u) = self.up.iter_mut().find(|u| !u.pointed && (read_in(&u.news)..STAYS - GOES).contains(&u.age)) {
                u.age = STAYS - GOES;
            }
            return None;
        }
        let (news, _) = self.waiting.pop_front()?;
        let kind = news.kind;
        self.count += 1;
        self.last = Some(now);
        self.up.push(Up { id: self.count, news, age: 0.0, pointed: false });
        Some(kind)
    }

    /// Clicked: it goes now.
    fn send_off(&mut self, id: u64) {
        if let Some(u) = self.up.iter_mut().find(|u| u.id == id) {
            u.age = u.age.max(STAYS - GOES);
        }
    }
}

/// One's words, laid out, and how tall it is with them.
struct Laid {
    over: Arc<Galley>,
    name: Arc<Galley>,
    about: Option<Arc<Galley>>,
    /// The room what it paid takes, at its right.
    paid: f32,
    tall: f32,
}

const PAD: f32 = 12.0;

fn paid_fonts() -> (egui::FontId, egui::FontId) {
    (theme::display_font("anton", 23.0), theme::bold_font(13.5))
}

/// `text` on as few lines as it takes in `w`, and those as even as they'll go: no last word on a line by itself.
fn even(p: &egui::Painter, text: &str, font: egui::FontId, colour: Color32, w: f32, most: usize) -> Arc<Galley> {
    let mut best = lobby::fitted(p, text, font.clone(), colour, w, most);
    let rows = best.rows.len();
    if rows < 2 || best.elided {
        return best;
    }
    let (mut small, mut enough) = (w * 0.45, w);
    for _ in 0..7 {
        let mid = (small + enough) / 2.0;
        let g = lobby::fitted(p, text, font.clone(), colour, mid, rows);
        if g.elided {
            small = mid;
        } else {
            enough = mid;
            best = g;
        }
    }
    best
}

fn laid(p: &egui::Painter, n: &News) -> Laid {
    let paid = n.paid.map_or(0.0, |(k, what)| {
        let (big, small) = paid_fonts();
        let wide = |t: String, f| p.layout_no_wrap(t, f, Color32::WHITE).size().x;
        wide(format!("+{}", chips_text(k)), big).max(wide(what.into(), small)) + 14.0
    });
    let w = WIDE - WORDS - 16.0 - paid;
    let over = lobby::fitted(p, &n.over, theme::display_font("bebas", 16.0), mix(n.kind.ink(), Color32::WHITE, 0.25), w, 1);
    // (All of what the house says: "your bets are as the table shows …", it said.)
    let name = even(p, &n.name, theme::bold_font(17.5), look::SAID, w, if n.kind == Kind::No { 5 } else { 2 });
    // (What's said to everybody is said whole, or as much of it as anybody would read there.)
    let about = (!n.about.is_empty()).then(|| even(p, &n.about, theme::font(14.5), look::QUIET, w, if n.kind == Kind::Said { 6 } else { 2 }));
    let words = over.size().y + name.size().y + about.as_ref().map_or(0.0, |a| 2.0 + a.size().y);
    Laid { over, name, about, paid, tall: (words + 2.0 * PAD).max(2.0 * SEAL_R + 20.0).ceil() }
}

/// One of them in `r`, `age` seconds in; `lit`, under the mouse.
fn plate(p: &egui::Painter, r: Rect, n: &News, l: &Laid, age: f32, lit: f32) {
    let ink = n.kind.ink();
    look::shadow(p, r, ROUND, 1.0);
    look::lacquer(p, r, ROUND, ink, 1.8 + 0.6 * lit);
    // Its rim's lit as it lands, then as quiet as the page's others'.
    let landed = age - COMES;
    let flare = if n.kind.won() { (1.0 - (landed / 0.9).abs()).max(0.0) } else { 0.0 };
    if n.kind == Kind::No {
        look::rim(p, r, ROUND, 1.5, |_, _, _| mix(Color32::from_rgb(150, 44, 44), Color32::from_rgb(255, 120, 108), lit));
    } else {
        look::gold_rim(p, r, ROUND, 1.5, (0.25 + 0.75 * flare).max(lit));
    }
    // The light that goes across it once.
    if n.kind.won() && (0.0..0.75).contains(&landed) {
        let u = landed / 0.75;
        let (x, half) = (r.left() - 60.0 + (r.width() + 120.0) * u, 58.0);
        let inside = r.shrink(1.5);
        let k = 34.0 * (1.0 - (2.0 * u - 1.0).abs()).sqrt();
        let light = Color32::from_rgba_premultiplied(k as u8, (k * 0.84) as u8, (k * 0.56) as u8, 0);
        let q = p.with_clip_rect(p.clip_rect().intersect(inside));
        super::hgrad(&q, Rect::from_min_max(pos2(x - half, inside.top()), pos2(x, inside.bottom())), Color32::TRANSPARENT, light);
        super::hgrad(&q, Rect::from_min_max(pos2(x, inside.top()), pos2(x + half, inside.bottom())), light, Color32::TRANSPARENT);
    }
    // Its seal.
    let c = pos2(r.left() + SEAL, r.center().y);
    radial(p, c, SEAL_R * (1.9 + 0.5 * flare), ink.gamma_multiply(0.20 + 0.25 * flare), Color32::TRANSPARENT);
    let disc = Rect::from_center_size(c, vec2(2.0 * SEAL_R, 2.0 * SEAL_R));
    look::fill(p, disc, SEAL_R, 8, |x, y| {
        let up = 1.0 - ((x - 0.38).powi(2) + (y - 0.30).powi(2)).sqrt();
        mix(Color32::from_rgb(24, 12, 12), mix(Color32::from_rgb(64, 32, 24), ink, 0.18), up.clamp(0.0, 1.0))
    });
    look::gold_rim(p, disc, SEAL_R, 2.0, 0.5 + 0.5 * flare.max(lit));
    let icon = Rect::from_center_size(c, vec2(27.0, 27.0));
    if n.kind != Kind::Back {
        n.kind.icon(p, icon.translate(vec2(0.0, 1.4)), Color32::from_black_alpha(170));
    }
    n.kind.icon(p, icon, if n.kind == Kind::No { ink } else { mix(ink, Color32::from_rgb(255, 236, 190), 0.35) });
    if n.kind.won() && (0.10..0.75).contains(&landed) {
        look::glint(p, c + vec2(0.70, -0.70) * SEAL_R, 17.0, ((landed - 0.10) / 0.65 * std::f32::consts::PI).sin());
    }
    // Its words.
    let x = r.left() + WORDS;
    let words = l.over.size().y + l.name.size().y + l.about.as_ref().map_or(0.0, |a| 2.0 + a.size().y);
    let mut y = r.center().y - words / 2.0;
    for (g, gap) in [Some((&l.over, 0.0)), Some((&l.name, 0.0)), l.about.as_ref().map(|a| (a, 2.0))].into_iter().flatten() {
        p.galley(pos2(x, y + gap), g.clone(), look::SAID);
        y += gap + g.size().y;
    }
    // What it paid.
    if let Some((k, what)) = n.paid {
        let (big, small) = paid_fonts();
        let mid = r.right() - 16.0 - (l.paid - 14.0) / 2.0;
        look::metal(p, pos2(mid, r.center().y - 8.0), Align2::CENTER_CENTER, &format!("+{}", chips_text(k)), big, &look::GOLD, 0.0, (0.25..1.0).contains(&landed).then_some((landed - 0.25) / 0.75));
        p.text(pos2(mid, r.center().y + 15.0), Align2::CENTER_CENTER, what, small, col::GOLD2);
    }
}

/// How solid it is, and how far to the right of its place, `age` seconds in.
fn slid(age: f32) -> (f32, f32) {
    let come = (age / COMES).clamp(0.0, 1.0);
    let go = ((STAYS - age) / GOES).clamp(0.0, 1.0);
    ((come * 1.8).min(1.0) * go, 74.0 * (1.0 - ease_out(come)) + 26.0 * (1.0 - go))
}

/// Bets of mine brought to what this table takes, `lo` to `hi`; `more`: which of its places take something else.
pub fn of_fitted(lo: u64, hi: u64, more: &str) -> News {
    News::new(Kind::Note, "Your bets", "Set to what this table takes").about(format!("{} to {}{more}", chips_text(lo), chips_text(hi)))
}

/// Whether my stack's topped up by itself from now on.
pub fn of_top_up(on: bool) -> News {
    News::new(Kind::Note, "Auto top-up", if on { "On: your stack's kept at the table's most" } else { "It's off" })
}

impl PyrApp {
    /// A word on what I've just done, with the rest of the casino's news: Pyr's own notices are at the foot of the page, over my name and what I'm betting with.
    pub(crate) fn casino_says(&mut self, news: News) {
        self.poker.news.tell(news, Duration::ZERO);
    }

    /// Those that are up, at the top right of the casino's `page`, `most` at once. None come while they're `held` (something bigger's on it).
    pub(crate) fn casino_news(&mut self, ctx: &egui::Context, page: Rect, held: bool, most: usize) {
        // (`PYR_DEV_NEWS=1`: one of every kind, to look at.)
        #[cfg(debug_assertions)]
        if self.poker.news.count == 0 && self.poker.news.waiting.is_empty() && std::env::var_os("PYR_DEV_NEWS").is_some() {
            one_of_each().into_iter().for_each(|n| self.poker.news.tell(n, Duration::from_secs(2)));
        }
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let came = self.poker.news.step(Instant::now(), dt, held, most);
        if came.is_some_and(Kind::won) && !self.poker.casino.mute {
            self.engine.play_poker(Cue::Earned, 0.25, 0.55);
        }
        let desk = &mut self.poker.news;
        if desk.up.is_empty() {
            if !desk.waiting.is_empty() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            return;
        }
        let from = place(page);
        let mut off = None;
        egui::Area::new(egui::Id::new("casino-news")).order(egui::Order::Foreground).fixed_pos(from).show(ctx, |ui| {
            let mut y = from.y;
            for u in &mut desk.up {
                let l = laid(ui.painter(), &u.news);
                // (Those under one that's gone move up into its place.)
                let top = ctx.animate_value_with_time(egui::Id::new(("casino-news", u.id)), y, 0.18);
                let r = Rect::from_min_size(pos2(from.x, top), vec2(WIDE, l.tall));
                let resp = ui.allocate_rect(r, Sense::click());
                u.pointed = resp.hovered();
                if resp.clicked() {
                    off = Some(u.id);
                }
                let lit = ctx.animate_bool_with_time(resp.id.with("lit"), resp.hovered(), 0.12);
                let (solid, aside) = slid(u.age);
                let mut p = ui.painter().with_clip_rect(page);
                p.set_opacity(solid);
                plate(&p, r.translate(vec2(aside, 0.0)), &u.news, &l, u.age, lit);
                y += l.tall + BETWEEN;
            }
        });
        if let Some(id) = off {
            desk.send_off(id);
        }
        ctx.request_repaint();
    }
}

/// Where the first of them goes on a `page` (its top left).
fn place(page: Rect) -> Pos2 {
    pos2(page.right() - WIDE - SIDE, page.top() + TOP)
}

/// One of every kind.
#[cfg(debug_assertions)]
fn one_of_each() -> Vec<News> {
    let mut all = of_gains(
        &GainsView { achievements: vec!["first_win".into()], missions: vec![levels::MISSIONS[0].what.into()], all_missions: true, star: Some(3), stake: Some(100_000_000), ..Default::default() },
        &[(levels::MISSIONS[0].what.into(), levels::MISSIONS[0].chips)],
    );
    all.extend(of_gains(&GainsView { chips: 1_840, ..Default::default() }, &[]));
    all.extend(
        [
            Notice::Gift { from: "Maanix".into(), what: "25,000 chips".into(), note: "for the river you folded".into() },
            Notice::Box { name: "Gonz".into(), what: "25,000 chips and the Inferno card back".into() },
            Notice::Said { from: "Windowlicker".into(), text: "Friday's tournament starts in ten minutes. The winner takes the golden chair, and everybody who sits down gets a drink.".into() },
            Notice::Closed { table: "Blue's table".into() },
        ]
        .iter()
        .map(of_notice),
    );
    all.push(News::new(Kind::Drink, "For your big win", "Mag bought you a drink").paid(5_000, "chips"));
    all.extend(of_flushes(0b1000, 0b1100));
    all.push(News::new(Kind::No, "A word from the house", "That's more chips than you have."));
    all.push(of_fitted(10, 1_000, ", Tie and pairs up to 100"));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(name: &str) -> News {
        News::new(Kind::Mission, "Mission done", name)
    }

    /// "The house says no: connection lost", it said as a server started again (Dec 28).
    #[test]
    fn a_lost_connection_is_nobodys_no() {
        for why in ["connection lost", "not connected", "not connected right now"] {
            let n = of_no(why);
            let said = format!("{} {} {}", n.over, n.name, n.about).to_lowercase();
            assert!(n.kind != Kind::No && !said.split_whitespace().any(|w| ["no", "connected", "connection"].contains(&w)), "{why}: {n:?}");
        }
        assert_eq!(of_no("That's more chips than you have."), News::new(Kind::No, "A word from the house", "That's more chips than you have."));
    }

    /// Where there's less room at the page's right they're up two or one at a time; and none keeps the next waiting longer than it takes to read.
    #[test]
    fn they_leave_the_table_to_be_seen() {
        assert_eq!([0.0, 150.0, 275.0, 276.5, 383.0, 384.5, 2_000.0, f32::INFINITY].map(at_once), [1, 1, 1, 2, 2, 3, 3, 3]);
        let mut d = Desk::default();
        for i in 0..5 {
            d.tell(some(&i.to_string()), Duration::ZERO);
        }
        let (t0, mut most, mut last, mut seen) = (Instant::now() + Duration::from_secs(1), 0, String::new(), Vec::new());
        for i in 0..1_200 {
            d.step(t0 + Duration::from_millis(50 * i), 0.05, false, 1);
            most = most.max(d.up.len());
            if let Some(u) = d.up.first()
                && u.news.name != last
            {
                last = u.news.name.clone();
                seen.push(i as f32 * 0.05);
            }
        }
        assert_eq!((most, last.as_str(), d.up.len()), (1, "4", 0));
        assert!(seen.windows(2).all(|w| (3.2..4.2).contains(&(w[1] - w[0]))), "each is up long enough to be read, and no longer while others wait: {seen:?}");
        // (More words take longer, and never longer than it'd be up by itself.)
        let long = of_notice(&Notice::Said { from: "Windowlicker".into(), text: "Friday's tournament starts in ten minutes. The winner takes the golden chair, and everybody who sits down gets a drink.".into() });
        assert!(read_in(&long) > read_in(&some("Play 20 hands of poker")) + 1.0 && read_in(&long) < STAYS);
    }

    /// Whatever the house says to me is said whole, and as a sentence is. (The longest there are, as its server has them.)
    #[test]
    fn the_house_is_heard_out() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for why in [
                "the dice rolled just then: your bets are as the table shows them",
                "only the game's owner and Game Masters light the Bonfire early: it lights itself when its time comes",
                "That parlay would pay no more than its stake: these picks are all but sure, or the stake is far past what their markets take.",
            ] {
                let n = of_no(why);
                let l = laid(&p, &n);
                assert!(!l.name.elided && l.name.rows.len() <= 5 && l.tall < 170.0, "{why}: {} rows, {} high", l.name.rows.len(), l.tall);
                assert!(n.name.starts_with(char::is_uppercase) && n.name[1..] == why[1..], "{}", n.name);
            }
        });
    }

    /// They come one after another, three at once at the most, the next as one goes; a click sends one off, the mouse keeps it, and none come
    /// while something bigger is on.
    #[test]
    fn they_come_one_by_one_and_go() {
        let mut d = Desk::default();
        let t0 = Instant::now() + Duration::from_secs(1);
        for i in 0..5 {
            d.tell(some(&i.to_string()), Duration::ZERO);
        }
        let names = |d: &Desk| d.up.iter().map(|u| u.news.name.clone()).collect::<Vec<_>>().join("");
        let mut t = t0;
        let mut run = |d: &mut Desk, secs: f32, held: bool| {
            for _ in 0..(secs / 0.05).round() as usize {
                t += Duration::from_millis(50);
                d.step(t, 0.05, held, MOST);
            }
        };
        run(&mut d, 0.3, true);
        assert_eq!(names(&d), "", "held");
        run(&mut d, 0.1, false);
        assert_eq!(names(&d), "0");
        run(&mut d, 0.3, false);
        assert_eq!(names(&d), "0", "the next isn't on its heels");
        run(&mut d, 2.0, false);
        assert_eq!(names(&d), "012", "three at the most");
        // Clicked: it goes, and the next comes.
        let id = d.up[1].id;
        d.send_off(id);
        run(&mut d, 0.6, false);
        assert_eq!(names(&d), "023");
        // Pointed at: it stays as long as it's read, and the rest go on without it.
        d.up[0].pointed = true;
        run(&mut d, 12.0, false);
        assert_eq!(names(&d), "0");
        d.up[0].pointed = false;
        run(&mut d, STAYS, false);
        assert!(d.up.is_empty() && d.waiting.is_empty());
        // What isn't due yet waits; and a flood of them is cut to the newest.
        d.tell(some("later"), Duration::from_secs(3_600));
        run(&mut d, 1.0, false);
        assert!(d.up.is_empty());
        for i in 0..40 {
            d.tell(some(&i.to_string()), Duration::ZERO);
        }
        assert_eq!(d.waiting.len(), WAITING);
        assert_eq!(d.waiting.back().unwrap().0.name, "39");
        // The same "no", over and over, is up once.
        let mut d = Desk::default();
        let no = News::new(Kind::No, "A word from the house", "That's more than you have.");
        d.tell(no.clone(), Duration::ZERO);
        d.step(t0, 0.0, false, MOST);
        for _ in 0..5 {
            d.tell(no.clone(), Duration::ZERO);
        }
        assert_eq!((d.up.len(), d.waiting.len()), (1, 0));
        // And a word of how things are, whether it's up yet or not.
        let word = News::new(Kind::Said, "Everyone's all in", "Their hands and history come once the board is down");
        for _ in 0..5 {
            d.tell(word.clone(), Duration::ZERO);
        }
        assert_eq!((d.up.len(), d.waiting.len()), (1, 1));
        run(&mut d, 1.5, false);
        d.tell(word.clone(), Duration::ZERO);
        assert_eq!((d.up.len(), d.waiting.len()), (2, 0));
        // A setting turned on and off and on again: one word on it, the last; and two people invited are two.
        let mut d = Desk::default();
        for on in [true, false] {
            d.tell(of_top_up(on), Duration::ZERO);
        }
        run(&mut d, 0.1, false);
        assert_eq!((d.up.len(), d.waiting.len(), names(&d).as_str()), (1, 0, "It's off"));
        d.tell(of_top_up(true), Duration::ZERO);
        assert_eq!((d.up.len(), d.waiting.len()), (1, 0));
        assert!(names(&d).starts_with("On:"));
        for who in ["Mara", "Theo"] {
            d.tell(News::new(Kind::Note, who, "Invited to the table"), Duration::ZERO);
        }
        run(&mut d, 2.0, false);
        assert_eq!(d.up.len(), 3);
    }

    /// Whatever the casino has to say it says here: Pyr's own notices come at the foot of the page, over my name, my chips and the buttons (Dec 29, at the
    /// craps table: a blue box over the shooter's plate).
    #[test]
    fn the_casino_says_it_itself() {
        for (file, code) in [
            ("bactable", include_str!("bactable.rs")),
            ("bjtable", include_str!("bjtable.rs")),
            ("crapstable", include_str!("crapstable.rs")),
            ("domtable", include_str!("domtable.rs")),
            ("rltable", include_str!("rltable.rs")),
            ("invite", include_str!("invite.rs")),
            ("mod", include_str!("mod.rs")),
            ("show", include_str!("show.rs")),
            ("poker/table", include_str!("../poker/table.rs")),
            ("poker/buyin", include_str!("../poker/buyin.rs")),
            ("poker/mod", include_str!("../poker/mod.rs")),
        ] {
            assert!(!code.contains("self.toast("), "{file} has a notice of Pyr's own");
        }
    }

    /// Everything a round can bring is said once, with what it paid; the level's own moment isn't said twice; Ember Back only when it's alone.
    #[test]
    fn all_a_round_brings_is_said() {
        let g = GainsView { xp: 40, achievements: vec!["first_win".into(), "no such thing".into()], level_up: Some(2), net: 20, chips: 9_000, tier_up: None, missions: vec!["Win 3 pots".into()], all_missions: true, star: Some(4), stake: Some(20_000_000) };
        let all = of_gains(&g, &[("Win 3 pots".into(), 1_500)]);
        let brief: Vec<_> = all.iter().map(|n| (n.kind, n.name.as_str(), n.paid)).collect();
        assert_eq!(
            brief,
            [
                (Kind::Achievement, "First Blood", Some((100, "XP"))),
                (Kind::Mission, "Win 3 pots", Some((1_500, "chips"))),
                (Kind::Chest, "The day's chest is yours", Some((levels::MISSIONS_CHEST_CHIPS, "chips"))),
                (Kind::Star, "Ember Star 4", Some((levels::STAR_PAYS, "chips"))),
                (Kind::Stake, "Up to 20,000,000 a spin", None),
            ]
        );
        let back = GainsView { chips: 750, ..Default::default() };
        assert_eq!(of_gains(&back, &[]).iter().map(|n| (n.kind, n.paid)).collect::<Vec<_>>(), [(Kind::Back, Some((750, "chips")))]);
        assert!(of_gains(&GainsView { xp: 12, net: -40, ..Default::default() }, &[]).is_empty(), "an ordinary hand brings no news");
        assert!(of_gains(&GainsView { level_up: Some(3), chips: 800, ..Default::default() }, &[]).is_empty(), "a level has its own moment");
    }

    /// A flush in a suit that's new is said, with what's left to win; one in a suit I've had isn't, nor the last of them (that's the achievement's).
    #[test]
    fn a_flush_in_a_new_suit_is_said() {
        let said = |had, got| of_flushes(had, got).map(|n| (n.kind, n.name, n.about));
        let news = |suit, name: &str, about: &str| Some((Kind::Flush(suit), name.to_string(), about.to_string()));
        assert_eq!(said(0, 0b0100), news(2, "A flush in hearts", "Still to win: spades, diamonds and clubs."));
        assert_eq!(said(0b0100, 0b1100), news(3, "A flush in spades", "Still to win: diamonds and clubs."));
        assert_eq!(said(0b1100, 0b1101), news(0, "A flush in clubs", "Only diamonds to go."));
        for (had, got) in [(0, 0), (0b0100, 0b0100), (0b1111, 0b1111), (0b1101, 0b1111), (0b1100, 0b0100)] {
            assert_eq!(said(had, got), None, "{had:04b} to {got:04b}");
        }
    }

    /// Every one's words are inside it, clear of its seal and of what it paid, and it's clear of the page's bar and its foot (where a poker
    /// table's bets are), however long they are and on the smallest page there is.
    #[test]
    fn their_words_are_inside_them() {
        let long = "Someone with a very long name indeed, as names go in some places";
        let mut all: Vec<News> = progress::ACHIEVEMENTS.iter().map(|a| News::new(Kind::Achievement, "Achievement", a.name).about(a.about).paid(a.xp, "XP")).collect();
        all.extend(levels::MISSIONS.iter().map(|m| News::new(Kind::Mission, "Mission done", m.what).paid(m.chips, "chips")));
        all.push(of_notice(&Notice::Gift { from: long.into(), what: "1,000,000 chips and the Golden Phoenix card back".into(), note: "Happy birthday from everybody at the table, and many more of them to come".into() }));
        all.push(of_notice(&Notice::Said { from: long.into(), text: "The Friday tournament starts in ten minutes. ".repeat(9) }));
        all.push(of_notice(&Notice::Box { name: long.into(), what: "25,000 chips".into() }));
        all.push(of_notice(&Notice::Closed { table: long.into() }));
        all.push(News::new(Kind::Star, "Past the last level", "Ember Star 1,204").paid(levels::STAR_PAYS, "chips"));
        all.extend((0..4).filter_map(|suit| of_flushes(0, 1 << suit)));
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let page = Rect::from_min_size(pos2(40.0, 30.0), vec2(640.0, 500.0));
        let _ = ctx.run(Default::default(), |_| {});
        for n in &all {
            let mut r = Rect::NOTHING;
            let out = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                let l = laid(&p, n);
                r = Rect::from_min_size(place(page), vec2(WIDE, l.tall));
                plate(&p, r, n, &l, 2.0, 0.0);
            });
            assert!(page.contains_rect(r) && r.bottom() < page.bottom() - 136.0, "{} is {} tall", n.name, r.height());
            // (No last word on a line by itself, where there's another way to put it.)
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape
                    && let [.., before, last] = &t.galley.rows[..]
                    && !t.galley.elided
                {
                    let words = |r: &egui::epaint::text::PlacedRow| r.row.glyphs.iter().map(|g| g.chr).collect::<String>().split_whitespace().count();
                    assert!(words(last) > 1 || words(before) < 3, "{:?} ends in a word by itself", t.galley.text());
                }
            }
            let paid = n.paid.map(|(k, _)| format!("+{}", chips_text(k)));
            let words: Vec<(String, Rect)> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
            assert!(words.len() >= 2, "{}", n.name);
            for (i, (text, at)) in words.iter().enumerate() {
                assert!(r.shrink(3.0).contains_rect(*at), "{text:?} is off the plate: {at:?} in {r:?}");
                assert!(at.left() > r.left() + SEAL + SEAL_R, "{text:?} is under the seal");
                for (other, there) in &words[..i] {
                    assert!(!at.shrink(0.5).intersects(there.shrink(0.5)), "{text:?} is over {other:?}");
                }
            }
            // (What it paid is cut in metal, which isn't text: its room is kept clear of the rest.)
            if paid.is_some() {
                let l = { let mut l = None; let _ = ctx.run(Default::default(), |ctx| l = Some(laid(&ctx.layer_painter(egui::LayerId::background()), n))); l.unwrap() };
                let clear = r.right() - 16.0 - l.paid;
                for (text, at) in words.iter().filter(|w| !["XP", "chips"].contains(&w.0.as_str())) {
                    assert!(at.right() <= clear + 1.0, "{text:?} runs into what it paid");
                }
            }
        }
    }
}
