//! Pyr Casino's pictures: the floor, the tables, every game's tile and the slots' symbols, made
//! from Meshy renders by `tools/make-casino-art.py` and kept in the app (WebP). Each is read
//! the first time it's wanted, off the screen's thread, and kept as a texture after that
//! (at the size asked for: one drawn small is made small first, so it stays smooth).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, pos2};

macro_rules! pics {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../assets/casino/", $name, ".webp")))),*]
    };
}

/// Whether there's a picture of that name.
#[cfg(test)]
pub fn there(name: &str) -> bool {
    PICS.iter().any(|p| p.0 == name)
}

/// Every picture, by name.
const PICS: &[(&str, &[u8])] = pics![
    "floor",
    "dragon-lair",
    "bonfire",
    "table-poker",
    "table-blackjack",
    "table-baccarat",
    "felt-green",
    "card-back",
    "chip",
    "room-back",
    "room-table",
    "tile-sevens",
    "tile-zeus",
    "poster-zeus",
    "tile-candy",
    "poster-candy",
    "tile-mole",
    "poster-mole",
    "tile-fish",
    "poster-fish",
    "tile-ronin",
    "poster-ronin",
    "tile-lives",
    "poster-lives",
    "tile-frost",
    "poster-frostbeard",
    "tile-light",
    "poster-light",
    "tile-double",
    "poster-double",
    "tile-moon",
    "poster-moon",
    "tile-high",
    "poster-high",
    "tile-grind",
    "poster-grinder",
    "tile-sticky",
    "poster-sticky",
    "tile-asgard",
    "poster-asgard",
    "tile-garden",
    "poster-garden",
    "tile-ember",
    "poster-ember",
    "tile-bluff",
    "poster-bluff",
    "tile-bluff-own",
    "poster-bluff-own",
    "tile-blackjack",
    "tile-dragon",
    "tile-roulette",
    "tile-baccarat",
    "tile-craps",
    "tile-dice",
    "tile-keno",
    "tile-phoenix",
    "tile-tables",
    "tile-timebombs",
    "tile-tourney",
    "tile-friday",
    "tile-bombpot",
    "tile-plinko",
    "plinko-back",
    "tile-domino",
    "table-domino",
    "domino-room",
    "sevens-symbols",
    "dragon-symbols",
    "dragon-age1",
    "dragon-age2",
    "dragon-age3",
    "dragon-age4",
    "dragon-age5",
    "reels-scoville-tile",
    "reels-scoville-symbols",
    "reels-deepsea-tile",
    "reels-deepsea-symbols",
    "reels-cosmic-tile",
    "reels-cosmic-symbols",
    "reels-sugar-tile",
    "reels-sugar-symbols",
    "reels-goldrush-tile",
    "reels-goldrush-symbols",
    "reels-neon-tile",
    "reels-neon-symbols",
    "reels-tomb-tile",
    "reels-tomb-symbols",
    "reels-frost-tile",
    "reels-frost-symbols",
    "reels-cauldron-tile",
    "reels-cauldron-symbols",
    "reels-hoard-tile",
    "reels-hoard-symbols",
    "reels-grind-tile",
    "reels-grind-symbols",
    "reels-cabaret-tile",
    "reels-cabaret-symbols",
    "host-scoville",
    "host-sugar",
    "host-grind",
    "host-frost",
    "rr-scoville-back",
    "rr-scoville-bonus",
    "rr-scoville-pieces",
    "rr-scoville-features",
    "rr-deepsea-back",
    "rr-deepsea-bonus",
    "rr-deepsea-pieces",
    "rr-deepsea-features",
    "rr-cosmic-back",
    "rr-cosmic-bonus",
    "rr-cosmic-pieces",
    "rr-cosmic-features",
    "rr-sugar-back",
    "rr-sugar-bonus",
    "rr-sugar-pieces",
    "rr-sugar-features",
    "rr-goldrush-back",
    "rr-goldrush-bonus",
    "rr-goldrush-pieces",
    "rr-goldrush-features",
    "rr-neon-back",
    "rr-neon-bonus",
    "rr-neon-pieces",
    "rr-neon-features",
    "rr-tomb-back",
    "rr-tomb-bonus",
    "rr-tomb-pieces",
    "rr-tomb-features",
    "rr-frost-back",
    "rr-frost-bonus",
    "rr-frost-pieces",
    "rr-frost-features",
    "rr-cauldron-back",
    "rr-cauldron-bonus",
    "rr-cauldron-pieces",
    "rr-cauldron-features",
    "rr-hoard-back",
    "rr-hoard-bonus",
    "rr-hoard-pieces",
    "rr-hoard-features",
    "rr-grind-back",
    "rr-grind-bonus",
    "rr-grind-pieces",
    "rr-grind-features",
    "rr-cabaret-back",
    "rr-cabaret-bonus",
    "rr-cabaret-pieces",
    "rr-cabaret-features",
    "sevens-features",
    "dragon-features",
    // Reel Row Remastered (0.13.2), 0.13.28's: bombs, coins and collectors, the four wilds, the
    // Hot Wild's and the Espresso Shot's reels, the jackpots' plaques, the big wins' plaques, and
    // each machine's splash.
    "rr-bombs",
    "rr-coins",
    "rr-wilds",
    "rr-reel-hot",
    "rr-reel-shot",
    "rr-jackpots",
    "rr-plaques",
    "win-crown",
    "win-laurel",
    // What pours down when somebody wins (0.16.32, `coin.py`): the casino's own coin, in sixteen pictures of half a turn.
    "coin",
    // The Bomb Pot's wheel (0.16.32, rebuild/tools/release-0.16.32/prizewheel.py): its disk, which turns, and what stands still round and over it.
    "bombwheel-disk",
    "bombwheel-rim",
    "bombwheel-hub",
    "bombwheel-pointer",
    // Its bang (`bang.py`): a film of it, picture by picture; and what it leaves on the cloth.
    "bomb-bang",
    "bomb-scorch",
    "rr-scoville-splash",
    "rr-deepsea-splash",
    "rr-cosmic-splash",
    "rr-sugar-splash",
    "rr-goldrush-splash",
    "rr-neon-splash",
    "rr-tomb-splash",
    "rr-frost-splash",
    "rr-cauldron-splash",
    "rr-hoard-splash",
    "rr-grind-splash",
    "rr-cabaret-splash",
    // The lobby (0.16.29): the games' posters, its wide cards, the hall behind it, the pages' heads, the small pieces.
    "icons",
    "tier-medals",
    "chip-heaps",
    "chips-classic",
    "chips-neon",
    "chips-gold",
    "chips-onyx",
    "chips-glass",
    "dealer-button",
    "poker-floor",
    "table-roulette",
    "table-craps",
    "wheel-bowl",
    "wheel-rotor",
    "back-dice",
    "back-keno",
    "hall",
    "hero-bonfire",
    "hero-phoenix",
    "hero-bounty",
    "hero-friday",
    "hero-tables",
    "head-vip",
    "head-leaders",
    "poster-sevens",
    "poster-dragon",
    "poster-scoville",
    "poster-deepsea",
    "poster-cosmic",
    "poster-sugar",
    "poster-goldrush",
    "poster-neon",
    "poster-tomb",
    "poster-frost",
    "poster-cauldron",
    "poster-hoard",
    "poster-grind",
    "poster-cabaret",
    "poster-blackjack",
    "poster-roulette",
    "poster-baccarat",
    "poster-craps",
    "poster-domino",
    "poster-plinko",
    "poster-dice",
    "poster-keno",
    // The store (0.16.32).
    "store-hall",
    "store-hero",
    "store-star",
    "store-chest0",
    "store-chest1",
    "store-chest2",
    "store-pack0",
    "store-pack1",
    "store-pack2",
    "store-chips0",
    "store-chips1",
    "store-chips2",
    "store-lux0",
    "store-lux1",
    "store-lux2",
    "store-lux3",
];

