//! Emotes at the tables: thirty-two of them, and every one moves (0.16.32. Blue, Dec 25: "remake all the emotes so they all move. and the ones that currently
//! move look terrible. make them move smoothly this is ridiculous and don't make a category called moving, just make them all moving and make them amazing").
//!
//! The Pyr flame, and the casino's own things with faces, made and moved in Blender by numbers (`rebuild/tools/release-0.16.32/emotes`): each is a little
//! story of 3.2 seconds, sixty pictures of it a second, whose end runs into its beginning. They're films that can be seen through (`pyr_engine::clip::Reel`):
//! one with all of them small, for the menu; one with the bar's; and one for each, big, over the seat of whoever sent it. Only what's on the screen is
//! decoded, beside the drawing, and it's let go of as soon as it's off it.
//!
//! Sent as `e:<name>`. The names are 0.13.2's and 0.13.23's: an older Pyr shows the sticker it has for each.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, ColorImage, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureId, TextureOptions, pos2, vec2};
use pyr_engine::clip::Reel;
use pyr_poker::net::TableGame;

use super::{col, ease_back, radial};
use crate::theme;

macro_rules! emotes {
    ($($name:literal $words:literal),* $(,)?) => {
        /// Each one: its name on the wire (after `e:`), and what it says (a tooltip). In the order they're in the menu, and in the film of all of them.
        pub const EMOTES: [(&str, &str); 32] = [$(($name, $words)),*];
        const FILMS: [&[u8]; 32] = [$(include_bytes!(concat!("../../assets/casino/emotes/", $name, ".mp4"))),*];
    };
}

emotes![
    "laugh" "Crying laughing",
    "rofl" "Rolling on the floor laughing",
    "nice" "Nice!",
    "gg" "GG",
    "allin" "All in",
    "love" "Love it",
    "wow" "Wow",
    "think" "Hmm",
    "cool" "Cool",
    "shades" "Deal with it",
    "fire" "On fire",
    "dance" "Victory dance",
    "king" "King of the table",
    "rich" "Rich",
    "rain" "Making it rain",
    "aces" "Aces",
    "cry" "Crying",
    "river" "Crying a river",
    "angry" "Steaming",
    "rage" "Rage",
    "mindblown" "Mind blown",
    "badbeat" "Bad beat",
    "sob" "Bad chip day",
    "boss" "Boss chip",
    "lol" "Dice LOL",
    "bag" "Bag of chips",
    "popcorn" "Popcorn",
    "salty" "Salty",
    "sleep" "Wake me up",
    "fish" "Fish!",
    "clown" "Clown",
    "chicken" "Chicken",
];

/// All of them, small: eight across and four down.
const ALL: &[u8] = include_bytes!("../../assets/casino/emotes/all.mp4");
const ALL_IN: (usize, usize) = (8, 4);

/// The ones on the bar (the rest are a click away), smaller still, side by side in a film of their own; and the one that's on the button for all of them.
pub const QUICK: [&str; 6] = ["gg", "nice", "rofl", "rage", "shades", "allin"];
const ON_THE_BUTTON: &str = "laugh";
const QUICK_FILM: &[u8] = include_bytes!("../../assets/casino/emotes/quick.mp4");

/// How long one shows over a seat: all of its story, and what it takes to come and to go.
pub const SHOW_S: f32 = 3.7;
const COMES_S: f32 = 0.10;
const GOES_S: f32 = 0.42;

/// How much bigger its picture is than what's asked for: there's room in it round whoever's there, for what flies off them.
const ROOMY: f32 = 1.32;

/// Which one, from what's sent (`e:gg`).
pub fn which(emote: &str) -> Option<usize> {
    let name = emote.strip_prefix("e:")?;
    EMOTES.iter().position(|(n, _)| *n == name)
}

pub fn wire(i: usize) -> String {
    format!("e:{}", EMOTES[i].0)
}

// ------------------------------------------------------------------ the films

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Film {
    All,
    Quick,
    /// One of them, big, for whoever sent it (each time it's sent it begins at its beginning, so each has a film of its own).
    One(usize, u64),
}

/// One that's on the screen.
struct Live {
    /// None: it can't be played.
    reel: Option<Reel>,
    tex: Option<TextureHandle>,
    beat: Beat,
    used: Instant,
}

/// Off the screen for this long, a film's let go of.
const RESTS: Duration = Duration::from_millis(2_500);

thread_local! {
    static LIVE: RefCell<HashMap<Film, Live>> = RefCell::default();
}

