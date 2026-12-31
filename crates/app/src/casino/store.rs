//! The casino's store (0.16.32; what's in it and for how much: `pyr_poker::store`). Blue, Dec 24, 2026: "Pyr Casino needs a store to sell chips, cards packs, and
//! whatever we can reasonably monetize on within the casino … make it amazing". The money's name is Lux, his pick. A test: it's there for the server's owner alone,
//! and nothing's charged for anything.
//!
//! The vault and what I have at the top of the page, and the way to each part of it; the chests and the packs of cards, with what may be in one and how often said
//! on it before it's bought; the looks one by one; chips; and Lux. What's opened is opened on a stage of its own (`opening`); the people out of the packs go in an
//! album (`album`). Everything's on black velvet under a light of its own: that's what the pictures were painted on.

use std::hash::Hash;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::avatars::Avatar;
use pyr_poker::net::{RecordView, ToServer};
use pyr_poker::progress::{self, Kind, Unlock};
use pyr_poker::store::{self, CHIPS, Case, Finish, Good, LUX, May, Price, Rarity, StoreView, WARES, Ware};

use super::lobby::{self, GAP, SIDE, fitted, part_head};
use super::look::{self, Metal, ROUND};
use super::news::{Kind as Told, News};
use super::pages::{room, side_by_side};
use super::{chips, chips_text, col, mix, radial, sharp};
use crate::app::PyrApp;
use crate::poker::{cards, cast, felt, looks, table};
use crate::theme;

/// Lux's own light: ice, and the violet in it.
pub const ICE: Color32 = Color32::from_rgb(0xe2, 0xdc, 0xff);
pub const VIOLET: Color32 = Color32::from_rgb(0x9c, 0x88, 0xff);

/// Lettering in its crystal.
pub static CRYSTAL: Metal = Metal {
    face: &[
        (0.0, Color32::from_rgb(255, 255, 255)),
        (0.30, Color32::from_rgb(230, 224, 255)),
        (0.53, Color32::from_rgb(176, 172, 255)),
        (0.57, Color32::from_rgb(112, 122, 220)),
        (0.80, Color32::from_rgb(180, 216, 255)),
        (1.0, Color32::from_rgb(248, 252, 255)),
    ],
    edge: Color32::from_rgb(22, 16, 58),
    glow: Color32::from_rgb(146, 124, 255),
};

/// How seldom something is, as a colour.
pub fn tint(r: Rarity) -> Color32 {
    match r {
        Rarity::Common => Color32::from_rgb(0xc8, 0xa0, 0x78),
        Rarity::Rare => Color32::from_rgb(0x4e, 0xa6, 0xff),
        Rarity::Epic => Color32::from_rgb(0xb4, 0x6e, 0xff),
        Rarity::Legendary => Color32::from_rgb(0xff, 0xa0, 0x30),
    }
}

/// The parts of the page, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Chests,
    Packs,
    Looks,
    Chips,
    Lux,
}

impl Part {
    const ALL: [Part; 5] = [Part::Chests, Part::Packs, Part::Looks, Part::Chips, Part::Lux];

    fn name(self) -> &'static str {
        match self {
            Part::Chests => "Chests",
            Part::Packs => "Card packs",
            Part::Looks => "Looks",
            Part::Chips => "Chips",
            Part::Lux => "Lux",
        }
    }

    fn sub(self) -> &'static str {
        match self {
            Part::Chests => "What may be in one, and how often, is written on it",
            Part::Packs => "Five people from Emberwick in each. Four of a kind make a finer one",
            Part::Looks => "For you and your table to look at. None of them helps you win",
            Part::Chips => "To play with. They're never worth money, and never cash out",
            Part::Lux => "What you pay with in here",
        }
    }

    fn art(self) -> &'static str {
        match self {
            Part::Chests => "store-chest1",
            Part::Packs => "store-pack2",
            Part::Looks => "",
            Part::Chips => "store-chips1",
            Part::Lux => "store-lux1",
        }
    }

    fn colour(self) -> Color32 {
        match self {
            Part::Chests => Color32::from_rgb(230, 64, 52),
            Part::Packs => Color32::from_rgb(96, 190, 220),
            Part::Looks => Color32::from_rgb(255, 128, 40),
            Part::Chips => col::GOLD,
            Part::Lux => VIOLET,
        }
    }
}

/// What chips are, and aren't. (Where there's a store some are to be had for Lux; nothing's ever to be had for chips.)
pub fn only_play(store: bool) -> &'static str {
    if store { "Play chips only: they're never worth money, and can't be cashed out." } else { "Play chips only: they can't be bought or cashed out." }
}

/// What the store's page keeps between frames.
#[derive(Default)]
pub struct StoreUi {
    /// Whether there's a store for me on the server whose casino this is, and which that is (by its key).
    pub here: bool,
    of: String,
    /// When it was last asked how it stands.
    asked: Option<Instant>,
    /// Bought, and not come yet.
    coming: Option<Coming>,
    /// What was pressed last to have it, and when: a double click isn't two. And what's pressed till then isn't meant for what's under it (a stage just shut).
    pressed: Option<(Good, Instant)>,
    deaf_till: Option<Instant>,
    /// Which windows are up, and since when they've been those.
    up: ([Option<Good>; 3], Option<Instant>),
    /// What's being opened.
    pub(super) stage: Option<super::opening::Stage>,
    /// All that may be in one of them; a look being looked at; what I hadn't the Lux for.
    odds: Option<Good>,
    look: Option<&'static Ware>,
    short: Option<Good>,
    /// Which kind of look is on the shelf (none: all of them).
    shelf: Option<Kind>,
    pub(super) album: Option<super::album::Open>,
    to: Option<Part>,
    /// My Lux as it's shown: it counts to what it is.
    shown: Option<f64>,
}

/// Something bought that hasn't come yet: the click, what it is, what I had before it, and since when.
struct Coming {
    once: u64,
    good: Good,
    before: store::Purse,
    since: Instant,
}

/// The same thing pressed again this soon after is a double click.
const TWICE: Duration = Duration::from_millis(600);
/// And this soon after a stage's shut, whatever's pressed was meant for that.
const SHUT: Duration = Duration::from_millis(350);

impl StoreUi {
    /// Whether something's being opened: nothing else comes up over that.
    pub fn opening(&self) -> bool {
        self.stage.is_some()
    }

    /// The casino this is over now (`key`), and whether there's a store for me in it. Nothing of another's goes along: a chest left open there lay over this one's
    /// page, or hid all the news where there's no store, and "Another" was bought here.
    pub fn at(&mut self, key: &str, here: bool) {
        if self.of != key {
            *self = StoreUi { of: key.to_string(), ..StoreUi::default() };
        }
        self.here = here;
    }

    /// Which windows are up now (told each frame).
    fn windows(&mut self, now: Instant) {
        let up = [self.odds, self.look.map(Good::Look), self.short];
        if up != self.up.0 {
            // (One that's shut leaves what was under it, and that's been there.)
            let came = up.iter().zip(&self.up.0).any(|(now, was)| now.is_some() && now != was);
            self.up = (up, if came { Some(now) } else { self.up.1 });
        }
    }

    /// A window has only just come up: whatever's pressed was meant for what brought it, twice. (Short of a chest, the second of two clicks was on a bundle for
    /// $20, or beside the window, and shut it: nothing seemed to have happened at all.)
    fn just_up(&self, now: Instant) -> bool {
        self.up.1.is_some_and(|t| now.duration_since(t) < TWICE)
    }

    /// Whether a click on `g` is one to be heard: not the second of two, nor one that was on its way as a stage was shut, or as a window came up.
    fn heard(&mut self, g: Good, now: Instant) -> bool {
        if self.just_up(now) || self.deaf_till.is_some_and(|t| now < t) || self.pressed.is_some_and(|(p, at)| p == g && now.duration_since(at) < TWICE) {
            return false;
        }
        self.pressed = Some((g, now));
        true
    }

    /// The stage has been shut.
    pub(super) fn stage_shut(&mut self, now: Instant) {
        self.deaf_till = Some(now + SHUT);
    }
}

/// What it costs, as the server says it.
fn price(v: &StoreView, g: Good) -> Price {
    let id = g.id();
    v.prices.iter().find(|p| p.0 == id).map_or(g.price(), |p| p.1)
}

pub(super) fn in_lux(v: &StoreView, g: Good) -> u64 {
    if let Price::Lux(n) = price(v, g) { n } else { 0 }
}