enum Slot {
    Reading,
    /// Made, and since when: it's a texture the next time it's asked for.
    Read(ColorImage, std::time::Instant),
    /// The texture, and when it was last drawn.
    Ready(TextureHandle, std::time::Instant),
    Failed,
}

impl Slot {
    /// Nobody's asked for it in a good while. (One that came too late to be drawn too, the size of a window that was being pulled bigger: it was kept for
    /// good, up to 13 MB of it.)
    fn unused(&self, now: std::time::Instant) -> bool {
        matches!(self, Slot::Read(_, since) | Slot::Ready(_, since) if now.duration_since(*since) > UNUSED_FOR)
    }
}

/// A picture not drawn for this long is let go (the graphics card's memory and Pyr's): the
/// casino's pictures are big, kept at every size they were drawn at, and were kept for as long
/// as Pyr was open. Bug reports 669 and 670: the PC's memory 87 to 94% in use, Pyr's own 450 to
/// 730 MB, and the graphics card out of room for a frame. It's read again if it's wanted.
const UNUSED_FOR: std::time::Duration = std::time::Duration::from_secs(90);

/// (name, the size it was made for: 0 as it is) → where it's got to.
fn cache() -> &'static Mutex<HashMap<(&'static str, u32), Slot>> {
    static C: OnceLock<Mutex<HashMap<(&'static str, u32), Slot>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// The graphics card was opened again, with nothing on it: they're read again as they're shown.
pub fn forget() {
    if let Ok(mut c) = cache().lock() {
        c.retain(|_, slot| !matches!(slot, Slot::Ready(..)));
    }
}

/// Prop bets' pictures (Meshy's, cut by hand for the cards: see `props`).
const PROP_PICS: &[(&str, &[u8])] = &[
    ("props-banner", include_bytes!("../../assets/props/banner.webp")),
    ("props-card-bg", include_bytes!("../../assets/props/card-bg.webp")),
    ("props-emblem", include_bytes!("../../assets/props/emblem.webp")),
    ("props-won", include_bytes!("../../assets/props/won.webp")),
    ("props-lock", include_bytes!("../../assets/props/lock.webp")),
    ("props-chip-emerald", include_bytes!("../../assets/props/chip-emerald.webp")),
    ("props-chip-ruby", include_bytes!("../../assets/props/chip-ruby.webp")),
    ("props-chip-sapphire", include_bytes!("../../assets/props/chip-sapphire.webp")),
    ("props-chip-amber", include_bytes!("../../assets/props/chip-amber.webp")),
    ("props-chip-amethyst", include_bytes!("../../assets/props/chip-amethyst.webp")),
    ("props-chip-pearl", include_bytes!("../../assets/props/chip-pearl.webp")),
];

/// Playing cards' pictures (Meshy's, 0.13.22): the backs, the court figures (jacks, queens and
/// kings of clubs, diamonds, hearts and spades) and the ace of spades. See `poker::cards`.
const CARD_PICS: &[(&str, &[u8])] = &[
    ("card-back-ember", include_bytes!("../../assets/cards/back-ember.webp")),
    ("card-back-midnight", include_bytes!("../../assets/cards/back-midnight.webp")),
    ("card-back-jade", include_bytes!("../../assets/cards/back-jade.webp")),
    ("card-back-gold", include_bytes!("../../assets/cards/back-gold.webp")),
    ("card-back-inferno", include_bytes!("../../assets/cards/back-inferno.webp")),
    ("card-back-aurora", include_bytes!("../../assets/cards/back-aurora.webp")),
    ("card-back-crown", include_bytes!("../../assets/cards/back-crown.webp")),
    ("card-back-prism", include_bytes!("../../assets/cards/back-prism.webp")),
    ("card-back-phoenix", include_bytes!("../../assets/cards/back-phoenix.webp")),
    ("card-ace-spades", include_bytes!("../../assets/cards/ace-spades.webp")),
    ("card-jc", include_bytes!("../../assets/cards/jc.webp")),
    ("card-jd", include_bytes!("../../assets/cards/jd.webp")),
    ("card-jh", include_bytes!("../../assets/cards/jh.webp")),
    ("card-js", include_bytes!("../../assets/cards/js.webp")),
    ("card-qc", include_bytes!("../../assets/cards/qc.webp")),
    ("card-qd", include_bytes!("../../assets/cards/qd.webp")),
    ("card-qh", include_bytes!("../../assets/cards/qh.webp")),
    ("card-qs", include_bytes!("../../assets/cards/qs.webp")),
    ("card-kc", include_bytes!("../../assets/cards/kc.webp")),
    ("card-kd", include_bytes!("../../assets/cards/kd.webp")),
    ("card-kh", include_bytes!("../../assets/cards/kh.webp")),
    ("card-ks", include_bytes!("../../assets/cards/ks.webp")),
];

pub(crate) fn bytes(name: &str) -> Option<(&'static str, &'static [u8])> {
    PICS.iter().chain(PROP_PICS.iter()).chain(CARD_PICS.iter()).chain(crate::poker::deck::PICS.iter()).chain(crate::poker::sharp_deck::PICS.iter()).chain(crate::board_art::PICS.iter()).find(|(n, _)| *n == name).map(|(n, b)| (*n, *b))
}

/// A picture as a frame goes round something: its corners as they are, its sides stretched along their length alone, its middle both ways. `outer`: all of
/// it. `cut`: how far in its corners go (left, top, right, bottom), and `scale`: how many points for each of that, both as if the picture were 1600 across,
/// whatever it is. Whether it's there yet.
pub fn nine(p: &egui::Painter, name: &str, outer: egui::Rect, cut: [f32; 4], scale: f32) -> bool {
    // (Its middle's the biggest thing on the page and has all the picture there is; its rim's a good deal smaller than that, and out of one its own size it
    // isn't all jags.)
    let Some(whole) = tex(p.ctx(), name, 0) else { return false };
    // (In steps, so that a window that's being pulled bigger keeps the one it has: at each its own to the pixel, every frame asked for another, and none of
    // them came in time to be drawn. And never without one.)
    let wide = rim_wide(1600.0 * scale * p.ctx().pixels_per_point(), whole.size()[0]);
    let rim = (wide > 0).then(|| tex_at(p.ctx(), name, wide)).flatten().unwrap_or_else(|| whole.clone());
    let size = egui::vec2(1600.0, 1600.0 * whole.size_vec2().y / whole.size_vec2().x);
    // (Never more corner than there's room for.)
    let k = scale.min(outer.width() / (cut[0] + cut[2])).min(outer.height() / (cut[1] + cut[3]));
    let xs = [outer.left(), outer.left() + cut[0] * k, outer.right() - cut[2] * k, outer.right()];
    let ys = [outer.top(), outer.top() + cut[1] * k, outer.bottom() - cut[3] * k, outer.bottom()];
    let us = [0.0, cut[0] / size.x, 1.0 - cut[2] / size.x, 1.0];
    let vs = [0.0, cut[1] / size.y, 1.0 - cut[3] / size.y, 1.0];
    let mut m = egui::Mesh::with_texture(rim.id());
    for (y, v) in ys.iter().zip(vs) {
        for (x, u) in xs.iter().zip(us) {
            m.vertices.push(egui::epaint::Vertex { pos: egui::pos2(*x, *y), uv: egui::pos2(u, v), color: egui::Color32::WHITE });
        }
    }
    for a in (0..3u32).flat_map(|j| (0..3).map(move |i| j * 4 + i)).filter(|a| *a != 5) {
        m.add_triangle(a, a + 1, a + 4);
        m.add_triangle(a + 1, a + 5, a + 4);
    }
    p.add(egui::Shape::mesh(m));
    p.image(whole.id(), Rect::from_min_max(pos2(xs[1], ys[1]), pos2(xs[2], ys[2])), Rect::from_min_max(pos2(us[1], vs[1]), pos2(us[2], vs[2])), Color32::WHITE);
    true
}

/// How wide a picture its rim's drawn out of, for one that comes to `px` across on the screen, of a picture `all` across: in steps, and 0 for all there is.
fn rim_wide(px: f32, all: usize) -> u32 {
    let wide = (px.clamp(1.0, 8192.0).ceil() as u32).div_ceil(128) * 128;
    if wide as usize >= all { 0 } else { wide }
}

/// Whether there's a picture by this name.
#[cfg(test)]
pub fn has(name: &str) -> bool {
    bytes(name).is_some()
}

/// Lets go of what hasn't been drawn for a while (told now and then while the casino's not on the screen: nobody asks for a picture then).
pub fn rest() {
    if let Ok(mut c) = cache().lock() {
        let now = std::time::Instant::now();
        c.retain(|_, slot| !slot.unused(now));
    }
}

thread_local! {
    /// How many pictures were asked for that weren't there yet (see [`super::curtain`]).
    static NOT_YET: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Something drawn is still being read or made.
pub fn not_yet() {
    NOT_YET.set(NOT_YET.get().saturating_add(1));
}

/// How many that was since this was last asked.
pub fn were_not_yet() -> u32 {
    NOT_YET.replace(0)
}

/// Which pictures were asked for on this thread, the cast's among them, since this was last asked: what a page shows, whether it's been read yet or not.
#[cfg(test)]
pub(crate) mod asked {
    use std::cell::RefCell;
    use std::collections::BTreeSet;

    use eframe::egui::Rect;

    thread_local! {
        static ASKED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
        static SAID: RefCell<Vec<(String, Rect)>> = const { RefCell::new(Vec::new()) };
        static PLATES: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
    }

    /// Words that are drawn as shapes, a letter at a time (names in metal, the lobby's running line): among a frame's shapes there's nothing left to read. And where they are, as far as they're seen.
    pub fn says(words: &str, at: Rect) {
        SAID.with(|s| s.borrow_mut().push((words.to_string(), at)));
    }

    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub fn said() -> Vec<(String, Rect)> {
        SAID.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    /// Something to press: other words than its own keep off it.
    pub fn plate(at: Rect) {
        PLATES.with(|s| s.borrow_mut().push(at));
    }

    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub fn plates() -> Vec<Rect> {
        PLATES.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    /// A window's up over all that's been drawn: it's behind it, darkened, and nothing on the window has to keep clear of it.
    pub fn behind() {
        SAID.with(|s| s.borrow_mut().iter_mut().for_each(|w| w.1 = Rect::NOTHING));
        PLATES.with(|s| s.borrow_mut().clear());
    }

    pub fn note(name: String) {
        ASKED.with(|a| a.borrow_mut().insert(name));
    }

    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub fn take() -> BTreeSet<String> {
        ASKED.with(|a| std::mem::take(&mut *a.borrow_mut()))
    }
}

/// The picture as a texture, at most `max_px` across or down (0: as it is); None while it's
/// still being read (the screen is drawn again when it's ready).
pub fn tex(ctx: &egui::Context, name: &str, max_px: u32) -> Option<TextureHandle> {
    // Sizes go in steps, so a picture drawn a little bigger or smaller keeps its texture (and
    // in the screen's own pixels: a scaled-up screen gets a sharper one).
    let max_px = (max_px as f32 * ctx.pixels_per_point()).round() as u32;
    tex_at(ctx, name, if max_px == 0 { 0 } else { max_px.next_power_of_two().max(32) })
}

/// The same, at most `size` of the screen's own pixels across or down, to the pixel.
fn tex_at(ctx: &egui::Context, name: &str, size: u32) -> Option<TextureHandle> {
    let (name, data) = bytes(name)?;
    #[cfg(test)]
    asked::note(name.to_string());
    let key = (name, size);
    let mut c = cache().lock().ok()?;
    let now = std::time::Instant::now();
    // Now and then, what hasn't been drawn for a while goes.
    {
        static SWEPT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
        if let Ok(mut swept) = SWEPT.try_lock()
            && swept.is_none_or(|t| now.duration_since(t) > std::time::Duration::from_secs(15))
        {
            *swept = Some(now);
            c.retain(|_, slot| !slot.unused(now));
        }
    }
    match c.get_mut(&key) {
        Some(Slot::Ready(t, used)) => {
            *used = now;
            return Some(t.clone());
        }
        Some(Slot::Reading) => {
            not_yet();
            return None;
        }
        Some(Slot::Failed) => return None,
        Some(slot @ Slot::Read(..)) => {
            let Slot::Read(img, _) = std::mem::replace(slot, Slot::Failed) else { return None };
            let t = ctx.load_texture(format!("casino-{name}-{size}"), img, TextureOptions::LINEAR);
            *slot = Slot::Ready(t.clone(), now);
            return Some(t);
        }
        None => {}
    }
    c.insert(key, Slot::Reading);
    not_yet();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        #[cfg(debug_assertions)]
        let t = std::time::Instant::now();
        let read = image::load_from_memory_with_format(data, image::ImageFormat::WebP).map(|im| {
            let im = im.into_rgba8();
            let (w, h) = im.dimensions();
            if size > 0 && w.max(h) > size {
                let k = size as f64 / w.max(h) as f64;
                let to = |n: u32| ((n as f64 * k).round() as u32).max(1);
                return super::sharp::smaller(&im, [to(w), to(h)]);
            }
            ColorImage::from_rgba_unmultiplied([w as usize, h as usize], im.as_raw())
        });
        #[cfg(debug_assertions)]
        crate::dev_times::took(format_args!("{name} at {size}"), t);
        if let Ok(mut c) = cache().lock() {
            c.insert(
                key,
                match read {
                    Ok(img) => Slot::Read(img, std::time::Instant::now()),
                    Err(e) => {
                        tracing::warn!("casino picture {name} couldn't be read: {e}");
                        Slot::Failed
                    }
                },
            );
        }
        ctx.request_repaint();
    });
    None
}

/// The part of a picture `size` big that covers `r` (cut to `r`'s shape about `focus`, a
/// fraction across and down: the middle is (0.5, 0.5)).
pub(super) fn cover_uv(size: [usize; 2], r: Rect, focus: (f32, f32)) -> Rect {
    let (iw, ih) = (size[0] as f32, size[1] as f32);
    let (want, have) = (r.width() / r.height().max(1.0), iw / ih.max(1.0));
    if have > want {
        let k = want / have;
        let x = ((focus.0 - k / 2.0).max(0.0)).min(1.0 - k);
        Rect::from_min_max(pos2(x, 0.0), pos2(x + k, 1.0))
    } else {
        let k = have / want;
        let y = ((focus.1 - k / 2.0).max(0.0)).min(1.0 - k);
        Rect::from_min_max(pos2(0.0, y), pos2(1.0, y + k))
    }
}

/// Draws a picture to fill `r` (cut to `r`'s shape about its middle, like a cover), tinted.
pub fn cover(p: &egui::Painter, ctx: &egui::Context, name: &str, r: Rect, max_px: u32, tint: Color32) -> bool {
    let Some(t) = tex(ctx, name, max_px) else { return false };
    p.image(t.id(), r, cover_uv(t.size(), r, (0.5, 0.5)), tint);
    true
}

/// What of a picture drawn over `whole` is in `r`, each place in it in the tint `c` gives it (how far across and down `r` it is, 0 to 1): to have it fade out
/// at its sides, or lit from somewhere.
pub fn lit(p: &egui::Painter, ctx: &egui::Context, name: &str, whole: Rect, r: Rect, max_px: u32, c: impl Fn(f32, f32) -> Color32) -> bool {
    let Some(t) = tex(ctx, name, max_px) else { return false };
    lit_by(p, &t, whole, r, c);
    true
}

/// The same, of a picture that's at hand.
pub fn lit_by(p: &egui::Painter, t: &TextureHandle, whole: Rect, r: Rect, c: impl Fn(f32, f32) -> Color32) {
    const ACROSS: u32 = 28;
    const DOWN: u32 = 14;
    let mut m = egui::Mesh::with_texture(t.id());
    for j in 0..=DOWN {
        for i in 0..=ACROSS {
            let (u, v) = (i as f32 / ACROSS as f32, j as f32 / DOWN as f32);
            let q = r.min + egui::vec2(u * r.width(), v * r.height());
            let uv = pos2((q.x - whole.left()) / whole.width(), (q.y - whole.top()) / whole.height());
            m.vertices.push(egui::epaint::Vertex { pos: q, uv, color: c(u, v) });
            if i < ACROSS && j < DOWN {
                let k = j * (ACROSS + 1) + i;
                m.add_triangle(k, k + 1, k + ACROSS + 1);
                m.add_triangle(k + 1, k + ACROSS + 2, k + ACROSS + 1);
            }
        }
    }
    p.add(egui::Shape::mesh(m));
}

/// Like [`cover`], its corners rounded by `radius`, cut about `focus` (a fraction of the
/// picture across and down).
#[allow(clippy::too_many_arguments)]
pub fn cover_rounded(p: &egui::Painter, ctx: &egui::Context, name: &str, r: Rect, radius: f32, focus: (f32, f32), max_px: u32, tint: Color32) -> bool {
    match cover_rounded_shape(ctx, name, r, radius, focus, max_px, tint) {
        Some(shape) => {
            p.add(shape);
            true
        }
        None => false,
    }
}

/// [`cover_rounded`]'s shape (to put in a place kept for it, behind what's drawn after).
pub fn cover_rounded_shape(ctx: &egui::Context, name: &str, r: Rect, radius: f32, focus: (f32, f32), max_px: u32, tint: Color32) -> Option<egui::Shape> {
    let t = tex(ctx, name, max_px)?;
    let uv = cover_uv(t.size(), r, focus);
    Some(rounded(&t, r, radius, uv, tint))
}

/// A picture squeezed or stretched to fill `r` whole (a card's back as it turns over), its
/// corners rounded by `radius`.
pub fn stretch_rounded(p: &egui::Painter, ctx: &egui::Context, name: &str, r: Rect, radius: f32, max_px: u32, tint: Color32) -> bool {
    let Some(t) = tex(ctx, name, max_px) else { return false };
    p.add(rounded(&t, r, radius, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint));
    true
}

/// The part `uv` of a picture in `r`, its corners rounded.
#[allow(clippy::too_many_arguments)]
pub fn part_rounded(p: &egui::Painter, ctx: &egui::Context, name: &str, uv: Rect, r: Rect, radius: f32, max_px: u32, tint: Color32) -> bool {
    let Some(t) = tex(ctx, name, max_px) else { return false };
    p.add(rounded(&t, r, radius, uv, tint));
    true
}

/// The part `uv` of a texture in `r`, its corners rounded.
fn rounded(t: &TextureHandle, r: Rect, radius: f32, uv: Rect, tint: Color32) -> egui::Shape {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let to_uv = |q: Pos2| pos2(uv.left() + (q.x - r.left()) / r.width().max(1.0) * uv.width(), uv.top() + (q.y - r.top()) / r.height().max(1.0) * uv.height());
    let mut m = egui::Mesh::with_texture(t.id());
    let c = r.center();
    m.vertices.push(egui::epaint::Vertex { pos: c, uv: to_uv(c), color: tint });
    let seg = 8;
    // Clockwise from the bottom right (y grows downwards).
    let corners = [(pos2(r.right() - rad, r.bottom() - rad), 0.0f32), (pos2(r.left() + rad, r.bottom() - rad), 90.0), (pos2(r.left() + rad, r.top() + rad), 180.0), (pos2(r.right() - rad, r.top() + rad), 270.0)];
    for (cc, a0) in corners {
        for i in 0..=seg {
            let a = (a0 + 90.0 * i as f32 / seg as f32).to_radians();
            let q = cc + egui::vec2(a.cos(), a.sin()) * rad;
            m.vertices.push(egui::epaint::Vertex { pos: q, uv: to_uv(q), color: tint });
        }
    }
    let n = 4 * (seg + 1) as u32;
    for i in 1..=n {
        m.add_triangle(0, i, if i == n { 1 } else { i + 1 });
    }
    egui::Shape::mesh(m)
}

/// One cell of a 3 x 3 sheet of symbols (0 to 8, left to right, top to bottom) drawn in `r`.
/// (`max_px` is for the whole sheet: three cells across.)
pub fn cell(p: &egui::Painter, ctx: &egui::Context, sheet: &str, i: usize, r: Rect, max_px: u32, tint: Color32) -> bool {
    let Some(t) = tex(ctx, sheet, max_px) else { return false };
    let (cx, cy) = ((i % 3) as f32, (i / 3) as f32);
    let uv = Rect::from_min_max(pos2(cx / 3.0, cy / 3.0), pos2((cx + 1.0) / 3.0, (cy + 1.0) / 3.0));
    p.image(t.id(), r, uv, tint);
    true
}

/// `cell`, cut `inset` (a fraction of the cell) in from its edges: some sheets came with lines
/// between their cells.
#[allow(clippy::too_many_arguments)]
pub fn cell_inset(p: &egui::Painter, ctx: &egui::Context, sheet: &str, i: usize, r: Rect, max_px: u32, tint: Color32, inset: f32) -> bool {
    let Some(t) = tex(ctx, sheet, max_px) else { return false };
    let (cx, cy) = ((i % 3) as f32, (i / 3) as f32);
    let d = inset / 3.0;
    let uv = Rect::from_min_max(pos2(cx / 3.0 + d, cy / 3.0 + d), pos2((cx + 1.0) / 3.0 - d, (cy + 1.0) / 3.0 - d));
    p.image(t.id(), r.shrink(r.width() * inset), uv, tint);
    true
}

/// The part of a picture (a fraction of it, from 0 to 1 each way) drawn in `r`.
pub fn part(p: &egui::Painter, ctx: &egui::Context, name: &str, uv: Rect, r: Rect, max_px: u32, tint: Color32) -> bool {
    let Some(t) = tex(ctx, name, max_px) else { return false };
    p.image(t.id(), r, uv, tint);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_reads() {
        for (name, data) in PICS.iter().chain(PROP_PICS).chain(CARD_PICS).chain(crate::poker::deck::PICS).chain(crate::poker::sharp_deck::PICS).chain(crate::board_art::PICS) {
            let im = image::load_from_memory_with_format(data, image::ImageFormat::WebP).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(im.width() >= 64 && im.height() >= 64, "{name}");
        }
    }

    /// (What an outside reader found, Dec 25: roulette's and craps' tables are as big as the page has room for, so a window that was being pulled bigger
    /// asked for another rim in every frame, each read from the whole picture on a thread of its own, and kept each of them for good.)
    #[test]
    fn a_window_pulled_bigger_makes_a_handful_of_rims() {
        let mut asked = std::collections::BTreeSet::new();
        for px in 600..4_200 {
            let wide = rim_wide(px as f32, 2400);
            assert!(wide == 0 && px > 2_100 || wide >= px, "{px}: {wide}");
            asked.insert(wide);
        }
        assert!(asked.len() <= 16, "{asked:?}");
        assert_eq!((rim_wide(f32::NAN, 2400), rim_wide(0.0, 2400), rim_wide(f32::INFINITY, 2400)), (0, 128, 0));
        // And one that nobody drew goes, as one that was drawn does.
        let (then, img) = (std::time::Instant::now(), ColorImage::filled([2, 2], Color32::WHITE));
        let made = Slot::Read(img, then);
        assert!(!made.unused(then + UNUSED_FOR) && made.unused(then + UNUSED_FOR + std::time::Duration::from_secs(1)) && !Slot::Reading.unused(then + 9 * UNUSED_FOR));
    }
}