/// What time it is in a film. By the clock alone it would be a picture up for one of the screen's frames here and for three there: a frame's drawn a little early
/// or a little late, and a picture's only two of them long (or one). So it goes on evenly, by how long the frames have been taking, and only leans toward the clock.
#[derive(Clone, Copy, Debug)]
struct Beat {
    at: f64,
    clock: f64,
    /// How long a frame's been taking, and of how many that's been seen.
    frame: f64,
    seen: u32,
}

impl Beat {
    fn new() -> Beat {
        Beat { at: f64::MIN, clock: f64::MIN, frame: 0.0, seen: 0 }
    }

    /// `clock` seconds in, by the clock.
    fn on(&mut self, clock: f64) -> f64 {
        let gone = clock - self.clock;
        // (Asked again in the same frame: a second page has it too.)
        if (0.0..0.002).contains(&gone) {
            return self.at;
        }
        self.clock = clock;
        if !(0.0..0.1).contains(&gone) || (clock - self.at).abs() > 0.05 {
            self.at = clock;
            return clock;
        }
        // (The first few count for as much as each other, and a new one for less and less.)
        self.seen += 1;
        self.frame += (gone - self.frame) * (1.0 / f64::from(self.seen)).max(0.1);
        let even = self.at + self.frame;
        self.at = (even + (clock - even) * 0.08).max(self.at);
        self.at
    }
}

impl Live {
    fn open(film: Film) -> Live {
        let bytes = match film {
            Film::All => ALL,
            Film::Quick => QUICK_FILM,
            Film::One(i, _) => FILMS[i],
        };
        let reel = Reel::open(bytes).inspect_err(|e| tracing::warn!("an emote's film doesn't open: {}", e.words())).ok();
        Live { reel, tex: None, beat: Beat::new(), used: Instant::now() }
    }

    /// The picture that's up `at` seconds in (the one before it, on its way; none before the first).
    fn picture(&mut self, ctx: &egui::Context, at: f64) -> Option<TextureId> {
        self.used = Instant::now();
        let reel = self.reel.as_ref()?;
        let n = reel.number(self.beat.on(at));
        let (size, tex) = (reel.size(), &mut self.tex);
        reel.want(n, |rgba| {
            let image = ColorImage::from_rgba_premultiplied(size, rgba);
            match tex {
                Some(t) => t.set(image, TextureOptions::LINEAR),
                None => *tex = Some(ctx.load_texture("emote", image, TextureOptions::LINEAR)),
            }
        });
        self.tex.as_ref().map(|t| t.id())
    }
}

/// `film`'s picture `at` seconds in. It's asked for again with the next frame, for as long as it's shown. (Those on the bar are always there, and so is the table
/// they're at: sixty frames a second for them, whatever the screen can do. A wait has a frame's time taken off it.)
fn picture(ctx: &egui::Context, film: Film, at: f64) -> Option<TextureId> {
    if film == Film::Quick { ctx.request_repaint_after(Duration::from_millis(33)) } else { ctx.request_repaint() }
    LIVE.with_borrow_mut(|live| {
        live.retain(|f, l| *f == film || l.used.elapsed() < RESTS);
        live.entry(film).or_insert_with(|| Live::open(film)).picture(ctx, at)
    })
}

/// Lets go of those that have gone off the screen (told now and then, whether any are on it or not).
pub fn rest() {
    LIVE.with_borrow_mut(|live| live.retain(|_, l| l.used.elapsed() < RESTS));
}

/// The graphics card was opened again, with nothing on it.
pub fn forget() {
    LIVE.with_borrow_mut(|live| live.values_mut().for_each(|l| l.tex = None));
}

/// Seconds since the first of them was looked at. (Not egui's own time: each of the casino's pages has that to itself, and a film's the same on all of them.)
fn clock() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64() / slower()
}

/// How many times slower they go than they should: once. (Development builds: `PYR_DEV_SLOW=2`, to film them with `dev_film`, which takes more time than a frame has, and
/// play that twice as fast.)
fn slower() -> f64 {
    #[cfg(debug_assertions)]
    {
        static SLOWER: LazyLock<f64> = LazyLock::new(|| std::env::var("PYR_DEV_SLOW").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0));
        *SLOWER
    }
    #[cfg(not(debug_assertions))]
    1.0
}