/// Dollars and cents.
fn dollars(cents: u64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// How much more Lux a dollar brings in this bundle than in the smallest, in hundredths of it.
fn more_for_it(i: usize) -> u64 {
    let each = |i: usize| LUX[i].1 as f64 / LUX[i].2 as f64;
    // (Never said to be more than it is. A hair over, for what a float makes of an even tenth.)
    ((each(i) / each(0) - 1.0) * 100.0 + 1e-6).floor() as u64
}

/// The smallest bundle of Lux that covers what I'm short of (the biggest, if none does).
fn enough(short: u64) -> usize {
    LUX.iter().position(|l| l.1 >= short).unwrap_or(LUX.len() - 1)
}

/// How likely something is, said short. (Nothing's said to be sure that isn't: what's only as good as sure is 99.9%.)
fn chance(k: f64) -> String {
    match k {
        k if k > 0.999_999 => "Always".into(),
        k if k >= 0.995 => format!("{:.1}%", (k * 1_000.0).floor() / 10.0),
        k if k <= 0.0 => "Never".into(),
        k if k >= 0.10 => format!("{:.0}%", k * 100.0),
        k if k >= 0.01 => format!("{:.1}%", k * 100.0),
        k => format!("{:.2}%", k * 100.0),
    }
}

/// What there may be, in words; and how seldom it is.
fn may_words(m: May) -> (String, Rarity) {
    match m {
        May::Chips(n) => (format!("{} chips", chips_text(n)), Rarity::Common),
        May::Card(f) => (format!("A {} card", f.name()), match f { Finish::Plain => Rarity::Common, Finish::Foil => Rarity::Rare, Finish::Gold => Rarity::Epic }),
        May::Look(r) => (format!("{} {} look", if matches!(r, Rarity::Epic) { "An" } else { "A" }, r.name()), r),
    }
}

/// The light of a card so finished: ice for foil, and gold for gold. (In the violet of whatever's as seldom, a gold card's name didn't look like gold.)
pub(super) fn finish_light(f: Finish) -> Color32 {
    match f {
        Finish::Plain => tint(Rarity::Common),
        Finish::Foil => Color32::from_rgb(0x74, 0xc0, 0xff),
        Finish::Gold => Color32::from_rgb(0xff, 0xc4, 0x50),
    }
}

/// The colour it's written in, on a chest or a pack.
fn may_light(m: May) -> Color32 {
    if let May::Card(f) = m { finish_light(f) } else { tint(may_words(m).1) }
}

/// What's worth playing for in one, on its card: the rarest first, three at the most.
fn best(of: &Case) -> Vec<(May, f64)> {
    let mut all: Vec<(May, f64)> = store::odds(of).into_iter().filter(|(m, _)| may_words(*m).1 > Rarity::Common).collect();
    all.sort_by(|a, b| may_words(b.0).1.cmp(&may_words(a.0).1).then(a.1.total_cmp(&b.1)));
    // (In a pack it's the cards; in a chest, the looks.)
    let looks = all.iter().any(|(m, _)| matches!(m, May::Look(_)));
    all.retain(|(m, _)| !looks || matches!(m, May::Look(_)));
    all.truncate(3);
    all
}

/// So much of something, by the name of the heap it's in: "A stack of chips", "Towers of chips".
fn heap(name: &str, of: &str) -> String {
    if name.ends_with('s') { format!("{name} of {of}") } else { format!("A {} of {of}", name.to_lowercase()) }
}

/// Its picture, its colour, and what its name's cast in.
pub(super) fn dress(g: Good) -> (&'static str, Color32, &'static Metal) {
    match g {
        Good::Chest(0) => ("store-chest0", Color32::from_rgb(255, 116, 40), &look::EMBER),
        Good::Chest(1) => ("store-chest1", Color32::from_rgb(235, 54, 54), &look::GOLD),
        Good::Chest(_) => ("store-chest2", Color32::from_rgb(255, 190, 80), &look::GOLD),
        Good::Pack(0) => ("store-pack0", Color32::from_rgb(255, 104, 36), &look::EMBER),
        Good::Pack(1) => ("store-pack1", Color32::from_rgb(240, 186, 76), &look::GOLD),
        Good::Pack(_) => ("store-pack2", Color32::from_rgb(128, 156, 255), &CRYSTAL),
        Good::Chips(0) => ("store-chips0", Color32::from_rgb(230, 104, 60), &look::GOLD),
        Good::Chips(1) => ("store-chips1", Color32::from_rgb(210, 90, 160), &look::GOLD),
        Good::Chips(_) => ("store-chips2", col::GOLD, &look::GOLD),
        Good::Lux(0) => ("store-lux0", VIOLET, &CRYSTAL),
        Good::Lux(1) => ("store-lux1", VIOLET, &CRYSTAL),
        Good::Lux(2) => ("store-lux2", VIOLET, &CRYSTAL),
        Good::Lux(_) => ("store-lux3", VIOLET, &CRYSTAL),
        Good::Look(w) => ("", tint(w.rarity), &look::GOLD),
    }
}

// ---- Lux ----

/// Lux's mark: a star cut from crystal, `r` from its middle to its points. (Drawn, so it's sharp however small.)
pub fn star(p: &Painter, c: Pos2, r: f32) {
    let at = |i: usize| {
        let (y, x) = ((i % 8) as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2).sin_cos();
        c + vec2(x, y) * r * if i % 2 == 0 { 1.0 } else { 0.36 }
    };
    // (Each point has a light side and a dark one, as a cut stone has.)
    const FACE: [Color32; 8] = [
        Color32::from_rgb(196, 214, 255),
        Color32::from_rgb(158, 142, 250),
        Color32::from_rgb(214, 190, 255),
        Color32::from_rgb(132, 150, 246),
        Color32::from_rgb(150, 160, 250),
        Color32::from_rgb(222, 236, 255),
        Color32::from_rgb(170, 150, 255),
        Color32::from_rgb(240, 244, 255),
    ];
    let mut m = Mesh::default();
    for (i, k) in FACE.into_iter().enumerate() {
        let b = m.vertices.len() as u32;
        m.colored_vertex(c, Color32::WHITE);
        m.colored_vertex(at(i), k);
        m.colored_vertex(at(i + 1), k);
        m.add_triangle(b, b + 1, b + 2);
    }
    p.add(Shape::mesh(m));
    p.add(Shape::closed_line((0..8).map(at).collect(), Stroke::new((0.07 * r).clamp(0.7, 1.6), Color32::from_rgb(0xf6, 0xf3, 0xff))));
}

/// So much Lux, its star before it. Where that is.
pub fn amount(p: &Painter, at: Pos2, align: Align2, n: u64, size: f32, ink: Color32) -> Rect {
    let g = p.layout_no_wrap(chips_text(n), theme::bold_font(size), ink);
    let (r, gap) = (size * 0.60, size * 0.30);
    let all = align.anchor_size(at, vec2(2.0 * r + gap + g.size().x, g.size().y.max(2.0 * r)));
    star(p, pos2(all.left() + r, all.center().y), r);
    p.galley(pos2(all.left() + 2.0 * r + gap, all.center().y - g.size().y / 2.0), g, ink);
    all
}

/// What there is to press to have it: gold, and what it costs set into it.
pub fn price_button(ui: &mut egui::Ui, r: Rect, id: impl Hash, words: &str, lux: u64) -> Response {
    let resp = ui.interact(r, ui.id().with(("price", id)), Sense::click());
    let p = ui.painter().clone();
    look::gold_face(&p, &resp, r, 11.0);
    let r = r.translate(vec2(0.0, if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 }));
    let size = 17.0;
    // (Nothing to pay: the word for it.)
    let free = lux == 0;
    let wide = p.layout_no_wrap(if free { "Free".into() } else { chips_text(lux) }, theme::bold_font(size), ICE).size().x + if free { 0.0 } else { size * 1.5 } + 24.0;
    let set = Rect::from_min_max(pos2((r.right() - 6.0 - wide).max(r.left() + 6.0), r.top() + 6.0), r.max - vec2(6.0, 6.0));
    look::fill(&p, set, 7.0, 1, |_, y| mix(Color32::from_rgb(16, 10, 30), Color32::from_rgb(44, 32, 78), y));
    // (Set into the gold: its own shadow along the top, the light on the edge below it.)
    look::rim(&p, set, 7.0, 1.0, |_, out, _| if out.y < 0.0 { Color32::from_black_alpha((-190.0 * out.y) as u8) } else { Color32::from_rgba_unmultiplied(255, 244, 204, (130.0 * out.y) as u8) });
    if free {
        p.text(set.center(), Align2::CENTER_CENTER, "Free", theme::bold_font(size), ICE);
    } else {
        amount(&p, set.center(), Align2::CENTER_CENTER, lux, size, ICE);
    }
    let mid = pos2((r.left() + set.left()) / 2.0 + 1.0, r.center().y);
    if set.left() - r.left() > 34.0 {
        p.text(mid + vec2(0.0, 1.0), Align2::CENTER_CENTER, words, theme::bold_font(17.0), Color32::from_rgba_unmultiplied(255, 244, 204, 120));
        p.text(mid, Align2::CENTER_CENTER, words, theme::bold_font(17.0), look::INK);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{words} for {} Lux", chips_text(lux))));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---- What's shown on velvet ----

/// `name`'s picture (it was painted on black) on black velvet in `r`, a light on it in its colour; nearer as it's pointed at (`hot`), with sparks going up.
/// `shape`: how wide it is for its height.
fn on_velvet(p: &Painter, r: Rect, name: &str, shape: f32, colour: Color32, hot: f32, t: f32) {
    if look::off(p, r, 0.0) {
        return;
    }
    look::fill(p, r, 12.0, 1, |_, _| Color32::BLACK);
    let q = p.with_clip_rect(r.shrink(1.0).intersect(p.clip_rect()));
    let still = Rect::from_center_size(r.center(), on_it(r.size(), shape));
    if let Some((t, at)) = sharp::tex(p, name, (0, 1), still, (0.5, 0.5)) {
        // (The picture it has for its size, a little bigger: not one made anew for every step of it.)
        let at = Rect::from_center_size(at.center() - vec2(0.0, 3.0 * hot), at.size() * (1.0 + 0.05 * hot));
        q.add(egui::epaint::RectShape::filled(at, CornerRadius::ZERO, Color32::from_gray((232.0 + 23.0 * hot) as u8)).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
    }
    // The light on the velvet under it, added over the black it's painted on.
    let low = pos2(r.center().x, r.bottom() - r.height() * 0.10);
    radial(&q, low, r.width() * 0.62, looks::added(colour, 0.13 + 0.16 * hot), Color32::TRANSPARENT);
    looks::sparks(&q, r, colour, 12, t, hot);
    look::rim(p, r, 12.0, 1.0, |_, out, _| mix(Color32::from_rgb(20, 12, 14), mix(colour, col::GOLD_DARK, 0.4), (0.35 + 0.35 * out.y).clamp(0.0, 1.0) + 0.3 * hot));
}

/// How big a picture so wide for its height is on velvet this big.
fn on_it(velvet: egui::Vec2, shape: f32) -> egui::Vec2 {
    let high = (velvet.y * 0.98).min(velvet.x / shape * 0.98);
    vec2(high * shape, high)
}

/// How high a bundle's velvet is, `w` wide.
fn bundle_high(w: f32) -> f32 {
    (w * 0.62).clamp(150.0, 240.0)
}

/// How high a chest's or a pack's velvet is, `w` wide; and how high its whole card.
fn velvet_high(w: f32) -> f32 {
    (w * 0.57).clamp(170.0, 250.0)
}

/// What's in one for sure, on a card so wide.
fn for_sure(p: &Painter, sure: &str, w: f32) -> std::sync::Arc<egui::Galley> {
    fitted(p, sure, theme::font(15.0), look::SAID, w - 36.0, 2)
}

fn case_high(w: f32) -> f32 {
    velvet_high(w) + 8.0 + 72.0 + 3.0 * 22.0 + 12.0 + 48.0 + 14.0
}

/// How a look appears to whoever's across the table, in the middle of `r`: worn by `who`.
pub(super) fn look_shown(p: &Painter, r: Rect, id: &str, who: &'static Avatar, hot: f32, t: f32) {
    let Some(c) = progress::cosmetic(id) else { return };
    let (mid, k) = (r.center(), (r.height() / 116.0).min(r.width() / 146.0));
    match c.kind {
        Kind::Felt => felt::little(p, mid, 62.0 * k, 37.0 * k, id),
        Kind::CardBack => {
            // (Two of them, as they're held.)
            let card = vec2(58.0, 81.0) * k;
            for (x, y) in [(-19.0f32, -4.0f32), (19.0, 6.0)] {
                let at = Rect::from_center_size(mid + vec2(x, y) * k, card);
                p.add(egui::epaint::RectShape::filled(at.translate(vec2(0.0, 5.0 * k)), CornerRadius::same((6.0 * k) as u8), Color32::from_black_alpha(150)).with_blur_width(10.0));
                cards::back(p, at, id);
            }
        }
        Kind::Chips => {
            for (x, these) in [(-33.0, &[1_000u64, 1_000, 1_000][..]), (33.0, &[25, 25][..]), (0.0, &[500, 500, 500, 500][..])] {
                chips::stack(p, mid + vec2(x * k, if x == 0.0 { 17.0 } else { 6.0 } * k), 22.0 * k, these, chips::STEP, id);
            }
        }
        Kind::Frame => {
            let at = mid + vec2(0.0, 9.0 * k);
            let colour = table::frame_color(id).unwrap_or(Color32::from_rgb(0x6a, 0x54, 0x46));
            p.circle_filled(at, 34.0 * k, Color32::from_rgb(0x12, 0x0d, 0x0e));
            looks::ring(p, at, 38.0 * k, 5.0 * k, id, colour, t);
            cast::person(p, who, at, 33.0 * k, &cast::Mood { came: 1.0, ..Default::default() }, 5);
        }
        Kind::Fire => {
            let at = mid + vec2(0.0, 18.0 * k);
            looks::ring(p, at, 34.0 * k, 4.5 * k, "", Color32::from_rgb(0x6a, 0x54, 0x46), t);
            cast::person(p, who, at, 30.0 * k, &cast::Mood { came: 1.0, all_in: 0.86 + 0.14 * hot, fire: looks::Fire::of(id), ..Default::default() }, 3);
        }
        Kind::Light => {
            let at = mid + vec2(0.0, 14.0 * k);
            // (As it is once they've won, for good.)
            cast::person(p, who, at, 28.0 * k, &cast::Mood { came: 1.0, won: Some(3.0), light: looks::Light::of(id), ..Default::default() }, 4);
        }
        Kind::Deck => {
            // (Three of it, fanned out: a king, an ace and a queen. A card isn't drawn leaning, so they're a step apart.)
            let card = vec2(56.0, 78.4) * k;
            for (i, (rank, suit)) in [(11, 2), (12, 3), (10, 0)].into_iter().enumerate() {
                let at = mid + vec2((i as f32 - 1.0) * 34.0, [5.0, -4.0, 5.0][i]) * k;
                cards::of(cards::Faces::Houses, p, Rect::from_center_size(at, card), pyr_poker::cards::Card::new(rank, suit), false, false);
            }
        }
    }
}

/// What a kind of look is, in a word or two.
fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Fire => "All-in fire",
        Kind::Light => "Win light",
        Kind::Frame => "Ring",
        Kind::CardBack => "Card back",
        Kind::Chips => "Chips",
        Kind::Felt => "Table",
        Kind::Deck => "Deck",
    }
}

/// What it does, and who sees it. (The cloth and the chips are as I have them, on my own screen: everybody else sees theirs.)
fn kind_does(k: Kind) -> &'static str {
    match k {
        Kind::Fire => "Burns round you when you're all in, for the whole table to see",
        Kind::Light => "Comes up behind you when you win a hand, for the whole table to see",
        Kind::Frame => "Round you at every poker table, for everybody to see",
        Kind::CardBack => "On the back of your cards, for everybody to see",
        Kind::Chips => "Every chip in the casino, as you see it",
        Kind::Felt => "Every poker table you sit at, as you see it",
        Kind::Deck => "Every card in the casino, as you see it",
    }
}