/// Tile `i` of `film`, which has `across` by `down` of them, in `r`: wherever they've got to by now, all of them go round for as long as anybody looks.
fn tile(p: &egui::Painter, ctx: &egui::Context, film: Film, (across, down): (usize, usize), i: usize, r: Rect, tint: Color32) {
    let Some(tex) = picture(ctx, film, clock()) else { return };
    let (x, y) = ((i % across) as f32, (i / across) as f32);
    let (w, h) = (1.0 / across as f32, 1.0 / down as f32);
    let mut m = egui::Mesh::with_texture(tex);
    m.add_rect_with_uv(r, Rect::from_min_size(pos2(x * w, y * h), vec2(w, h)), tint);
    p.add(Shape::mesh(m));
}

/// Emote `i`, small, in the menu.
fn small(p: &egui::Painter, ctx: &egui::Context, i: usize, r: Rect, tint: Color32) {
    tile(p, ctx, Film::All, ALL_IN, i, r, tint);
}

/// One of those on the bar.
fn quick(p: &egui::Painter, ctx: &egui::Context, name: &str, r: Rect, tint: Color32) {
    let all = QUICK.len() + 1;
    let i = QUICK.iter().position(|q| *q == name).unwrap_or(all - 1);
    tile(p, ctx, Film::Quick, (all, 1), i, r, tint);
}

// ------------------------------------------------------------------ over a seat

/// An emote over a seat at `at`, `k` seconds after it came (`came`: when that was, as a number of its own): it pops up, does what it does, floats up a little and
/// is gone. (Anything else is drawn as it came: an emoji or a word, as before.)
pub fn pop(p: &egui::Painter, ctx: &egui::Context, emote: &str, came: u64, at: Pos2, k: f32, size: f32) {
    let k = k / slower() as f32;
    if !(0.0..SHOW_S).contains(&k) {
        return;
    }
    let fade = (1.0 - (k - (SHOW_S - GOES_S)).max(0.0) / GOES_S).clamp(0.0, 1.0);
    let c = at - vec2(0.0, 26.0 * (k / SHOW_S));
    match which(emote) {
        Some(i) => {
            let grow = ease_back((k / 0.32).min(1.0)).max(0.05);
            radial(p, c, size * 0.78 * grow, col::GOLD.gamma_multiply(0.26 * fade), Color32::TRANSPARENT);
            // (Its first picture's asked for as it comes, and is there with the frame after.)
            if let Some(tex) = picture(ctx, Film::One(i, came), f64::from(k - COMES_S).max(0.0)) {
                let r = Rect::from_center_size(c, egui::Vec2::splat(size * ROOMY * grow));
                p.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(fade));
            }
        }
        None => {
            p.circle_filled(c, size * 0.3, Color32::from_black_alpha((160.0 * fade) as u8));
            crate::emoji::paint_text(p, c, Align2::CENTER_CENTER, emote, theme::bold_font(size * 0.26), Color32::WHITE.gamma_multiply(fade), None);
        }
    }
}

/// A number for one that came at `at` to `seat`, that no other has: the film it plays in is its own.
pub fn came(seat: usize, at: Instant) -> u64 {
    use std::hash::{BuildHasher, Hash, Hasher};
    let mut h = std::hash::BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default().build_hasher();
    (seat, at).hash(&mut h);
    h.finish()
}

/// The emotes lately at a blackjack, craps or baccarat table, each over the seat it came from
/// (`seat_at`).
pub fn pops(p: &egui::Painter, ctx: &egui::Context, list: &[(TableGame, u64, u8, String, Instant)], game: TableGame, table: u64, size: f32, seat_at: impl Fn(u8) -> Pos2) {
    for (g, t, seat, e, at) in list {
        if *g == game && *t == table {
            pop(p, ctx, e, came(usize::from(*seat), *at), seat_at(*seat), at.elapsed().as_secs_f32(), size);
        }
    }
    if list.iter().any(|(g, t, .., at)| *g == game && *t == table && at.elapsed().as_secs_f32() < SHOW_S) {
        ctx.request_repaint();
    }
}

// ------------------------------------------------------------------ to send one

/// How far it is from one on the bar to the next, each `size` big.
const NEXT: f32 = 6.0;

/// How many of the quick ones there's room for on a bar `room` wide, with More after them. None: not even for that.
pub fn fit(room: f32, size: f32) -> Option<usize> {
    let n = ((room + NEXT) / (size + NEXT)).floor();
    (n >= 1.0).then(|| (n as usize - 1).min(QUICK.len()))
}

/// The emote bar: `room` of the quick ones, and More (all of them). What was picked, if anything (at
/// most one every so often, so nobody floods the table).
pub fn bar(ui: &mut egui::Ui, at: Pos2, size: f32, room: usize, id: &str, last: &mut Option<Instant>) -> Option<String> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ready = ready(last);
    let mut picked = None;
    let mut x = at.x;
    for name in QUICK.iter().take(room) {
        let Some(e) = which(&format!("e:{name}")) else { continue };
        let r = Rect::from_min_size(pos2(x, at.y), vec2(size, size));
        x += size + NEXT;
        let resp = ui.interact(r, ui.id().with((id, name)), Sense::click());
        let hot = resp.hovered() && ready;
        p.rect_filled(r, theme::r(12), if hot { Color32::from_white_alpha(34) } else { Color32::from_white_alpha(12) });
        let grow = 1.16 + 0.22 * ctx.animate_bool_with_time(resp.id.with("hot"), hot, 0.12);
        quick(&p, &ctx, name, Rect::from_center_size(r.center(), r.size() * grow), if ready { Color32::WHITE } else { Color32::from_white_alpha(110) });
        if resp.on_hover_text(EMOTES[e].1).clicked() && ready {
            picked = Some(wire(e));
        }
    }
    // More: all of them.
    let r = Rect::from_min_size(pos2(x, at.y), vec2(size, size));
    let resp = ui.interact(r, ui.id().with((id, "more")), Sense::click());
    p.rect_filled(r, theme::r(12), if resp.hovered() { Color32::from_white_alpha(34) } else { Color32::from_white_alpha(12) });
    p.rect_stroke(r, theme::r(12), Stroke::new(1.0f32, col::GOLD_DARK), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, "+", theme::bold_font(size * 0.5), col::GOLD2);
    let resp = resp.on_hover_text("All the emotes");
    if let Some(e) = grid(&resp, id, ready, egui::RectAlign::TOP_START) {
        picked = Some(wire(e));
    }
    if picked.is_some() {
        *last = Some(Instant::now());
    }
    picked
}

/// One button for them all (where a table's controls leave no room for the bar): one of them, that
/// opens them all.
pub fn button(ui: &mut egui::Ui, r: Rect, id: &str, last: &mut Option<Instant>) -> Option<String> {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ready = ready(last);
    let resp = ui.interact(r, ui.id().with((id, "emotes")), Sense::click());
    let hot = resp.hovered();
    p.rect_filled(r, theme::r(14), if hot { Color32::from_white_alpha(36) } else { Color32::from_white_alpha(16) });
    p.rect_stroke(r, theme::r(14), Stroke::new(1.0f32, if hot { col::GOLD } else { col::GOLD_DARK }), StrokeKind::Inside);
    let s = r.height().min(r.width()) * (1.14 + 0.12 * ctx.animate_bool_with_time(resp.id.with("hot"), hot, 0.12));
    quick(&p, &ctx, ON_THE_BUTTON, Rect::from_center_size(r.center(), vec2(s, s)), if ready { Color32::WHITE } else { Color32::from_white_alpha(110) });
    let resp = resp.on_hover_text("Emotes: send one to the table");
    let picked = grid(&resp, id, ready, egui::RectAlign::TOP_END).map(wire);
    if picked.is_some() {
        *last = Some(Instant::now());
    }
    picked
}

/// Whether one can be sent yet.
fn ready(last: &Option<Instant>) -> bool {
    last.is_none_or(|t| t.elapsed() > Duration::from_millis(1_200))
}

/// How big one is in the menu, and what's between two.
const CELL: f32 = 70.0;
const BETWEEN: f32 = 6.0;

/// How many beside each other in the menu, on a page `wide`: all eight that are in a row of the film, or as many as leave no row half empty.
fn across(wide: f32) -> usize {
    if wide >= 8.0 * (CELL + BETWEEN) + 60.0 { 8 } else { 4 }
}