/// What it's put on with, and what's said once it is: a deck isn't worn.
pub(super) fn put_on(k: Kind) -> (&'static str, &'static str) {
    match k {
        Kind::Fire | Kind::Light | Kind::Frame => ("Put it on", "You're wearing it"),
        Kind::CardBack | Kind::Chips | Kind::Felt | Kind::Deck => ("Play with it", "You're playing with it"),
    }
}

/// The same for a whole shelf of them.
fn shelf_name(k: Option<Kind>) -> &'static str {
    match k {
        None => "All",
        Some(Kind::Fire) => "Fires",
        Some(Kind::Light) => "Lights",
        Some(Kind::Frame) => "Rings",
        Some(Kind::CardBack) => "Card backs",
        Some(Kind::Chips) => "Chips",
        Some(Kind::Felt) => "Tables",
        Some(Kind::Deck) => "Decks",
    }
}

const SHELVES: [Option<Kind>; 8] = [None, Some(Kind::Fire), Some(Kind::Light), Some(Kind::Frame), Some(Kind::Deck), Some(Kind::CardBack), Some(Kind::Chips), Some(Kind::Felt)];

/// The looks on a shelf, the rarest first.
fn on_the_shelf(k: Option<Kind>) -> Vec<&'static Ware> {
    let mut these: Vec<&'static Ware> = WARES.iter().filter(|w| k.is_none_or(|k| progress::cosmetic(w.id).is_some_and(|c| c.kind == k))).collect();
    these.sort_by_key(|w| std::cmp::Reverse(w.rarity));
    these
}

/// The least a look's card on the shelf is wide; and how high its velvet is, and all of it, when it's `w` wide.
const LOOK: f32 = 190.0;

fn look_high(w: f32) -> (f32, f32) {
    let velvet = (w * 0.68).clamp(122.0, 172.0);
    (velvet, velvet + 88.0)
}

/// How many looks go side by side on a page with `w` for them, and how wide each is: as many as there's room for, or a few less where the last row's fuller
/// that way (of twenty-one by fives, the last was one by itself). A shelf with only a few has them no bigger than that.
fn looks_across(w: f32, n: usize) -> (usize, f32) {
    let most = ((w + GAP) / (LOOK + GAP)).floor().max(2.0) as usize;
    let missing = |per: usize| (per - n % per) % per;
    let per = if n <= most { most } else { ((2 * most).div_ceil(3).max(2)..=most).rev().min_by_key(|p| missing(*p)).unwrap_or(most) };
    let wide = (w - (per - 1) as f32 * GAP) / per as f32;
    (per, if n >= per { wide } else { wide.min(LOOK * 1.2) })
}

impl PyrApp {
    /// Whether the store's open to me here.
    pub(crate) fn in_the_store(s: &ServerView) -> bool {
        s.has(pyr_proto::control::STORE_FEATURE)
    }