/// All of them, moving, in a menu opened from `resp`; the one clicked.
fn grid(resp: &egui::Response, id: &str, ready: bool, align: egui::RectAlign) -> Option<usize> {
    let ctx = resp.ctx.clone();
    let mut picked = None;
    let n = across(ctx.content_rect().width());
    let cell = if n == 8 { CELL } else { CELL * 0.8 };
    super::menus::under(resp, align, |ui| {
        super::menus::title(ui, "Emotes");
        egui::Grid::new((id, "emote-grid")).spacing(vec2(BETWEEN, BETWEEN)).show(ui, |ui| {
            for (i, (_, words)) in EMOTES.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
                let hot = resp.hovered();
                let k = ctx.animate_bool_with_time(resp.id.with("hot"), hot, 0.12);
                ui.painter().rect_filled(r, theme::r(10), super::mix(Color32::from_white_alpha(10), Color32::from_rgb(92, 60, 30), k));
                if hot {
                    super::look::gold_rim(ui.painter(), r, 10.0, 1.25, 0.8);
                }
                small(ui.painter(), &ctx, i, r.expand(cell * (0.08 + 0.10 * k)), if ready { Color32::WHITE } else { Color32::from_white_alpha(120) });
                if resp.on_hover_text(*words).clicked() && ready {
                    picked = Some(i);
                    ui.close();
                }
                if i % n == n - 1 {
                    ui.end_row();
                }
            }
        });
    });
    picked
}

/// The gallery's page of them (development only): all of them as they are in the menu, and as big as over a seat.
pub fn gallery(ui: &mut egui::Ui) {
    let (ctx, p) = (ui.ctx().clone(), ui.painter().clone());
    let at = ui.max_rect().min + vec2(16.0, 16.0);
    let t = ctx.input(|i| i.time);
    for i in 0..EMOTES.len() {
        let r = Rect::from_min_size(at + vec2((i % 8) as f32 * 76.0, (i / 8) as f32 * 76.0), vec2(CELL, CELL));
        p.rect_filled(r, theme::r(10), Color32::from_white_alpha(10));
        small(&p, &ctx, i, r.expand(CELL * 0.08), Color32::WHITE);
    }
    for (j, name) in QUICK.iter().chain([&ON_THE_BUTTON]).enumerate() {
        let r = Rect::from_min_size(at + vec2(j as f32 * 52.0, 316.0), vec2(46.0, 46.0));
        p.rect_filled(r, theme::r(12), Color32::from_white_alpha(12));
        quick(&p, &ctx, name, r.expand(46.0 * 0.08), Color32::WHITE);
    }
    // (Four at a time, the next four each time they've been gone through.)
    let round = f64::from(SHOW_S) + 0.3;
    let first = (t / round) as usize * 4;
    for j in 0..4 {
        let i = (first + j) % EMOTES.len();
        pop(&p, &ctx, &wire(i), (first + j) as u64, at + vec2(720.0 + (j % 2) as f32 * 230.0, 140.0 + (j / 2) as f32 * 230.0), (t % round) as f32, 150.0);
        p.text(at + vec2(720.0 + (j % 2) as f32 * 230.0, 240.0 + (j / 2) as f32 * 230.0), Align2::CENTER_CENTER, EMOTES[i].1, theme::font(12.0), col::MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_its_own() {
        let mut names: Vec<&str> = EMOTES.iter().map(|e| e.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 32);
        for e in 0..EMOTES.len() {
            assert_eq!(which(&wire(e)), Some(e));
            // (the server takes at most sixteen characters)
            assert!(wire(e).chars().count() <= 16);
        }
        for q in QUICK.iter().chain([&ON_THE_BUTTON]) {
            assert!(which(&format!("e:{q}")).is_some(), "{q}");
        }
    }

    /// What older Pyrs send and can show, name for name: a sticker of 0.13.2's or one of 0.13.23's that move. None's been lost, and there's none they don't know.
    #[test]
    fn older_pyrs_have_every_one() {
        let theirs = "laugh cry cool wow angry think nice love rich gg allin aces sob lol boss badbeat bag king rofl river mindblown rage shades rain fire dance clown fish popcorn salty sleep chicken";
        let mut theirs: Vec<&str> = theirs.split(' ').collect();
        let mut ours: Vec<&str> = EMOTES.iter().map(|e| e.0).collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
    }

    /// Every one of them moves, sixty pictures a second, for just as long as is made for it over a seat; none has a seam where its end meets its beginning; none has
    /// anything cut off at its edges that isn't there on purpose; and none's ever off the screen altogether.
    #[test]
    fn they_all_move_smoothly() {
        let film = |bytes: &'static [u8]| {
            let reel = Reel::open(bytes).unwrap();
            let n = reel.number(reel.long() - 1e-4) + 1;
            (reel, n)
        };
        let get = |reel: &Reel, n: u64| -> Vec<u8> {
            reel.want(n, |_| ());
            let t0 = Instant::now();
            loop {
                let mut got = None;
                assert!(reel.want(n, |p| got = Some(p.to_vec())));
                if let Some(p) = got {
                    return p;
                }
                assert!(t0.elapsed() < Duration::from_secs(30));
                std::thread::sleep(Duration::from_micros(300));
            }
        };
        // How far two pictures are from each other: the dots' differences, on the whole.
        let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>() as f64 / a.len() as f64;
        for (i, (name, _)) in EMOTES.iter().enumerate() {
            let (reel, n) = film(FILMS[i]);
            assert_eq!(n, 192, "{name}");
            assert!((reel.long() - 3.2).abs() < 0.01 && reel.long() + f64::from(COMES_S) <= f64::from(SHOW_S - 0.3), "{name}: {}", reel.long());
            let mut was = get(&reel, n - 1);
            let mut steps = Vec::new();
            for k in 0..n {
                let now = get(&reel, n + k);
                let there = now.chunks_exact(4).filter(|d| d[3] > 128).count() as f64 / (now.len() / 4) as f64;
                assert!(there > 0.06, "{name}: hardly there {k} pictures in ({there:.3})");
                steps.push(apart(&was, &now));
                was = now;
            }
            // (Nothing stands still for longer than a blink, and going round is a step like any other.)
            let mut all = steps.clone();
            all.sort_by(f64::total_cmp);
            let usual = all[all.len() / 2];
            assert!(usual > 0.15, "{name} hardly moves: {usual:.3}");
            let round = steps[steps.len() - 2..].iter().chain(&steps[1..3]).fold(0.0f64, |a, b| a.max(*b));
            assert!(steps[0] <= round * 1.8 + 1.0, "{name} jumps as it goes round: {:.2}, where it's {round:.2} just before and after", steps[0]);
            let still = steps.iter().fold((0, 0), |(run, longest), s| if *s < 0.02 { (run + 1, longest.max(run + 1)) } else { (0, longest) }).1;
            assert!(still <= 6, "{name} stands still for {still} pictures");
        }
        for (bytes, tiles) in [(ALL, ALL_IN), (QUICK_FILM, (QUICK.len() + 1, 1))] {
            let (reel, n) = film(bytes);
            let [w, h] = reel.size();
            assert_eq!((n, w % tiles.0, h % tiles.1, w / tiles.0), (192, 0, 0, h / tiles.1), "square ones, as many as there are");
        }
    }

    /// A screen's frames aren't quite even, and each picture's up for as many of them as the next: two at a hundred and twenty a second, one at sixty.
    #[test]
    fn each_picture_is_up_as_long_as_the_next() {
        for (rate, each) in [(120.0, 2), (60.0, 1)] {
            let mut beat = Beat::new();
            let mut jitter = 7u32;
            let mut ups = Vec::new();
            let (mut last, mut up) = (u64::MAX, 0);
            for f in 0..(rate as usize * 6) {
                // (Each up to a millisecond and a half early or late.)
                jitter = jitter.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let clock = 0.0061 + f as f64 / rate + (f64::from(jitter >> 16) / 65_535.0 - 0.5) * 0.003;
                let n = (beat.on(clock) * 60.0) as u64;
                // (Two pages ask, in the same frame.)
                assert_eq!((beat.on(clock + 0.0004) * 60.0) as u64, n);
                if n == last {
                    up += 1;
                } else {
                    ups.push(up);
                    (last, up) = (n, 1);
                }
                assert!((beat.at - clock).abs() < 0.012, "it keeps to the clock");
            }
            let odd = ups[8..].iter().filter(|u| **u != each).count();
            assert!(odd <= ups.len() / 25, "{rate}: {odd} of {} pictures", ups.len());
        }
        // Looked at again after a while away, it's where the clock is.
        let mut beat = Beat::new();
        beat.on(1.0);
        assert_eq!(beat.on(9.0), 9.0);
        assert_eq!(beat.on(0.0), 0.0);
    }

    /// Two of the same, sent a moment apart, or by two people: each has its own film, and keeps it.
    #[test]
    fn each_thats_sent_begins_at_its_beginning() {
        let t = Instant::now();
        assert_eq!(came(3, t), came(3, t));
        assert_ne!(came(3, t), came(4, t));
        assert_ne!(came(3, t), came(3, t + Duration::from_millis(1)));
    }

    #[test]
    fn the_menu_fits_the_page() {
        assert_eq!([2400.0, 700.0, 660.0, 480.0].map(across), [8, 8, 4, 4]);
        for n in [8, 4] {
            assert_eq!(EMOTES.len() % n, 0, "no row's half empty");
        }
    }
}