    /// Who a look's shown on: whoever I play as; whoever has the front seat here, for whoever hasn't picked anybody.
    pub(super) fn worn_by(&self, s: &ServerView) -> &'static Avatar {
        self.plays_as(s).flatten().unwrap_or_else(|| s.poker.cast.front_seat(&s.poker.face))
    }

    /// How it stands, asked for now and then while it's shown.
    pub(super) fn store_kept(&mut self, s: &ServerView) {
        let ask = &mut self.poker.casino.store.asked;
        if ask.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            *ask = Some(Instant::now());
            self.engine.store_ask(&s.key);
        }
    }

    /// The page.
    pub(crate) fn store_page(&mut self, ui: &mut egui::Ui, s: &ServerView) {
        self.store_kept(s);
        let Some(v) = s.poker.store.clone() else {
            room(ui, 320.0, |ui, r| {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "Opening the vault…", theme::font(17.0), look::QUIET);
            });
            return;
        };
        self.vault(ui, s, &v);
        ui.add_space(GAP);
        self.ways_in(ui);
        for part in Part::ALL {
            ui.add_space(26.0);
            if self.poker.casino.store.to == Some(part) {
                self.poker.casino.store.to = None;
                let at = ui.cursor().min;
                ui.scroll_to_rect(Rect::from_min_size(pos2(at.x, at.y - 10.0), vec2(1.0, 1.0)), Some(egui::Align::TOP));
            }
            part_head(ui, part.name(), part.sub(), None);
            match part {
                Part::Chests => self.cases(ui, s, &v, (0..store::CHESTS.len()).map(Good::Chest).collect()),
                Part::Packs => {
                    self.album_band(ui, &v);
                    ui.add_space(GAP);
                    self.cases(ui, s, &v, (0..store::PACKS.len()).map(Good::Pack).collect());
                }
                Part::Looks => self.shelf(ui, s, &v),
                Part::Chips => self.bundles(ui, s, &v, (0..CHIPS.len()).map(Good::Chips).collect()),
                Part::Lux => self.bundles(ui, s, &v, (0..LUX.len()).map(Good::Lux).collect()),
            }
        }
        ui.add_space(20.0);
        room(ui, 44.0, |ui, r| {
            let words = "This store is a test. Only you can see it, nothing's charged, and what you have from it is wiped before it ever opens to anybody.";
            let g = ui.painter().layout(words.into(), theme::font(14.5), look::FAINT, r.width());
            ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.top()), g, look::FAINT);
        });
        // (The fires burn, the sparks go up.)
        if self.ui.anim_on {
            super::pace::ask(ui.ctx(), super::pace::PACE);
        }
    }

    /// Its pictures got ready, as the way to it's pointed at: they're there when it opens. (Blue, of the Skins page: "can you make them there before I get there,
    /// so it just looks smooth".)
    pub(crate) fn store_soon(&self, p: &Painter, page: f32) {
        let w = page - 2.0 * SIDE;
        let of = |least: f32, n: usize| {
            let per = ((w + GAP) / (least + GAP)).floor().clamp(1.0, n as f32);
            (w - (per - 1.0) * GAP) / per
        };
        let case = of(250.0, 3);
        for g in Good::all().filter(|g| !matches!(g, Good::Look(_))) {
            let (velvet, shape) = match g {
                Good::Chest(_) => (vec2(case - 16.0, velvet_high(case)), 1.0),
                Good::Pack(_) => (vec2(case - 16.0, velvet_high(case)), 0.75),
                _ => {
                    let bundle = of(230.0, if matches!(g, Good::Lux(_)) { LUX.len() } else { CHIPS.len() });
                    (vec2(bundle - 16.0, bundle_high(bundle)), 1.0)
                }
            };
            sharp::ready(p, dress(g).0, (0, 1), Rect::from_center_size(Pos2::ZERO, on_it(velvet, shape)), (0.5, 0.5));
        }
    }

    /// The vault, and what I have.
    fn vault(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView) {
        let h = ((ui.available_width() - 2.0 * SIDE) * 0.22).clamp(264.0, 310.0);
        room(ui, h, |ui, r| {
            let p = ui.painter().clone();
            let t = ui.input(|i| i.time);
            self.backdrop(&p, "store-hero", r, (0.5, 0.5), 2.333, Color32::from_rgb(9, 6, 9));
            // (As wide as it is, wherever there's room; and never over what I have, under it.)
            let g = lobby::whole(&p, &VAULT, theme::font(16.0), col::TEXT, vault_words(r.width()), 2);
            // (The picture's dark for the words on its left. Where they go further than that, on a narrow page, so does the dark.)
            let end = (28.0 + g.size().x + 90.0) / r.width();
            if end > 0.55 {
                look::fill(&p, r, ROUND, 24, |u, _| Color32::from_black_alpha((200.0 * (1.0 - (u / end.min(1.0)).powi(4)).clamp(0.0, 1.0)) as u8));
            }
            radial(&p.with_clip_rect(r.shrink(3.0).intersect(p.clip_rect())), r.left_top() + vec2(80.0, 30.0), 260.0, looks::added(VIOLET, 0.16), Color32::TRANSPARENT);
            look::gold_rim(&p, r, ROUND, 1.5, 0.35);
            let x = r.left() + 28.0;
            p.text(pos2(x, r.top() + 30.0), Align2::LEFT_CENTER, "PYR CASINO STORE", theme::display_font("bebas", 18.0), mix(VIOLET, Color32::WHITE, 0.45));
            look::metal(&p, pos2(x, r.top() + 72.0), Align2::LEFT_CENTER, "THE VAULT", theme::display_font("anton", 50.0), &look::GOLD, 0.8, look::gleam(t, 7.0, 0.0));
            p.galley(pos2(x, r.top() + 106.0), g, col::TEXT);
            // What I have.
            let y = r.bottom() - 92.0;
            star(&p, pos2(x + 17.0, y), 19.0 + 0.8 * (t * 1.7).sin() as f32);
            look::glint(&p, pos2(x + 17.0, y), 26.0, 0.45 + 0.35 * (t * 0.9).sin() as f32);
            let n = look::metal(&p, pos2(x + 46.0, y), Align2::LEFT_CENTER, &chips_text(self.lux_shown(ui.ctx(), v)), theme::display_font("anton", 36.0), &CRYSTAL, 0.8, look::gleam(t, 7.0, 3.0));
            p.text(pos2(n.right() + 12.0, y + 4.0), Align2::LEFT_CENTER, "Lux", theme::display_font("bebas", 24.0), mix(VIOLET, Color32::WHITE, 0.5));
            // (Whoever's never been in here has something to open first, and it costs them nothing.)
            let gift = Good::Chest(0).is_first(&v.purse);
            let mut b = Rect::from_min_size(pos2(x, r.bottom() - 62.0), vec2(if gift { 214.0 } else { 136.0 }, 44.0));
            if gift {
                if look::gold_button(ui, b, "gift", "Open your free chest", 17.0).clicked() {
                    self.have(s, v, Good::Chest(0));
                }
            } else if look::gold_button(ui, b, "get lux", "Get Lux", 17.0).clicked() {
                self.poker.casino.store.to = Some(Part::Lux);
            }
            if gift && r.width() > 620.0 {
                b = Rect::from_min_size(pos2(b.right() + 12.0, b.top()), vec2(110.0, 44.0));
                if look::dark_button(ui, b, "get lux", "Get Lux", 16.0).clicked() {
                    self.poker.casino.store.to = Some(Part::Lux);
                }
            }
            let here = cast::here();
            let (have, of, _) = v.purse.album(&here);
            b = Rect::from_min_size(pos2(b.right() + 12.0, b.top()), vec2(190.0, 44.0));
            if look::dark_button(ui, b, "album", &format!("My album, {have} of {of}"), 16.0).clicked() {
                self.open_album(v);
            }
            if !v.purse.fresh_here(&here).is_empty() {
                fresh(&p, b.right_top());
            }
        });
    }

    /// My Lux as it's shown: it counts to what it is, and what's come back out of a chest isn't told before it's been seen there.
    pub(super) fn lux_shown(&mut self, ctx: &egui::Context, v: &StoreView) -> u64 {
        let st = &mut self.poker.casino.store;
        let to = v.purse.lux.saturating_sub(st.stage.as_ref().map_or(0, |s| s.unseen_lux())) as f64;
        let shown = st.shown.get_or_insert(to);
        if (*shown - to).abs() < 0.6 {
            *shown = to;
        } else {
            let dt = ctx.input(|i| i.stable_dt.min(0.1)) as f64;
            *shown += (to - *shown) * (1.0 - (-dt * 7.0).exp());
            ctx.request_repaint();
        }
        shown.round() as u64
    }

    /// The five parts of the page, each with a way straight to it.
    fn ways_in(&mut self, ui: &mut egui::Ui) {
        let (t, mut go) = (ui.input(|i| i.time) as f32, None);
        room(ui, 84.0, |ui, r| {
            for (i, part) in Part::ALL.into_iter().enumerate() {
                let r = side_by_side(r, Part::ALL.len(), i);
                let resp = ui.interact(r, ui.id().with(("store part", i)), Sense::click());
                let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
                let p = ui.painter().clone();
                look::panel(&p, r, 14.0, part.colour(), 0.9 * hot);
                // (Its picture at the left, out of the tile's own dark; where there's no room for both, its name alone.)
                let pic = Rect::from_center_size(pos2(r.left() + 50.0, r.center().y), vec2(88.0, 88.0));
                let named = p.layout_no_wrap(part.name().to_uppercase(), theme::display_font("bebas", 22.0), col::TEXT);
                let with = r.width() >= pic.width() + named.size().x + 30.0;
                if with {
                    let q = p.with_clip_rect(r.shrink(2.0).intersect(p.clip_rect()));
                    radial(&q, pic.center(), 58.0, Color32::from_black_alpha(150), Color32::TRANSPARENT);
                    if part == Part::Looks {
                        let at = pic.center() + vec2(0.0, 14.0);
                        looks::flames(&q, at, 18.0, t, 5, 1.0, looks::Fire::Violet);
                        looks::ring(&q, at, 21.0, 3.5, "frame_prism", Color32::WHITE, t);
                        q.circle_filled(at, 17.0, Color32::from_rgb(12, 8, 14));
                    } else if let Some((tex, at)) = sharp::tex(&p, part.art(), (0, 1), pic, (0.5, 0.5)) {
                        super::opening::on_black(&q, tex.id(), Rect::from_center_size(at.center(), at.size() * (1.0 + 0.05 * hot)), 0.93 + 0.07 * hot);
                    }
                }
                let x = if with { (pic.right() + r.right() - 6.0) / 2.0 } else { r.center().x };
                p.galley(pos2(x - named.size().x / 2.0, r.center().y - named.size().y / 2.0 + 1.0), named, mix(col::TEXT, Color32::WHITE, hot));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, part.name()));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    go = Some(part);
                }
            }
        });
        if go.is_some() {
            self.poker.casino.store.to = go;
            ui.ctx().request_repaint();
        }
    }

    // ---- The parts ----

    /// Chests, or packs, side by side (one over another where there's no room for that).
    fn cases(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, these: Vec<Good>) {
        let w = ui.available_width() - 2.0 * SIDE;
        let per = ((w + GAP) / (250.0 + GAP)).floor().clamp(1.0, these.len() as f32) as usize;
        for row in these.chunks(per) {
            let each = (w - (per - 1) as f32 * GAP) / per as f32;
            // (What's in one for sure is over two lines where one has no room for it, and they're all as high as that.)
            let more = row.iter().filter_map(|g| g.opened_as(g.is_first(&v.purse))).map(|of| for_sure(ui.painter(), of.sure, each).rows.len()).max().unwrap_or(1) - 1;
            room(ui, case_high(each) + more as f32 * 19.0, |ui, r| {
                for (i, g) in row.iter().enumerate() {
                    self.case_card(ui, s, v, *g, side_by_side(r, per, i));
                }
            });
            ui.add_space(GAP);
        }
    }

    fn case_card(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, g: Good, r: Rect) {
        let first = g.is_first(&v.purse);
        let Some(of) = g.opened_as(first) else { return };
        let (art, colour, metal) = dress(g);
        let resp = ui.interact(r, ui.id().with(("case", g.id())), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let velvet = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(r.width() - 16.0, velvet_high(r.width())));
        let b = Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 14.0 - 48.0), r.max - vec2(14.0, 14.0));
        let over = ui.rect_contains_pointer(r);
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), over, 0.18);
        let p = ui.painter().clone();
        let t = ui.input(|i| i.time);
        look::panel(&p, r, ROUND, colour, 0.12 + 0.75 * hot);
        on_velvet(&p, velvet, art, if matches!(g, Good::Pack(_)) { 0.75 } else { 1.0 }, colour, hot, t as f32);
        if first {
            look::tag(&p, velvet.left_top() + vec2(10.0, 10.0), "YOUR FIRST ONE'S ON THE HOUSE", Color32::from_rgb(206, 60, 32), Color32::WHITE);
        }
        let x = r.left() + 18.0;
        let mut y = velvet.bottom() + 28.0;
        let mut size = 27.0;
        let wide = p.layout_no_wrap(of.name.to_uppercase(), theme::display_font("anton", size), Color32::WHITE).size().x;
        size *= ((r.width() - 36.0) / wide).min(1.0);
        look::metal(&p, pos2(x, y), Align2::LEFT_CENTER, &of.name.to_uppercase(), theme::display_font("anton", size), metal, 0.6, look::gleam(t, 8.0, 1.3 * of.lux as f64));
        y += 26.0;
        let sure = for_sure(&p, of.sure, r.width());
        let lines = sure.rows.len() as f32;
        p.galley(pos2(x, y - sure.size().y / lines / 2.0), sure, look::SAID);
        y += 28.0 + (lines - 1.0) * 19.0;
        let mut said: Vec<(String, Color32, f64)> = best(of).into_iter().map(|(m, k)| (may_words(m).0, may_light(m), k)).collect();
        // (A pack's for meeting people: how likely it is that there's somebody new in it, for me.)
        if matches!(g, Good::Pack(_)) {
            said.push(("Somebody you haven't met".into(), VIOLET, store::somebody_new(of, v.purse.album(&cast::here()).0, cast::here().everybody().len())));
        }
        for (words, ink, k) in said {
            p.circle_filled(pos2(x + 5.0, y), 4.5, ink);
            let often = p.text(pos2(r.right() - 18.0, y), Align2::RIGHT_CENTER, chance(k), theme::bold_font(15.0), look::SAID);
            let ink = mix(ink, Color32::WHITE, 0.45);
            let words = lobby::whole(&p, &[words.as_str(), if words.starts_with("Somebody") { "Somebody new" } else { words.as_str() }], theme::font(15.0), ink, often.left() - 10.0 - x - 18.0, 1);
            p.galley(pos2(x + 18.0, y - words.size().y / 2.0), words, ink);
            y += 22.0;
        }
        let buy = price_button(ui, b, g.id(), "Open", in_lux(v, g));
        if buy.clicked() {
            self.have(s, v, g);
        } else if resp.on_hover_text("Everything that may be in it, and how often").clicked() {
            self.poker.casino.store.odds = Some(g);
            self.poker.casino.store.windows(Instant::now());
        }
    }

    /// Over the packs: the album they fill.
    fn album_band(&mut self, ui: &mut egui::Ui, v: &StoreView) {
        let here = cast::here();
        let (have, of, gold) = v.purse.album(&here);
        let mut open = false;
        room(ui, 78.0, |ui, r| {
            let resp = ui.interact(r, ui.id().with("album band"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
            let p = ui.painter().clone();
            look::panel(&p, r, 14.0, VIOLET, 0.7 * hot);
            let words = match (have, gold) {
                (0, _) => "Nobody in it yet. Open a pack, and see who comes.".to_string(),
                (n, _) if n == of => "Everybody's here.".to_string(),
                (_, 0) => format!("{} still to meet", of - have),
                (_, g) => format!("{} still to meet, {g} in gold", of - have),
            };
            p.text(pos2(r.left() + 22.0, r.center().y - 12.0), Align2::LEFT_CENTER, "MY ALBUM", theme::display_font("bebas", 24.0), col::GOLD2);
            p.text(pos2(r.left() + 22.0, r.center().y + 14.0), Align2::LEFT_CENTER, words, theme::font(15.0), look::QUIET);
            let b = Rect::from_min_max(pos2(r.right() - 16.0 - 132.0, r.center().y - 21.0), pos2(r.right() - 16.0, r.center().y + 21.0));
            open = look::dark_button(ui, b, "open album", "Look at it", 16.0).clicked() || resp.clicked();
            if !v.purse.fresh_here(&here).is_empty() {
                fresh(&p, b.right_top());
            }
            let bar = Rect::from_min_max(pos2(r.left() + r.width() * 0.40, r.center().y - 7.0), pos2(b.left() - 96.0, r.center().y + 7.0));
            if bar.width() > 80.0 {
                look::progress(&p, bar, have as f32 / of as f32, VIOLET);
                p.text(pos2(bar.right() + 14.0, r.center().y), Align2::LEFT_CENTER, format!("{have} of {of}"), theme::bold_font(17.0), look::SAID);
            }
        });
        if open {
            self.open_album(v);
        }
    }

    /// The looks, one by one: which kind, then all of those.
    fn shelf(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView) {
        let on = self.poker.casino.store.shelf;
        room(ui, 40.0, |ui, r| {
            let mut x = r.left();
            for k in SHELVES {
                let name = shelf_name(k);
                let wide = ui.painter().layout_no_wrap(name.into(), theme::bold_font(15.0), col::TEXT).size().x + 28.0;
                let b = Rect::from_min_size(pos2(x, r.top()), vec2(wide, 36.0));
                x = b.right() + 8.0;
                if b.right() > r.right() + 1.0 {
                    break;
                }
                let resp = ui.interact(b, ui.id().with(("shelf", name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
                let p = ui.painter();
                let lit = k == on;
                look::fill(p, b, 18.0, 1, |_, y| if lit { mix(Color32::from_rgb(255, 214, 120), Color32::from_rgb(222, 156, 46), y) } else { mix(mix(Color32::from_rgb(50, 34, 28), Color32::from_rgb(84, 60, 40), hot), Color32::from_rgb(34, 24, 21), y) });
                look::gold_rim(p, b, 18.0, 1.0, if lit { 1.0 } else { 0.6 * hot });
                p.text(b.center(), Align2::CENTER_CENTER, name, theme::bold_font(15.0), if lit { look::INK } else { mix(col::GOLD2, Color32::WHITE, 0.5 * hot) });
                if resp.clicked() {
                    self.poker.casino.store.shelf = k;
                }
            }
        });
        ui.add_space(12.0);
        let w = ui.available_width() - 2.0 * SIDE;
        let these = on_the_shelf(on);
        let (per, wide) = looks_across(w, these.len());
        let high = look_high(wide).1;
        let me = s.poker.me.clone();
        for row in these.chunks(per) {
            // (The last of several rows is in the middle, if it isn't full.)
            let aside = if these.len() > per { (per - row.len()) as f32 * (wide + GAP) / 2.0 } else { 0.0 };
            room(ui, high, |ui, r| {
                for (k, ware) in row.iter().enumerate() {
                    self.look_card(ui, s, v, me.as_ref(), ware, Rect::from_min_size(r.min + vec2(aside + k as f32 * (wide + GAP), 0.0), vec2(wide, high)));
                }
            });
            ui.add_space(GAP);
        }
    }

    fn look_card(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, me: Option<&RecordView>, ware: &'static Ware, r: Rect) {
        let Some(c) = progress::cosmetic(ware.id) else { return };
        let resp = ui.interact(r, ui.id().with(("ware", ware.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if look::off(ui.painter(), r, 12.0) {
            return;
        }
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.14);
        let p = ui.painter().clone();
        let (t, colour) = (ui.input(|i| i.time) as f32, tint(ware.rarity));
        let have = me.is_some_and(|m| m.unlocked.iter().any(|u| u == ware.id));
        look::panel(&p, r, 14.0, colour, 0.10 + 0.8 * hot);
        look::rim(&p, r, 14.0, 1.5, |_, out, _| mix(mix(colour, Color32::BLACK, 0.55), mix(colour, Color32::WHITE, 0.3), (0.35 - 0.35 * out.y + 0.5 * hot).clamp(0.0, 1.0)));
        let velvet = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(r.width() - 12.0, look_high(r.width()).0));
        look::fill(&p, velvet, 10.0, 8, |x, y| {
            let d = ((x - 0.5).powi(2) * 1.4 + (y - 0.62).powi(2)).sqrt() * 1.7;
            mix(mix(colour, Color32::BLACK, 0.74 - 0.10 * hot), Color32::from_rgb(8, 5, 8), d.min(1.0))
        });
        look_shown(&p.with_clip_rect(velvet.shrink(1.0).intersect(p.clip_rect())), velvet.shrink(3.0), ware.id, self.worn_by(s), hot, t);
        let mid = r.center().x;
        let name = fitted(&p, c.name, theme::bold_font(17.0), look::SAID, r.width() - 14.0, 1);
        p.galley(pos2(mid - name.size().x / 2.0, velvet.bottom() + 18.0 - name.size().y / 2.0), name, look::SAID);
        let of = fitted(&p, &format!("{} · {}", ware.rarity.name(), kind_name(c.kind)), theme::font(14.0), mix(colour, Color32::WHITE, 0.35), r.width() - 12.0, 1);
        p.galley(pos2(mid - of.size().x / 2.0, velvet.bottom() + 39.0 - of.size().y / 2.0), of, colour);
        let foot = pos2(mid, r.bottom() - 19.0);
        if have {
            let g = p.text(foot + vec2(9.0, 0.0), Align2::CENTER_CENTER, "Yours", theme::bold_font(15.5), col::WIN);
            crate::icons::tick(&p, Rect::from_center_size(pos2(g.left() - 11.0, foot.y), vec2(14.0, 14.0)), col::WIN);
        } else {
            amount(&p, foot, Align2::CENTER_CENTER, in_lux(v, Good::Look(ware)), 17.0, ICE);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, c.name));
        if resp.clicked() {
            self.poker.casino.store.look = Some(ware);
            self.poker.casino.store.windows(Instant::now());
        }
    }

    /// Heaps of chips, or bundles of Lux: how much, and for what.
    fn bundles(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, these: Vec<Good>) {
        let w = ui.available_width() - 2.0 * SIDE;
        let per = ((w + GAP) / (230.0 + GAP)).floor().clamp(1.0, these.len() as f32) as usize;
        for row in these.chunks(per) {
            let each = (w - (per - 1) as f32 * GAP) / per as f32;
            let velvet_h = bundle_high(each);
            room(ui, velvet_h + 8.0 + 74.0 + 48.0 + 14.0, |ui, r| {
                for (i, g) in row.iter().copied().enumerate() {
                    let r = side_by_side(r, per, i);
                    let (art, colour, metal) = dress(g);
                    let hot = ui.ctx().animate_bool_with_time(ui.id().with(("bundle", g.id())), ui.rect_contains_pointer(r), 0.18);
                    let p = ui.painter().clone();
                    let t = ui.input(|i| i.time);
                    look::panel(&p, r, ROUND, colour, 0.12 + 0.75 * hot);
                    let velvet = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(r.width() - 16.0, velvet_h));
                    on_velvet(&p, velvet, art, 1.0, colour, hot, t as f32);
                    let b = Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 14.0 - 48.0), r.max - vec2(14.0, 14.0));
                    let (name, much) = match g {
                        Good::Chips(i) => (CHIPS[i].0, chips_text(CHIPS[i].1)),
                        Good::Lux(i) => (LUX[i].0, chips_text(LUX[i].1)),
                        _ => return,
                    };
                    look::metal(&p, pos2(r.center().x, velvet.bottom() + 26.0), Align2::CENTER_CENTER, &much, theme::display_font("anton", 30.0), metal, 0.7, look::gleam(t, 8.0, 1.1 * i as f64));
                    p.text(pos2(r.center().x, velvet.bottom() + 53.0), Align2::CENTER_CENTER, heap(name, if matches!(g, Good::Chips(_)) { "chips" } else { "Lux" }), theme::font(15.0), look::QUIET);
                    match price(v, g) {
                        Price::Lux(n) => {
                            if price_button(ui, b, g.id(), "Get it", n).clicked() {
                                self.have(s, v, g);
                            }
                        }
                        Price::Cents(c) => {
                            if let Good::Lux(i) = g
                                && more_for_it(i) > 0
                            {
                                look::tag(&p, velvet.left_top() + vec2(10.0, 10.0), &format!("{}% MORE LUX", more_for_it(i)), Color32::from_rgb(98, 72, 214), Color32::WHITE);
                            }
                            if look::action(ui, b, ("lux", g.id()), &dollars(c), Some("a test: nothing's charged"), col::GOLD, true) {
                                self.have(s, v, g);
                            }
                        }
                    }
                }
            });
            ui.add_space(GAP);
        }
    }

    // ---- Buying ----

    /// Has it, if I've the Lux; or says what's short.
    pub(super) fn have(&mut self, s: &ServerView, v: &StoreView, g: Good) {
        let st = &mut self.poker.casino.store;
        if st.coming.is_some() || !st.heard(g, Instant::now()) {
            return;
        }
        if let Price::Lux(n) = price(v, g)
            && v.purse.lux < n
        {
            st.short = Some(g);
            st.windows(Instant::now());
            self.poker.casino.sound_in(0.0, Cue::Check, 0.0, 0.5);
            return;
        }
        let once = self.engine.store_buy(&s.key, g, v);
        let st = &mut self.poker.casino.store;
        st.coming = Some(Coming { once, good: g, before: v.purse.clone(), since: Instant::now() });
        (st.odds, st.short) = (None, None);
        if g.opened().is_some() || matches!(g, Good::Lux(_)) {
            st.stage = Some(super::opening::Stage::new(g, v.purse.clone()));
        }
    }

    /// What's been asked for, come: each frame the store's open.
    fn store_comes(&mut self, s: &ServerView) {
        // (Its answer first, whenever it was: what's paid for is shown. It's waited for as long as it takes, the engine asks till it's known; the stage can be left
        // meanwhile, and is there again when it's come.)
        let st = &mut self.poker.casino.store;
        let Some(coming) = &st.coming else { return };
        let (once, g) = (coming.once, coming.good);
        if s.poker.store_no.contains(&once) {
            // (Why not: the house says it, `poker_page_inner`.)
            (st.coming, st.stage) = (None, None);
            st.asked = None;
            return;
        }
        let opened = s.poker.store_opened.iter().find(|o| o.it.once == once);
        if g.opened().is_some() && opened.is_none() || !s.poker.store.as_ref().is_some_and(|v| v.purse.has_had(once)) {
            if let Some(stage) = &mut st.stage {
                stage.waited_for = coming.since.elapsed();
            }
            return;
        }
        let Some(coming) = st.coming.take() else { return };
        let there = |things: Vec<store::Thing>, fair: Result<(), String>| st.stage.get_or_insert_with(|| super::opening::Stage::new(g, coming.before)).has_come(things, fair);
        match g {
            Good::Chest(_) | Good::Pack(_) => {
                if let Some(o) = opened {
                    there(o.it.things.clone(), o.fair.clone());
                }
            }
            Good::Lux(_) => there(Vec::new(), Ok(())),
            Good::Chips(i) => {
                self.poker.news.tell(News::new(Told::Gift, "From the store", heap(CHIPS[i].0, "chips")).paid(CHIPS[i].1, "chips"), Duration::ZERO);
                self.poker.casino.sound_in(0.0, Cue::Pot, 0.0, 0.9);
            }
            Good::Look(_) => self.poker.casino.sound_in(0.0, Cue::Earned, 0.0, 0.9),
        }
    }

    /// Whether the store's own windows are what's on this page: not over a table, a tournament or a game (one that opened by itself, say, with the album up: it
    /// lay over the whole of it, with my time running out). They're there again back in the lobby.
    pub(crate) fn store_shows(&self) -> bool {
        self.poker.table.is_none() && self.poker.tourney.is_none() && self.poker.casino.game.is_none()
    }

    // ---- Over the page ----

    /// What's over the casino's page, if anything of the store's is.
    pub(crate) fn store_windows(&mut self, ctx: &egui::Context, s: &ServerView, whole: Rect) {
        self.store_comes(s);
        if !self.store_shows() {
            return;
        }
        let Some(v) = s.poker.store.clone() else { return };
        if self.poker.casino.store.stage.is_some() {
            self.opening_stage(ctx, s, &v, whole);
            return;
        }
        // (Somebody out of the album being looked at, head to toe: that's over it.)
        if self.poker.casino.store.album.is_some() && self.poker.cast.one.is_none() {
            self.album_window(ctx, s, &v, whole);
        }
        // (Esc is for what's on top: that's what I'm short of, over what I wanted.)
        if self.poker.casino.store.short.is_some() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.poker.casino.store.short = None;
        }
        self.odds_window(ctx, s, &v, whole);
        self.look_window(ctx, s, &v, whole);
        self.short_window(ctx, s, &v, whole);
        self.poker.casino.store.windows(Instant::now());
    }

    /// All that may be in one of them, and how often.
    fn odds_window(&mut self, ctx: &egui::Context, s: &ServerView, v: &StoreView, whole: Rect) {
        let Some(g) = self.poker.casino.store.odds else { return };
        let Some(of) = g.opened_as(g.is_first(&v.purse)) else { return };
        let mut all = store::odds(of);
        all.sort_by(|a, b| may_words(b.0).1.cmp(&may_words(a.0).1).then(a.1.total_cmp(&b.1)));
        let mut buy = false;
        let size = vec2(560.0, 90.0 + 34.0 * all.len() as f32 + 150.0 + 26.0);
        let open = look::window(ctx, whole, "store-odds", size, &of.name.to_uppercase(), of.sure, |ui, r| {
            let p = ui.painter().clone();
            p.text(r.right_top() + vec2(0.0, -4.0), Align2::RIGHT_CENTER, "At least one in it", theme::font(13.5), look::FAINT);
            let back = |r: Rarity| chips_text(r.back());
            let words = format!("A look you have already comes back as Lux: {} for a Rare one, {} for an Epic, {} for a Legendary. What's in it comes of two seeds, the house's and your Pyr's own, and your Pyr opens it again itself to check.", back(Rarity::Rare), back(Rarity::Epic), back(Rarity::Legendary));
            let words = p.layout(words, theme::font(14.5), look::QUIET, r.width());
            // (On a low page the rows are closer together: what's under them has to be read too.)
            let each = odds_row(r.height(), words.size().y, all.len());
            let mut y = r.top() + 8.0 + each / 2.0;
            for (i, (may, k)) in all.iter().enumerate() {
                let row = Rect::from_min_max(pos2(r.left(), y - each / 2.0 + 1.0), pos2(r.right(), y + each / 2.0 - 1.0));
                if i % 2 == 0 {
                    p.rect_filled(row, CornerRadius::same(8), Color32::from_white_alpha(8));
                }
                let (words, light) = (may_words(*may).0, may_light(*may));
                p.circle_filled(pos2(row.left() + 16.0, y), 5.0, light);
                p.text(pos2(row.left() + 32.0, y), Align2::LEFT_CENTER, words, theme::font(16.0), mix(light, Color32::WHITE, 0.45));
                p.text(pos2(row.right() - 14.0, y), Align2::RIGHT_CENTER, chance(*k), theme::bold_font(16.0), look::SAID);
                y += each;
            }
            p.galley(pos2(r.left(), y - each / 2.0 + 10.0), words, look::QUIET);
            buy = price_button(ui, Rect::from_min_max(pos2(r.center().x - 120.0, r.bottom() - 48.0), pos2(r.center().x + 120.0, r.bottom())), "from odds", "Open", in_lux(v, g)).clicked();
        });
        if !open && !self.poker.casino.store.just_up(Instant::now()) {
            self.poker.casino.store.odds = None;
        }
        if buy {
            self.have(s, v, g);
        }
    }

    /// A look by itself: big, on me, with what it costs, or the way to put it on.
    fn look_window(&mut self, ctx: &egui::Context, s: &ServerView, v: &StoreView, whole: Rect) {
        let Some(ware) = self.poker.casino.store.look else { return };
        let Some(c) = progress::cosmetic(ware.id) else { return };
        let me = s.poker.me.clone();
        let have = me.as_ref().is_some_and(|m| m.unlocked.iter().any(|u| u == ware.id));
        // (Which deck I see cards in is my own Pyr's to know.)
        let on = self.has_on(s, c.id, c.kind);
        let who = self.worn_by(s);
        let won = (!have && matches!(c.unlock, Unlock::Achievement("four_houses"))).then(|| me.as_ref().and_then(|m| m.flushes).unwrap_or(0));
        let (mut buy, mut wear, anim) = (false, false, self.ui.anim_on);
        let open = look::window(ctx, whole, "store-look", vec2(600.0, 560.0), &c.name.to_uppercase(), &format!("{} {}", ware.rarity.name(), kind_name(c.kind).to_lowercase()), |ui, r| {
            let p = ui.painter().clone();
            let (t, colour) = (ui.input(|i| i.time) as f32, tint(ware.rarity));
            let stage = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - if won.is_some() { 130.0 } else { 106.0 }));
            look::fill(&p, stage, 14.0, 12, |x, y| {
                let d = ((x - 0.5).powi(2) * 1.2 + (y - 0.60).powi(2)).sqrt() * 1.6;
                mix(mix(colour, Color32::BLACK, 0.70), Color32::from_rgb(7, 4, 7), d.min(1.0))
            });
            look::rim(&p, stage, 14.0, 1.0, |_, _, _| mix(colour, Color32::BLACK, 0.45));
            look_shown(&p.with_clip_rect(stage.shrink(1.0).intersect(p.clip_rect())), stage.shrink(8.0), ware.id, who, 1.0, t);
            let does = fitted(&p, kind_does(c.kind), theme::font(16.0), look::SAID, r.width(), 1);
            p.galley(pos2(r.center().x - does.size().x / 2.0, stage.bottom() + 24.0 - does.size().y / 2.0), does, look::SAID);
            // (The deck that can be won says so where it's sold, with the suits I've won already.)
            if let Some(got) = won {
                let y = stage.bottom() + 50.0;
                let how = p.layout_no_wrap("Or win it with a flush in every suit".into(), theme::font(15.0), col::GOLD2);
                let all = how.size().x + 14.0 + super::pages::FOUR_SUITS;
                p.galley(pos2(r.center().x - all / 2.0, y - how.size().y / 2.0), how, col::GOLD2);
                super::pages::four_suits(&p, pos2(r.center().x + all / 2.0, y), got);
            }
            let b = Rect::from_min_max(pos2(r.center().x - 130.0, r.bottom() - 52.0), pos2(r.center().x + 130.0, r.bottom() - 2.0));
            if on {
                p.text(b.center(), Align2::CENTER_CENTER, put_on(c.kind).1, theme::bold_font(17.0), col::WIN);
            } else if have {
                wear = look::gold_button(ui, b, "wear", put_on(c.kind).0, 18.0).clicked();
            } else {
                buy = price_button(ui, b, "look", "Get it", in_lux(v, Good::Look(ware))).clicked();
            }
            // (Only while there's something that moves: a fire, a light, a ring that isn't still.)
            if anim {
                super::pace::ask(ui.ctx(), super::pace::PACE);
            }
        });
        if !open && !self.poker.casino.store.just_up(Instant::now()) {
            self.poker.casino.store.look = None;
        }
        // (Not with the second click of the two that opened it, on this very button.)
        if wear && !self.poker.casino.store.just_up(Instant::now()) {
            self.wear(s, c.id, c.kind);
        }
        if buy {
            self.have(s, v, Good::Look(ware));
        }
    }

    /// Whether I've a look on, or am playing with it.
    pub(super) fn has_on(&self, s: &ServerView, id: &str, kind: Kind) -> bool {
        let me = s.poker.me.as_ref();
        if kind == Kind::Deck { self.poker.faces.here(me) == cards::Faces::Houses } else { me.is_some_and(|m| super::pages::wearing(m, kind) == id) }
    }

    /// Puts a look on, or plays with it: a deck's my own Pyr's to see, and everything else the server's to know. (Out of a chest the Four Houses were asked of the
    /// server, which has no such thing to put on anybody: "Play with it" did nothing.)
    pub(super) fn wear(&mut self, s: &ServerView, id: &str, kind: Kind) {
        if kind == Kind::Deck {
            self.poker.faces = cards::Faces::Houses;
            self.poker.casino.deck_set = Some((self.poker.four_color, self.poker.faces));
        } else {
            self.engine.poker(&s.key, ToServer::Equip { id: id.into() });
        }
        self.poker.casino.sound_in(0.0, Cue::WinSmall, 0.0, 0.5);
    }

    /// Not enough Lux for it: how much more it takes, and the smallest bundle that covers that; or all of them, to go by.
    fn short_window(&mut self, ctx: &egui::Context, s: &ServerView, v: &StoreView, whole: Rect) {
        let Some(g) = self.poker.casino.store.short else { return };
        let short = in_lux(v, g).saturating_sub(v.purse.lux);
        if short == 0 {
            // (It's come: what I wanted's still there to be pressed.)
            self.poker.casino.store.short = None;
            return;
        }
        let i = enough(short);
        let what = match g {
            Good::Look(w) => progress::cosmetic(w.id).map_or("It", |c| c.name).to_string(),
            Good::Chips(i) => format!("{} chips", chips_text(CHIPS[i].1)),
            g => g.opened().map_or("It", |o| o.name).to_string(),
        };
        let (mut get, mut all) = (false, false);
        let open = look::window(ctx, whole, "store-short", vec2(480.0, 470.0), &format!("{} LUX SHORT", chips_text(short)), &format!("{what}: {} Lux. You have {}.", chips_text(in_lux(v, g)), chips_text(v.purse.lux)), |ui, r| {
            let p = ui.painter().clone();
            let t = ui.input(|i| i.time) as f32;
            let velvet = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 144.0));
            on_velvet(&p, velvet, dress(Good::Lux(i)).0, 1.0, VIOLET, 0.6, t);
            let name = format!("{}: {}", heap(LUX[i].0, "Lux"), chips_text(LUX[i].1));
            p.text(pos2(velvet.center().x, velvet.bottom() + 20.0), Align2::CENTER_CENTER, name, theme::bold_font(17.0), ICE);
            let b = Rect::from_min_max(pos2(r.center().x - 130.0, r.bottom() - 102.0), pos2(r.center().x + 130.0, r.bottom() - 48.0));
            get = look::action(ui, b, "short", &dollars(LUX[i].2), Some("a test: nothing's charged"), col::GOLD, true);
            all = look::dark_button(ui, Rect::from_center_size(pos2(r.center().x, r.bottom() - 17.0), vec2(190.0, 34.0)), "all the bundles", "See every bundle", 15.0).clicked();
        });
        let st = &mut self.poker.casino.store;
        let early = st.just_up(Instant::now());
        let (open, all) = (open || early, all && !early);
        if !open || all {
            st.short = None;
        }
        if all {
            (st.look, st.odds, st.to) = (None, None, Some(Part::Lux));
        }
        if get {
            self.have(s, v, Good::Lux(i));
        }
    }

    pub(super) fn open_album(&mut self, v: &StoreView) {
        self.poker.casino.store.album = Some(super::album::Open::new(&v.purse));
    }
}

/// What the vault says it is, in two lines: the longest of these there's room for.
const VAULT: [&str; 3] = [
    "Chests, cards of everyone in Emberwick, and looks to be seen in.\nNo look and no card in here helps anybody win.",
    "Chests, cards, and looks to be seen in.\nNo look and no card in here helps anybody win.",
    "Chests, cards and looks.\nNone of them helps anybody win.",
];

/// How wide the words at the top of the vault may be, in one that's `w` wide: the dark part of its picture (they ran over the door and the chest, on a narrow page).
fn vault_words(w: f32) -> f32 {
    (w * 0.44).max(260.0).min(w - 56.0)
}

/// How high each of `n` rows of what may be in one is, in a window with `h` for them, the `words` under them and the button.
fn odds_row(h: f32, words: f32, n: usize) -> f32 {
    ((h - 8.0 - 10.0 - words - 14.0 - 48.0) / n.max(1) as f32).clamp(21.0, 34.0)
}

/// "Something new": a small light at the corner of what opens it.
fn fresh(p: &Painter, at: Pos2) {
    p.circle_filled(at + vec2(-3.0, 3.0), 8.0, Color32::from_rgb(20, 12, 14));
    p.circle_filled(at + vec2(-3.0, 3.0), 6.0, Color32::from_rgb(0xff, 0x5a, 0x44));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's said on a chest or a pack is what it's worth having it for, the rarest first; and everything that may be in one has words of its own.
    #[test]
    fn whats_on_it_is_worth_reading() {
        for g in Good::all().filter(|g| g.opened().is_some()) {
            let of = g.opened().unwrap();
            let said = best(of);
            assert!((2..=3).contains(&said.len()), "{}: {}", of.name, said.len());
            let rare: Vec<Rarity> = said.iter().map(|b| may_words(b.0).1).collect();
            assert!(rare.windows(2).all(|w| w[0] > w[1]) && *rare.last().unwrap() > Rarity::Common, "{}: {rare:?}", of.name);
            let words: Vec<String> = store::odds(of).iter().map(|o| may_words(o.0).0).collect();
            assert!(words.iter().enumerate().all(|(i, w)| !words[..i].contains(w)), "{words:?}");
        }
        assert_eq!([0.0, 0.000_31, 0.016_2, 0.1689, 0.87, 1.0].map(chance), ["Never", "0.03%", "1.6%", "17%", "87%", "Always"]);
        // (Nothing's said to be sure that's only nearly so.)
        assert_eq!([0.9949, 0.9953, 0.999_62, 0.999_99].map(chance), ["99%", "99.5%", "99.9%", "99.9%"]);
        assert_eq!(may_words(May::Look(Rarity::Epic)).0, "An Epic look");
    }

    /// A look is put on in one place, which knows that a deck isn't the server's to put on anybody: asked of it out of a chest, nothing happened.
    #[test]
    fn a_look_is_put_on_in_one_place() {
        let code = [include_str!("store.rs"), include_str!("opening.rs"), include_str!("album.rs")];
        let asked = concat!("ToServer::", "Equip");
        assert_eq!(code.map(|c| c.matches(asked).count()), [1, 0, 0]);
        let wear = &code[0][code[0].find("fn wear(").unwrap()..];
        assert!(wear.find(asked).unwrap() < wear.find("\n    }\n").unwrap());
    }

    /// A second click on the same thing right after the first is the same one, and nothing's bought by a click that was meant for a stage that's just shut; and
    /// what's open on one server isn't on another.
    #[test]
    fn a_double_click_buys_one() {
        let mut st = StoreUi::default();
        st.at("a", true);
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert!(st.heard(Good::Chest(1), t) && !st.heard(Good::Chest(1), t + ms(250)));
        assert!(st.heard(Good::Chest(2), t + ms(300)), "another thing's another click");
        assert!(st.heard(Good::Chest(2), t + ms(1_200)));
        st.stage_shut(t + ms(3_000));
        assert!(!st.heard(Good::Chips(0), t + ms(3_200)) && st.heard(Good::Chips(0), t + ms(3_400)));
        // (Nor by the second of two that brought a window up, whatever that one's on: one shut leaves what was there before it, and that may be pressed at once.)
        let t = t + ms(10_000);
        st.look = Some(&WARES[0]);
        st.windows(t);
        assert!(st.just_up(t + ms(300)) && !st.heard(Good::Look(&WARES[0]), t + ms(300)) && st.heard(Good::Look(&WARES[0]), t + ms(700)));
        st.short = Some(Good::Look(&WARES[0]));
        st.windows(t + ms(700));
        assert!(!st.heard(Good::Lux(1), t + ms(950)), "a bundle that was only where the pointer was");
        st.windows(t + ms(1_400));
        st.short = None;
        st.windows(t + ms(2_000));
        assert!(!st.just_up(t + ms(2_010)) && st.heard(Good::Look(&WARES[0]), t + ms(2_010)));
        st.look = None;
        st.windows(t + ms(3_000));
        st.look = Some(&WARES[0]);
        st.windows(t + ms(3_100));
        assert!(st.just_up(t + ms(3_200)), "the same one, up again");
        st.stage = Some(super::super::opening::Stage::new(Good::Chest(0), Default::default()));
        st.at("a", true);
        assert!(st.opening() && st.here);
        st.at("b", false);
        assert!(!st.opening() && !st.here && st.of == "b");
    }

    /// The words at the top of the vault are over in two lines, on any page there is room for a store on; and all of what may be in a chest can be read on a low
    /// one, with what's under it clear of the button.
    #[test]
    fn theres_room_for_the_words() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for w in (364..1_700).step_by(12).map(|w| w as f32) {
                let g = lobby::whole(&p, &VAULT, theme::font(16.0), col::TEXT, vault_words(w), 2);
                assert!(g.rows.len() == 2 && g.size().x <= w - 56.0 && g.size().y < 46.0, "{w}: {:?} in {}", g.size(), g.rows.len());
                // (The chest begins half way across, and the door a little before that.)
                assert!(w < 580.0 || 28.0 + g.size().x < 0.49 * w, "{w}: the words end at {}", 28.0 + g.size().x);
            }
        });
        for (h, words) in [(266.0f32, 60.0f32), (300.0, 60.0), (380.0, 60.0), (470.0, 40.0)] {
            let each = odds_row(h, words, 7);
            assert!((21.0..=34.0).contains(&each));
            if each > 21.0 {
                assert!(8.0 + 7.0 * each + 10.0 + words + 48.0 <= h, "{h}: {each}");
            }
        }
    }

    /// A tenth more is a tenth more.
    #[test]
    fn more_lux_is_as_much_more_as_it_says() {
        assert_eq!([0, 1, 2, 3].map(more_for_it), [0, 10, 15, 20]);
        for (i, l) in LUX.iter().enumerate() {
            assert!(l.1 * LUX[0].2 * 100 >= LUX[0].1 * l.2 * (100 + more_for_it(i)), "{}", l.0);
        }
    }

    /// What there's so much of is said as anybody'd say it.
    #[test]
    fn heaps_are_called_what_they_are() {
        let all: Vec<String> = CHIPS.iter().map(|c| heap(c.0, "chips")).chain(LUX.iter().map(|l| heap(l.0, "Lux"))).collect();
        assert_eq!(all, ["A stack of chips", "Towers of chips", "A mountain of chips", "A pouch of Lux", "A casket of Lux", "A strongbox of Lux", "A vault of Lux"]);
    }

    /// The looks fill their rows on any page, none of them narrower than it can be read; what each kind is and does fits the card and the window it's said in.
    #[test]
    fn the_looks_fill_their_rows() {
        for w in (430..2_400).step_by(10).map(|w| w as f32) {
            let (per, wide) = looks_across(w, WARES.len());
            assert!((per as f32 * (wide + GAP) - GAP - w).abs() < 0.1 && wide >= LOOK.min((w - GAP) / 2.0), "{w}: {per} of {wide}");
        }
        // (The page in Pyr's window as it first opens: the six Legendary ones in a row, and the six Epic ones. As wide as mine, and in half of that: whole rows
        // of all twenty-one.)
        assert_eq!([1_232.0, 2_190.0, 900.0].map(|w| looks_across(w, WARES.len()).0), [6, 7, 3]);
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for k in SHELVES.into_iter().flatten() {
                let on = p.layout_no_wrap(format!("Legendary · {}", kind_name(k)), theme::font(14.0), Color32::WHITE).size().x;
                assert!(on <= LOOK - 12.0, "{}: {on}", kind_name(k));
                let does = p.layout_no_wrap(kind_does(k).into(), theme::font(16.0), Color32::WHITE).size().x;
                assert!(does <= 540.0, "{}: {does}", kind_does(k));
            }
        });
    }

    /// The bundle offered covers what's short, and isn't bigger than it takes; more for a dollar is said only where it's so.
    #[test]
    fn the_bundle_covers_it() {
        assert_eq!([1, 500, 501, 1_100, 1_101, 2_300, 2_301, 60_000].map(enough), [0, 0, 1, 1, 2, 2, 3, 3]);
        // (Nobody who wants one look is shown the biggest there is, however little they have.)
        assert!(WARES.iter().all(|w| enough(w.rarity.price()) < LUX.len() - 1));
        assert_eq!((dollars(499), dollars(4_999), dollars(5)), ("$4.99".into(), "$49.99".into(), "$0.05".into()));
    }

    /// Every look's on a shelf of its own kind, and on the one that has them all, the rarest first.
    #[test]
    fn every_look_is_on_a_shelf() {
        let all = on_the_shelf(None);
        assert_eq!(all.len(), WARES.len());
        assert!(all.windows(2).all(|w| w[0].rarity >= w[1].rarity));
        assert_eq!(SHELVES[1..].iter().map(|k| on_the_shelf(*k).len()).sum::<usize>(), WARES.len());
        assert!(SHELVES[1..].iter().all(|k| !on_the_shelf(*k).is_empty()));
    }

    /// Every look, every card and every button can be drawn, as small and as big as any of them's ever shown, whatever the time.
    #[test]
    fn everything_can_be_drawn() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for (i, t) in [0.0f64, 0.37, 2.9, 61.3, 86_400.5].into_iter().enumerate() {
            let input = egui::RawInput { time: Some(t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1_400.0, 900.0))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let p = ui.painter().clone();
                    for (k, w) in WARES.iter().enumerate() {
                        let size = [vec2(40.0, 30.0), vec2(142.0, 116.0), vec2(508.0, 350.0)][(i + k) % 3];
                        look_shown(&p, Rect::from_min_size(pos2(10.0 + 60.0 * k as f32, 20.0), size), w.id, cast::here().everybody()[k], 0.5, t as f32);
                    }
                    for (k, f) in Finish::ALL.into_iter().enumerate() {
                        let r = Rect::from_min_size(pos2(20.0 + 200.0 * k as f32, 400.0), vec2(150.0, 219.0));
                        super::super::album::card(&p, r, cast::here().everybody()[k * 9], f, t as f32, 0.4);
                        super::super::album::back(&p, r.translate(vec2(620.0, 0.0)), tint(Rarity::ALL[k + 1]), k as f32 / 2.0, t as f32);
                    }
                    for (k, lux) in [0u64, 80, 1_234_567].into_iter().enumerate() {
                        price_button(ui, Rect::from_min_size(pos2(20.0 + 260.0 * k as f32, 700.0), vec2(if k == 2 { 90.0 } else { 240.0 }, 48.0)), k, "Open", lux);
                    }
                    on_velvet(&p, Rect::from_min_size(pos2(900.0, 640.0), vec2(300.0, 230.0)), "store-chest1", 1.0, VIOLET, 1.0, t as f32);
                });
            });
            assert!(out.shapes.iter().all(|s| !s.shape.visual_bounding_rect().any_nan()), "at {t}");
            assert!(!ctx.tessellate(out.shapes, 1.5).is_empty());
        }
    }

    /// Its pictures are in Pyr, all of them.
    #[test]
    fn everything_has_its_picture() {
        for g in Good::all().filter(|g| !matches!(g, Good::Look(_))) {
            assert!(super::super::pics::has(dress(g).0), "{}", g.id());
        }
        assert!(Part::ALL.iter().filter(|p| !p.art().is_empty()).all(|p| super::super::pics::has(p.art())));
    }
}
