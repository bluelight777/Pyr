//! A screen that's being shared, in a window of its own, in compact mode (0.17.3, Blue: "In compact mode when someone is screen sharing I want
//! it to have a popout mode with magnetic snapping and the ability to resize the screen being shared, make it look amazing").
//!
//! In the slim window a share's a hand's breadth wide. "Pop out" lifts it off into a window of its own, which stays over a game, goes where
//! it's dragged, sticks to the screens' edges and to Pyr's own window (magnet.rs, hands.rs), is as big as it's pulled and always in the share's
//! own shape, and is nothing but the picture till it's pointed at (look.rs). Put back into Pyr, it flies to where it came from.
//!
//! Each is one of egui's deferred viewports. [`PyrApp::popped_step`] shows it in every frame of Pyr's own window; it's laid out and painted by
//! itself ([`frame`]), with a texture of its own. A video's new picture is put on that and the window's painted again as it was, and that's all
//! that's done for it ([`PyrApp::popped_again`]): Pyr's own window rests meanwhile.
//!
//! Once I've had one out, the next share I watch is out too, where that one was, till I put one back (`Settings::compact_popped`).
//!
//! Pyr's own window in compact mode is moved by the same hand and caught by the same magnet (Blue: "Pyr compact mode should be magnetic too"):
//! [`drag_pyr`].

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::Again;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel, pos2, vec2};
use parking_lot::Mutex;
use pyr_engine::Engine;
use pyr_engine::config::Settings;
use pyr_engine::state::{AppState, SharedFrame, VideoKey};
use pyr_proto::media::track;

use crate::app::{Act, OnScreen, PyrApp};
use crate::draw::{MayDraw, Pens, ShareInk};
use crate::theme;
use crate::zoom::Zoom;

mod hands;
mod look;
mod magnet;

use hands::{What, Who};
use look::{Did, Look, Says};
use magnet::{Around, Grip, Side, Stuck};

/// How long a window that's asked for may take to be there, and to have its picture on it, before it's shown without.
const MADE: Duration = Duration::from_secs(2);
const PAINTED: Duration = Duration::from_millis(400);
/// How long one that goes back into Pyr waits for its place there, and how long it may be on its way.
const FINDS: Duration = Duration::from_millis(120);
const LEAVES: Duration = Duration::from_millis(600);
/// How long its room in Pyr's own window takes to fold up under it (seconds).
const FOLDS: f32 = 0.22;
/// A double click this soon after it was moved is the end of that (seconds).
const JUST_MOVED: f64 = 0.5;

/// How far a window's got.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// It's being made, out of sight (since when). Pyr has the picture still.
    Made(Instant),
    /// It's there.
    Open(Instant),
    /// On its way back into Pyr, where a place is made for it. `sent`: since when it's been told where to.
    Leaving { since: Instant, sent: Option<Instant> },
    /// It's on its place in there. It's gone once Pyr has drawn the picture under it, this many of its frames later.
    Back(u8),
}

/// What there is of a share in Pyr's own window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum There {
    /// Its picture.
    Picture,
    /// A line that says it's in a window of its own: how much of its picture's room is still to be folded up (1 to 0), and whether that window's
    /// there to be seen yet.
    Line { left: f32, open: bool },
    /// An empty place for it, that much of it unfolded (0 to 1): it's on its way.
    Place(f32),
}

/// A share that's out.
struct Out {
    key: VideoKey,
    id: u64,
    view: ViewportId,
    inside: Arc<Mutex<Inside>>,
    stage: Stage,
    /// Where it goes once it's seen (pixels). On Windows, once its window's there.
    to: Option<Rect>,
    /// Elsewhere, how big it opens (points).
    first: Vec2,
    /// The share's width over its height, as it was last.
    shape: f32,
    /// Its picture's never been in Pyr's own window: there's only the line for it there, from the start.
    straight: bool,
    /// Where it last came to rest.
    rests: Option<Rect>,
    /// There was something drawn on it.
    lines: bool,
}

/// What its window needs to lay itself out, whatever Pyr's own is doing.
struct Inside {
    engine: Arc<Engine>,
    key: VideoKey,
    id: u64,
    on: OnScreen,
    fps: (Instant, u32, f32),
    zoom: Zoom,
    pens: Pens,
    look: Look,
    /// It fills the screen it's on, and this is where it was before (pixels).
    full: Option<Rect>,
    /// Kept over the other windows; and a click on it leaves whatever's in front there.
    on_top: bool,
    quiet: bool,
    /// What's Pyr's own to do.
    asks: Vec<Act>,
    /// How big it was when it was last laid out (pixels).
    painted: Option<Vec2>,
    /// Nobody sees it yet: Pyr's own window waits for it to be painted.
    unseen: bool,
    /// It's on its way back into Pyr: its buttons are put away.
    leaves: bool,
    /// How often its lights had changed when it was last painted.
    lights: u64,
    /// (Linux) push to talk's key is held down in it.
    talks: bool,
    /// Something's being typed in it.
    types: bool,
    /// (Elsewhere than on Windows) since when it's been this big, and whether it's been put in the share's shape since.
    fitted: Option<(Vec2, Instant, bool)>,
}

impl There {
    /// With its window that far (`None`: there's none), and `straight`: it goes out, and never was in here.
    fn of(stage: Option<Stage>, straight: bool) -> There {
        match stage {
            None | Some(Stage::Made(_)) if straight => There::Line { left: 0.0, open: false },
            None | Some(Stage::Made(_) | Stage::Back(_)) => There::Picture,
            Some(Stage::Open(_)) if straight => There::Line { left: 0.0, open: true },
            Some(Stage::Open(since)) => There::Line { left: left(since.elapsed().as_secs_f32()), open: true },
            Some(Stage::Leaving { since, .. }) => There::Place(1.0 - left(since.elapsed().as_secs_f32())),
        }
    }
}

/// The shares that are out, and what's kept of them.
#[derive(Default)]
pub(crate) struct Popped {
    out: Vec<Out>,
    /// Which of those I'm watching are to be out.
    wish: HashMap<VideoKey, bool>,
    /// Where each one's picture is in Pyr's own window (points), and in which of its frames it was there.
    places: HashMap<VideoKey, (Rect, u64)>,
    /// When one was last put back into that.
    came: HashMap<VideoKey, Instant>,
    next: u64,
    /// `hands::rested`, and how often the lights of Pyr's own window had changed, as last seen.
    rested: u64,
    lights: u64,
}

impl Popped {
    /// What there is of it in Pyr's own window now. `by_itself`: one that's only just being watched goes out by itself.
    pub(crate) fn there(&self, key: VideoKey, by_itself: bool) -> There {
        match self.out.iter().find(|o| o.key == key) {
            Some(o) => There::of(Some(o.stage), o.straight),
            // (Its picture was never in here, and isn't going to be: it isn't put in for a moment only to fold up again.)
            None => There::of(None, *self.wish.get(&key).unwrap_or(&by_itself) && !self.places.contains_key(&key)),
        }
    }

    /// How long ago it was put back into Pyr's own window (seconds).
    pub(crate) fn came(&self, key: VideoKey) -> Option<f32> {
        Some(self.came.get(&key)?.elapsed().as_secs_f32())
    }

    /// Its picture's at `r` in Pyr's own window, in the frame that's being laid out: where it's lifted off, and where it goes back to.
    pub(crate) fn note(&mut self, ctx: &egui::Context, key: VideoKey, r: Rect) {
        self.places.insert(key, (r, ctx.cumulative_pass_nr()));
    }

    /// It's to be out, or not.
    pub(crate) fn wishes(&mut self, key: VideoKey, out: bool) {
        self.wish.insert(key, out);
    }

    /// Something in Pyr's own window says it's out, and was clicked: here it is. (`false`: it isn't out.)
    pub(crate) fn shows_where(&self, key: VideoKey) -> bool {
        let out = self.out.iter().find(|o| o.key == key);
        if let Some(o) = out {
            hands::front(o.id);
        }
        out.is_some()
    }

    /// Push to talk's key is held down in one of them. (On Wayland nobody else hears it there.)
    #[cfg(target_os = "linux")]
    pub(crate) fn talks(&self) -> bool {
        self.out.iter().any(|o| o.inside.lock().talks)
    }

    /// The graphics card has nothing on it any more: their pictures are put on it again.
    pub(crate) fn card_back(&self) {
        for o in &self.out {
            o.inside.lock().on = OnScreen::aside();
        }
    }

    /// The lights along Pyr's own window have changed since they were last painted.
    pub(crate) fn lit(&mut self) -> bool {
        let now = hands::lights(Who::Pyr).1;
        std::mem::replace(&mut self.lights, now) != now
    }
}

/// How much is still to be folded up `secs` after it began: quickly at first.
fn left(secs: f32) -> f32 {
    (1.0 - (secs / FOLDS).clamp(0.0, 1.0)).powi(3)
}

/// The shares I'm watching, and whose they are.
fn watched(st: &AppState) -> Vec<(VideoKey, String)> {
    let Some((call, s)) = st.call.as_ref().and_then(|c| Some((c, st.server(&c.server_key)?))) else { return Vec::new() };
    let mut all = Vec::new();
    for p in s.voice_in(call.channel_id) {
        let key = VideoKey { session: p.session, track: track::SCREEN };
        if p.session != call.session && call.watching.contains(&key) && p.tracks.iter().any(|t| t.id == track::SCREEN) {
            all.push((key, s.member_name(&p.user_id)));
        }
    }
    all
}

/// A frame's width over its height.
fn shape(f: &SharedFrame) -> f32 {
    f.width.max(1) as f32 / f.height.max(1) as f32
}

/// Whether that's another shape, and not the same one in another size, to the nearest pixel.
fn other(a: f32, b: f32) -> bool {
    (a - b).abs() > 0.006 * a.max(b)
}

/// Which of `wanted` goes out next, with those that are out already (`true`: and on their way still). One at a time: where the next one goes
/// depends on where this one comes to rest, and two that went together would come to rest on the same spot.
fn next_out(wanted: &[VideoKey], out: &[(VideoKey, bool)]) -> Option<VideoKey> {
    if out.iter().any(|o| o.1) {
        return None;
    }
    wanted.iter().copied().find(|k| !out.iter().any(|o| o.0 == *k))
}

// ---- Where it goes ----

/// What's kept of where the last one was: its window (left, top, width, height), and which side of Pyr's own it was stuck to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Kept {
    at: Option<Rect>,
    on: Option<Stuck>,
}

impl Kept {
    fn of(set: &Settings) -> Kept {
        let at = set.popped_at.filter(|r| r[2] > 0 && r[3] > 0).map(|[x, y, w, h]| Rect::from_min_size(pos2(x as f32, y as f32), vec2(w as f32, h as f32)));
        let on = set.popped_on.and_then(|[side, along, end]| {
            let side = *Side::ALL.get(usize::try_from(side).ok()?)?;
            Some(Stuck { side, along: along as f32, from_end: end != 0 })
        });
        Kept { at, on }
    }

    fn keep(self, set: &mut Settings) {
        set.popped_at = self.at.map(|r| [r.min.x, r.min.y, r.width(), r.height()].map(|v| v.round() as i32));
        set.popped_on = self.on.map(|s| {
            let side = Side::ALL.iter().position(|x| *x == s.side).unwrap_or(0);
            [side as i32, s.along.round() as i32, i32::from(s.from_end)]
        });
    }
}

/// Where one opens (pixels): where the last one was, on the same spot of Pyr's own window if it was stuck there; and the first time, beside
/// that. Never on one that's out already.
fn opens(around: &Around, kept: Kept, shape: f32) -> Rect {
    let there = kept.at.and_then(|r| match (kept.on, around.pyr) {
        (Some(s), Some(pyr)) => {
            let at = s.place(around.reshaped(r, shape).size(), pyr);
            Some(around.turned(at, s, pyr).unwrap_or(at))
        }
        _ => around.again(r, shape),
    });
    let first = || {
        // (As much of the screen whatever its shape.)
        let wide = magnet::FIRST * around.k * shape.sqrt();
        match (around.pyr, around.screens.first()) {
            (Some(pyr), _) => around.beside(pyr, wide, shape),
            (None, Some((_, free))) => Rect::from_center_size(free.center(), magnet::size(wide.min(around.widths(*free, shape).1), shape)),
            (None, None) => Rect::from_min_size(pos2(80.0, 80.0), magnet::size(wide, shape)),
        }
    };
    let r = around.clear(there.unwrap_or_else(first));
    Rect::from_min_size(r.min.round(), r.size())
}

/// Where one that filled a screen goes when it's done with that: where it was before. (That screen's been unplugged since: where one opens.)
fn before(around: &Around, was: Rect, shape: f32) -> Rect {
    if around.again(was, shape).is_some() { was } else { opens(around, Kept { at: Some(was), on: None }, shape) }
}

/// (Development builds, for a film of them: `dev_film`.) Each of Pyr's windows that's to be seen by its name there, and where the mouse is while it
/// has hold of one.
#[cfg(debug_assertions)]
pub(crate) fn seen_now() -> (Vec<(String, Rect)>, Option<egui::Pos2>) {
    let (all, hand) = hands::seen_now();
    let name = |who: Who| match who {
        Who::Pyr => "pyr".to_owned(),
        Who::Share(id) => format!("share{id}"),
    };
    (all.into_iter().map(|(who, r)| (name(who), r)).collect(), hand)
}

/// Pyr's slim window's strip is held down: once that's gone as far as a share's picture has to, the hand has the window (hands.rs), and has it
/// till the button's let go of. `false`: moving it is the desktop's to do. (Not while it's only held still, however long: moved after that,
/// it's the hand's all the same.)
pub(crate) fn drag_pyr(ctx: &egui::Context) -> bool {
    drags(ctx, hands::rect(Who::Pyr).is_some(), |at, ppp| hands::take(Who::Pyr, What::Move, at.to_vec2() * ppp, ppp))
}

/// `can`: the hand can move it.
fn drags(ctx: &egui::Context, can: bool, take: impl FnOnce(Pos2, f32) -> bool) -> bool {
    let (since, from, at) = ctx.input(|i| (i.pointer.press_start_time(), i.pointer.press_origin(), i.pointer.latest_pos()));
    let (Some(since), Some(from), Some(at)) = (since.filter(|_| can && ctx.input(|i| i.pointer.primary_down())), from, at) else { return false };
    // (Which press it was that took it: it's taken once.)
    let id = egui::Id::new("pyr-in-hand");
    if ctx.data(|d| d.get_temp::<f64>(id)) == Some(since) || !magnet::taken(from, at, 1.0) {
        return true;
    }
    let took = take(at, ctx.pixels_per_point());
    if took {
        ctx.data_mut(|d| d.insert_temp(id, since));
    }
    took
}

// ---- In every frame of Pyr's own window ----

impl PyrApp {
    /// The shares that are out: whichever's to be is, whichever isn't goes, and where they're put is kept. In every frame of Pyr's own window,
    /// once it's been drawn and nothing's locked: one that isn't shown in a frame of that is gone.
    pub(crate) fn popped_step(&mut self, ctx: &egui::Context) {
        let compact = self.compact.on() || self.compact.aside();
        let settled = self.compact.settled();
        hands::slim(ctx, self.compact.on() && settled);
        if self.compact.on() && settled {
            // The light along Pyr's own edges, where something catches them.
            let over = egui::LayerId::new(egui::Order::Debug, egui::Id::new("popped-light"));
            ctx.layer_painter(over).add(look::light(ctx.viewport_rect(), Who::Pyr, theme::EMBER2()));
        }
        self.popped.lights = hands::lights(Who::Pyr).1;
        if !compact && self.popped.out.is_empty() && self.popped.wish.is_empty() {
            return;
        }
        let asked: Vec<Act> = self.popped.out.iter().flat_map(|o| std::mem::take(&mut o.inside.lock().asks)).collect();
        for a in asked {
            self.apply(a, ctx);
        }
        let (all, popped, on_top, kept) = {
            let st = self.engine.state();
            let set = &st.settings;
            (watched(&st), set.compact_popped, set.popped_on_top && crate::compact::can_stay_on_top(), Kept::of(set))
        };
        let name = |key: VideoKey| all.iter().find(|w| w.0 == key).map(|w| w.1.as_str());
        self.popped.wish.retain(|k, _| name(*k).is_some());
        self.popped.places.retain(|k, _| name(*k).is_some());
        self.popped.came.retain(|k, _| name(*k).is_some());
        if settled {
            for (key, _) in &all {
                self.popped.wish.entry(*key).or_insert(popped);
            }
        }
        let wanted: Vec<VideoKey> = all.iter().map(|w| w.0).filter(|k| compact && self.popped.wish.get(k) == Some(&true)).collect();

        let mut out = std::mem::take(&mut self.popped.out);
        out.retain_mut(|o| {
            let stays = name(o.key).is_some() && self.popped_one(ctx, o, wanted.contains(&o.key), kept);
            if !stays {
                self.popped_gone(o);
            }
            stays
        });
        if settled {
            let going: Vec<(VideoKey, bool)> = out.iter().map(|o| (o.key, matches!(o.stage, Stage::Made(_)) || hands::busy(Who::Share(o.id)))).collect();
            let has: Vec<VideoKey> = wanted.iter().copied().filter(|k| self.engine.video_frame(*k).is_some()).collect();
            if let Some(key) = next_out(&has, &going)
                && let Some(f) = self.engine.video_frame(key)
            {
                out.push(self.pop_out(key, shape(&f), on_top));
                ctx.request_repaint();
            }
        }
        self.keep_popped(ctx, &mut out);
        for o in &out {
            let title = match name(o.key).filter(|_| !self.ui.streamer_mode) {
                Some(name) => format!("{name}'s {}", pyr_engine::desk_window::ASIDE),
                None => format!("Shared {}", pyr_engine::desk_window::ASIDE),
            };
            let inside = o.inside.clone();
            inside.lock().on_top = on_top;
            ctx.show_viewport_deferred(o.view, builder(title, o.first, on_top), move |ctx, _| frame(&inside, ctx));
        }
        self.popped.out = out;
    }

    /// One that's to be out: its window's asked for.
    fn pop_out(&mut self, key: VideoKey, shape: f32, on_top: bool) -> Out {
        self.popped.next += 1;
        let id = self.popped.next;
        let inside = Inside {
            engine: self.engine.clone(),
            key,
            id,
            on: OnScreen::aside(),
            // (How many a second there have been so far goes with it.)
            fps: self.fps.get(&key).copied().unwrap_or((Instant::now(), 0, 0.0)),
            zoom: Zoom::default(),
            pens: Pens::default(),
            look: Look::default(),
            full: None,
            on_top,
            quiet: on_top,
            asks: Vec::new(),
            painted: None,
            unseen: true,
            leaves: false,
            lights: 0,
            talks: false,
            types: false,
            fitted: None,
        };
        Out {
            key,
            id,
            view: ViewportId::from_hash_of(("popped", id)),
            inside: Arc::new(Mutex::new(inside)),
            stage: Stage::Made(Instant::now()),
            to: None,
            first: magnet::size(magnet::FIRST * shape.sqrt(), shape),
            shape,
            straight: !self.popped.places.contains_key(&key),
            rests: None,
            lines: false,
        }
    }

    /// One that's out, a frame on. `false`: it's gone.
    fn popped_one(&mut self, ctx: &egui::Context, o: &mut Out, wanted: bool, kept: Kept) -> bool {
        let Some(picture) = self.engine.video_frame(o.key) else { return false };
        let (who, ppp) = (Who::Share(o.id), ctx.pixels_per_point());
        if !wanted && !matches!(o.stage, Stage::Leaving { .. } | Stage::Back(_)) {
            // (With the full window open there's no place for it to fly to that's its own size.)
            if !matches!(o.stage, Stage::Open(_)) || !self.compact.on() || hands::rect(who).is_none() {
                return false;
            }
            let mut i = o.inside.lock();
            if i.full.take().is_some() {
                hands::full(o.id, false);
            }
            self.fps.insert(o.key, i.fps);
            i.leaves = true;
            o.stage = Stage::Leaving { since: Instant::now(), sent: None };
        }
        match &mut o.stage {
            Stage::Made(since) => {
                let waited = since.elapsed();
                match (hands::window(o.view), o.to) {
                    (Some(window), None) => {
                        // (Its lock's let go of first: Windows tells the window of its new clothes right away.)
                        let quiet = o.inside.lock().quiet;
                        hands::dress(o.id, window, quiet, theme::mix(theme::EMBER(), Color32::BLACK, 0.35));
                        let to = opens(&hands::room(who, ppp), kept, o.shape);
                        // (Off the picture in Pyr's own window. That isn't on show: a little smaller than it's going to be, right there.)
                        let from = self.popped_place(ctx, o).unwrap_or_else(|| smaller(to));
                        hands::put(who, from);
                        o.to = Some(to);
                        ctx.request_repaint_of(o.view);
                    }
                    (Some(_), Some(to)) => {
                        let painted = o.inside.lock().painted;
                        let its = |p: Vec2| hands::rect(who).is_some_and(|r| (r.size() - p).abs().max_elem() < 1.5);
                        if painted.is_some_and(its) || waited > PAINTED {
                            eframe::others::seen(o.view);
                            hands::send(who, to, ppp);
                            self.popped_open(o);
                        }
                    }
                    (None, _) if hands::MOVES => {
                        if waited > MADE {
                            tracing::warn!("a window for a screen share never came; it stays in Pyr's own");
                            self.popped.wish.insert(o.key, false);
                            return false;
                        }
                    }
                    // (The desktop's put it somewhere, and shows it.)
                    (None, _) => {
                        if o.inside.lock().painted.is_some() || waited > PAINTED {
                            self.popped_open(o);
                        }
                    }
                }
                ctx.request_repaint();
            }
            Stage::Open(since) => {
                // (Pyr's own window has no more to do with its picture. Not as it opened: that frame of Pyr's has it still.)
                self.textures.remove(&o.key);
                if since.elapsed().as_secs_f32() < FOLDS + 0.05 {
                    ctx.request_repaint();
                }
                let now = shape(&picture);
                if other(o.shape, now) {
                    o.shape = now;
                    self.popped_reshaped(ctx, o);
                }
                // (What's drawn on it is the engine's, which wakes Pyr's own window: this one's told.)
                let lines = self.engine.each_line(o.key.session, |_, _| {});
                if lines || std::mem::replace(&mut o.lines, lines) || o.inside.lock().pens.asked.is_some() {
                    ctx.request_repaint_of(o.view);
                }
            }
            Stage::Leaving { since, sent } => {
                let (since, sent) = (*since, *sent);
                let waited = sent.unwrap_or(since).elapsed();
                match sent {
                    // (It's there. Its picture's drawn under it now, and only then is it taken away: nothing's seen of that.)
                    Some(_) if waited > LEAVES || !hands::busy(who) => {
                        self.popped.came.insert(o.key, Instant::now());
                        o.stage = Stage::Back(0);
                    }
                    Some(_) => {}
                    None => match self.popped_place(ctx, o) {
                        Some(to) => {
                            hands::send(who, to, ppp);
                            o.stage = Stage::Leaving { since, sent: Some(Instant::now()) };
                        }
                        // (Pyr's own window may only just be coming up for it.)
                        None if waited > if hands::rect(Who::Pyr).is_some() { FINDS } else { LEAVES } => return false,
                        None => {}
                    },
                }
                ctx.request_repaint();
            }
            Stage::Back(frames) => {
                *frames += 1;
                if *frames > 1 {
                    return false;
                }
                ctx.request_repaint();
            }
        }
        true
    }

    /// It's seen now.
    fn popped_open(&mut self, o: &mut Out) {
        o.stage = Stage::Open(Instant::now());
        o.inside.lock().unseen = false;
        if self.ui.pens.pen == Some(o.key) {
            // (The pen goes with it.)
            self.ui.pens.pen = None;
            o.inside.lock().pens.pen = Some(o.key);
        }
    }

    /// The share has another shape now, and so has its window.
    fn popped_reshaped(&self, ctx: &egui::Context, o: &Out) {
        let who = Who::Share(o.id);
        let Some(r) = hands::rect(who) else {
            o.inside.lock().fitted = None;
            return;
        };
        let k = ctx.pixels_per_point();
        let around = hands::room(who, k);
        let mut i = o.inside.lock();
        match i.full {
            Some(was) => i.full = Some(around.reshaped(was, o.shape)),
            None => hands::send(who, around.reshaped(r, o.shape), k),
        }
    }

    /// Where its picture is in Pyr's own window, on the screen (pixels), if it's on show there.
    fn popped_place(&self, ctx: &egui::Context, o: &Out) -> Option<Rect> {
        let (r, pass) = *self.popped.places.get(&o.key)?;
        let pyr = hands::rect(Who::Pyr)?;
        if ctx.cumulative_pass_nr().saturating_sub(pass) > 1 {
            return None;
        }
        Some(placed(pyr, r, o.shape, ctx.pixels_per_point()))
    }

    /// It's gone: over, not watched any more, or back in Pyr.
    fn popped_gone(&mut self, o: &Out) {
        let mut i = o.inside.lock();
        if i.full.take().is_some() {
            hands::full(o.id, false);
        }
        self.fps.insert(o.key, i.fps);
        self.engine.set_typing_aside(o.id, false);
        hands::gone(o.id);
    }

    /// Nothing of Pyr's own window but that it's putting an update in is drawn from now on, and their windows are gone with that. (If it doesn't go in
    /// after all, they're made anew: what's wished stays.)
    pub(crate) fn popped_close(&mut self) {
        for o in std::mem::take(&mut self.popped.out) {
            self.popped_gone(&o);
        }
    }

    /// One's come to rest somewhere: that's where the next one opens.
    fn keep_popped(&mut self, ctx: &egui::Context, out: &mut [Out]) {
        let rested = hands::rested();
        if std::mem::replace(&mut self.popped.rested, rested) == rested {
            return;
        }
        let mut last = None;
        for o in out.iter_mut().filter(|o| matches!(o.stage, Stage::Open(_))) {
            let who = Who::Share(o.id);
            ctx.request_repaint_of(o.view);
            if hands::busy(who) || o.inside.lock().full.is_some() {
                continue;
            }
            if let Some(r) = hands::rect(who).filter(|r| o.rests != Some(*r)) {
                o.rests = Some(r);
                last = Some(Kept { at: Some(r), on: hands::stuck(o.id) });
            }
        }
        if let Some(kept) = last {
            let mut set = self.engine.state().settings.clone();
            if Kept::of(&set) != kept {
                kept.keep(&mut set);
                self.engine.update_settings(set);
            }
        }
    }

    /// What one of them's to have done that was asked to be painted again: its video's new picture put on it, and that's all.
    pub(crate) fn popped_again(&mut self, ctx: &egui::Context, window: ViewportId) -> Again {
        let Some(o) = self.popped.out.iter().find(|o| o.view == window) else { return Again::Rest };
        let picture = self.engine.video_frame(o.key);
        let mut i = o.inside.lock();
        let lights = hands::lights(Who::Share(o.id)).1;
        let lit = std::mem::replace(&mut i.lights, lights) != lights;
        let does = again(picture.as_ref().map(|f| ((f.width, f.height), f.generation)), (i.on.size, i.on.generation), lit);
        match &picture {
            // (Over, or another size: that's for Pyr's own window to see to.)
            None => ctx.request_repaint_of(ViewportId::ROOT),
            Some(_) if does == Again::LayOut => ctx.request_repaint_of(ViewportId::ROOT),
            Some(f) => i.puts(f),
        }
        does
    }
}

/// What's to be done for a window that has the picture `on` (how big, which) with `there` to show: nothing, a picture put on it, or all of it.
fn again(there: Option<((u32, u32), u64)>, on: ((u32, u32), u64), lit: bool) -> Again {
    match there {
        None => Again::Rest,
        Some((size, _)) if size != on.0 => Again::LayOut,
        Some((_, n)) if n != on.1 || lit => Again::Paint,
        Some(_) => Again::Rest,
    }
}

/// The picture of a share of that shape, in `r` of a window that's at `pyr`, on the screen (pixels).
fn placed(pyr: Rect, r: Rect, shape: f32, ppp: f32) -> Rect {
    let (r, _) = crate::stage::fit(r, vec2(shape, 1.0), false);
    Rect::from_min_size((pyr.min + r.min.to_vec2() * ppp).round(), (r.size() * ppp).round())
}

/// A little smaller, round its middle.
fn smaller(r: Rect) -> Rect {
    let s = (r.size() * 0.9).round();
    Rect::from_min_size((r.center() - s / 2.0).round(), s)
}

fn builder(title: String, first: Vec2, on_top: bool) -> ViewportBuilder {
    let level = if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    // (Not on the taskbar: it's Pyr's, which is there. And the keyboard stays where it is.)
    let b = ViewportBuilder::default().with_title(title).with_app_id(pyr_proto::APP_ID).with_inner_size(first).with_decorations(false).with_taskbar(false);
    let b = b.with_active(false).with_drag_and_drop(false).with_window_level(level);
    // (On Windows the magnet has the least there is, in pixels, and one starts as small as the picture in Pyr's own window.)
    if hands::MOVES { b } else { b.with_min_inner_size(magnet::LEAST) }
}

// ---- Its window ----

/// It's laid out.
fn frame(inside: &Mutex<Inside>, ctx: &egui::Context) {
    crate::watchdog::step("drawing a share that's out");
    inside.lock().lay_out(ctx);
    crate::watchdog::step("painting or idle");
}

impl Inside {
    /// The newest picture on its texture, if it isn't there yet.
    fn puts(&mut self, f: &SharedFrame) {
        if self.on.put(f) {
            #[cfg(debug_assertions)]
            crate::dev_times::picture(&format!("share{}", self.id));
            crate::app::count(&mut self.fps);
        }
    }

    fn lay_out(&mut self, ctx: &egui::Context) {
        #[cfg(debug_assertions)]
        crate::dev_film::window(ctx, &format!("share{}", self.id));
        let engine = self.engine.clone();
        let area = ctx.viewport_rect();
        // (A tip's no wider than the window it's in. The style's Pyr's own window's too: as it was, after.)
        let tips = ctx.style().spacing.tooltip_width;
        ctx.style_mut(|s| s.spacing.tooltip_width = (area.width() - 28.0).clamp(120.0, 340.0));
        let picture = engine.video_frame(self.key);
        if let Some(f) = &picture {
            self.puts(f);
        }
        self.lights = hands::lights(Who::Share(self.id)).1;
        let size = picture.map(|f| vec2(f.width as f32, f.height as f32));
        let mut acts = Vec::new();
        {
            let st = engine.state();
            let black = egui::Frame::new().fill(Color32::BLACK);
            egui::CentralPanel::default().frame(black).show(ctx, |ui| self.show(ui, &st, size, &mut acts));
        }
        ctx.style_mut(|s| s.spacing.tooltip_width = tips);
        // (Only now that the state's let go, as in Pyr's own window. What's drawn goes at once; the rest is Pyr's own to do.)
        self.asks.extend(acts.into_iter().filter_map(|a| crate::app::to_engine(&engine, a)));
        if ctx.input(|i| i.viewport().close_requested()) {
            self.asks.push(self.stop());
        }
        let pressed = |i: &egui::InputState| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. } | egui::Event::PointerButton { pressed: true, .. }));
        if ctx.input(pressed) && engine.is_afk() {
            engine.heard_in_window();
        }
        #[cfg(target_os = "linux")]
        self.hears_the_key(ctx, &engine);
        // (A shortcut that's a key on its own only types here, as it does in Pyr's own boxes.)
        let types = ctx.wants_keyboard_input() && ctx.input(|i| i.viewport().focused == Some(true));
        if std::mem::replace(&mut self.types, types) != types {
            engine.set_typing_aside(self.id, types);
        }
        if !hands::MOVES {
            self.fits(ctx, area.size(), size);
        }
        self.painted = Some(area.size() * ctx.pixels_per_point());
        if self.unseen || !self.asks.is_empty() || size.is_none() {
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    fn stop(&self) -> Act {
        Act::Watch { session: self.key.session, track: self.key.track, on: false }
    }

    /// Push to talk's key, held down in this window: on Wayland nobody else sees it there (as in Pyr's own, see `app`).
    #[cfg(target_os = "linux")]
    fn hears_the_key(&mut self, ctx: &egui::Context, engine: &Engine) {
        let key = {
            let st = engine.state();
            (st.settings.input_mode == pyr_engine::config::InputMode::PushToTalk).then(|| st.settings.ptt_key.clone())
        };
        let focused = ctx.input(|i| i.viewport().focused == Some(true));
        let talks = focused && key.is_some_and(|k| ctx.input(|i| crate::app::ptt_held_here(i, &k)));
        if std::mem::replace(&mut self.talks, talks) != talks {
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    /// Where the desktop makes it bigger and smaller, any shape goes: once it's been let go of, it's in the share's again (asked for once: in a
    /// tile it's as big as that is).
    fn fits(&mut self, ctx: &egui::Context, now: Vec2, size: Option<Vec2>) {
        let Some(size) = size.filter(|_| self.full.is_none()) else { return };
        let (was, since, asked) = self.fitted.unwrap_or((Vec2::ZERO, Instant::now(), false));
        if (was - now).abs().max_elem() > 0.5 {
            self.fitted = Some((now, Instant::now(), false));
            ctx.request_repaint_after(Duration::from_millis(350));
            return;
        }
        if asked || since.elapsed() < Duration::from_millis(300) || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.fitted = Some((now, since, true));
        let shape = size.x / size.y.max(1.0);
        if other(now.x / now.y.max(1.0), shape) {
            let wide = (now.x * now.y * shape).sqrt().max(magnet::LEAST.x);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(magnet::size(wide, shape)));
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, st: &AppState, size: Option<Vec2>, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();
        let Some(size) = size else { return };
        let its = st.call.as_ref().and_then(|c| {
            let s = st.server(&c.server_key)?;
            let p = s.voice_in(c.channel_id).into_iter().find(|p| p.session == self.key.session)?;
            Some(crate::stage::screen_tile(st, s, c, p))
        });
        let (who, full) = (Who::Share(self.id), self.full.is_some());
        // (As it was before this frame: a menu that's open has Escape first.)
        let menu = egui::Popup::is_any_open(&ctx);
        let over = ui.rect_contains_pointer(area);
        let resp = ui.interact(area, ui.id().with("picture"), Sense::click_and_drag());

        // The picture. (The window's its shape to the nearest pixel: it's all of it then, with no dark line along an edge.)
        let (whole, _) = crate::stage::fit(area, size, false);
        let whole = if (whole.size() - area.size()).abs().max_elem() < 2.0 { area } else { whole };
        let pen = self.pens.pen == Some(self.key);
        let img = self.zoom.turn(ui, &resp, area, whole, over, pen);
        let (r, uv) = crate::zoom::shown(area, img);
        ui.painter().image(self.on.texture.id(), r, uv, Color32::WHITE);
        // (All of it's to be seen: it's made just that small, and every letter's as sharp as it can be.)
        self.on.small = crate::stage::same_size(img, whole).then(|| crate::stage::on_pixels(whole, ctx.pixels_per_point()).1);
        self.on.drawn();
        let Some(t) = its else { return };

        // What's over it.
        let busy = hands::busy(who) || self.leaves;
        let a = self.look.shows(&ctx, pen, busy || self.pens.down.is_some());
        if a > 0.0 {
            // (Its numbers go on.)
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.look.shades(ui, area, a);
        let small = crate::draw::too_small(area) && !full;
        let pens = t.draw_feature && (t.draw == MayDraw::Ask || t.draw == MayDraw::Yes && !small);
        let at = look::places(area, t.has_sound, pens);
        let drawing = {
            let ink = ShareInk { key: self.key, img, area, may: t.draw, feature: t.draw_feature, mine: false, pointer: a > 0.5, full, button: Some(at.pen) };
            crate::draw::share_ink(&mut self.pens, &self.engine, ui, &ctx, st, ink, acts)
        };
        let zooms = crate::zoom::Place { area, whole, picture: self.on.texture.id(), right: at.zoom, size: 30.0, below: 8.0, down: 52.0, over: a > 0.5, pen: drawing };
        let id = ui.id().with("zoom");
        self.zoom.controls(ui, id, zooms);
        let going = {
            let whose = |session: u32| crate::stage::whose(st, session);
            let q = crate::share_note::said(&t.name, size.y as u32, self.fps.2, self.engine.video_note(self.key).as_ref(), area.width() >= 640.0, whose);
            Some((q.label, q.held, q.more))
        };
        // (While a drag does something else to the picture, it's moved by its name.)
        let by_name = !full && (drawing || self.zoom.on());
        let says = Says {
            name: &t.name,
            going,
            viewers: &t.viewers,
            sound: t.has_sound.then_some(t.stream_volume),
            on_top: crate::compact::can_stay_on_top().then_some(self.on_top),
            full,
            pens,
            by_name,
        };
        let did = self.look.over(ui, area, &says, a);

        // What the hand does with it.
        let handle = ui.id().with(look::BY_NAME);
        let grip = self.hand(ui, &resp, area, size.x / size.y.max(1.0), !drawing && !self.zoom.on(), by_name.then_some(handle));
        self.look.handle(ui, area, grip);
        ui.painter().add(look::light(area, who, theme::EMBER2()));

        let now = ui.input(|i| i.time);
        let mut fills = false;
        match did {
            Some(Did::OnTop(on)) => acts.push(Act::PoppedOnTop(on)),
            Some(Did::Back) => acts.push(Act::Popped { key: self.key, on: false }),
            Some(Did::Full) => fills = true,
            Some(Did::Stop) => acts.push(self.stop()),
            Some(Did::Volume(volume, save)) => acts.push(Act::PersonVolume { uid: t.user_id.clone(), volume, stream: true, save }),
            None => {}
        }
        fills |= resp.double_clicked() && !drawing && !self.look.taken && self.look.moved.is_none_or(|t| now - t > JUST_MOVED);
        fills |= self.menu(&resp, acts);
        if !menu && crate::esc::pressed(&ctx) {
            if full { fills = true } else { acts.push(self.stop()) }
        }
        if fills {
            self.fill(&ctx, !full);
        }
        // (With the pen in hand it takes the keyboard, for words and the pen's own keys.)
        let quiet = self.on_top && self.pens.pen.is_none();
        if std::mem::replace(&mut self.quiet, quiet) != quiet {
            hands::hold(self.id, quiet);
        }
    }

    /// Taken by the picture (`moves`) or by its name (`handle`) it's moved, and by an edge it's made bigger or smaller. The edge that's to be
    /// lit.
    fn hand(&mut self, ui: &egui::Ui, resp: &egui::Response, area: Rect, shape: f32, moves: bool, handle: Option<egui::Id>) -> Option<Grip> {
        let ctx = ui.ctx();
        let (pressed, down, at, now) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.latest_pos(), i.time));
        // (Whose the pointer is, were it pressed now: one of the buttons', or the picture's.)
        let (click, drag) = ctx.viewport(|v| (v.hits.click.as_ref().map(|w| w.id), v.hits.drag.as_ref().map(|w| w.id)));
        let edge = at.filter(|_| self.full.is_none()).and_then(|p| Grip::at(p, area, look::GRIP, look::CORNER));
        if pressed {
            (self.look.taken, self.look.press) = (false, None);
            match (edge, at) {
                (Some(g), Some(p)) => {
                    self.look.pulled = Some(g);
                    self.take(ctx, What::Size(g, shape), p);
                }
                (None, Some(p)) if self.full.is_none() => {
                    let by_name = handle.is_some() && drag == handle;
                    self.look.press = Some(p).filter(|_| by_name || moves && click == Some(resp.id));
                }
                _ => {}
            }
        }
        if !down {
            (self.look.press, self.look.pulled) = (None, None);
        }
        if let (Some(from), Some(p)) = (self.look.press, at)
            && magnet::taken(from, p, 1.0)
        {
            self.look.press = None;
            self.take(ctx, What::Move, p);
        }
        if self.look.taken && down {
            self.look.moved = Some(now);
        }
        let grip = self.look.pulled.or(edge.filter(|_| !down));
        if let Some(g) = grip {
            ctx.set_cursor_icon(g.cursor());
        } else if self.look.taken && down {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        grip
    }

    fn take(&mut self, ctx: &egui::Context, what: What, at: Pos2) {
        self.look.taken = true;
        let ppp = ctx.pixels_per_point();
        if !hands::take(Who::Share(self.id), what, at.to_vec2() * ppp, ppp) {
            ctx.send_viewport_cmd(match what {
                What::Size(g, _) => ViewportCommand::BeginResize(g.way()),
                _ => ViewportCommand::StartDrag,
            });
        }
        ctx.request_repaint();
    }

    /// Over all of the screen it's on, or as it was before.
    fn fill(&mut self, ctx: &egui::Context, on: bool) {
        let who = Who::Share(self.id);
        self.look.moved = Some(ctx.input(|i| i.time));
        ctx.request_repaint();
        if !hands::MOVES {
            self.full = on.then_some(Rect::ZERO);
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
            return;
        }
        let k = ctx.pixels_per_point();
        if on {
            let Some(now) = hands::rect(who) else { return };
            let Some((all, _)) = hands::room(who, k).screen(now) else { return };
            self.full = Some(now);
            hands::full(self.id, true);
            hands::send(who, all, k);
        } else if let Some(was) = self.full.take() {
            let (w, h) = self.on.size;
            let shape = if w > 0 && h > 0 { w as f32 / h as f32 } else { was.aspect_ratio() };
            hands::send(who, before(&hands::room(who, k), was, shape), k);
            hands::full(self.id, false);
        }
    }

    /// The right button's: what its buttons do, in words. (There's no room for it in the smallest.) Whether it's to fill the screen, or not
    /// any more.
    fn menu(&mut self, resp: &egui::Response, acts: &mut Vec<Act>) -> bool {
        let mut fills = false;
        if resp.rect.height() < 168.0 {
            return false;
        }
        let (full, on_top) = (self.full.is_some(), self.on_top);
        egui::Popup::context_menu(resp).show(|ui| {
            crate::menu::style(ui);
            let all = if full { crate::menu::item_keys(ui, |p, r, c| crate::icons::fullscreen(p, r, c, true), "Exit full screen", "Esc") } else { crate::menu::item(ui, |p, r, c| crate::icons::fullscreen(p, r, c, false), "Full screen") };
            if all.clicked() {
                fills = true;
                ui.close();
            }
            if crate::menu::item(ui, crate::icons::pop_in, "Back into Pyr").clicked() {
                acts.push(Act::Popped { key: self.key, on: false });
                ui.close();
            }
            if !full && crate::compact::can_stay_on_top() && crate::menu::check_item(ui, |p, r, c| crate::icons::pin(p, r, c, false), on_top, "Keep on top", false).clicked() {
                acts.push(Act::PoppedOnTop(!on_top));
                ui.close();
            }
            ui.separator();
            let stop = if full { crate::menu::item(ui, crate::icons::stop, "Stop watching") } else { crate::menu::item_keys(ui, crate::icons::stop, "Stop watching", "Esc") };
            if stop.clicked() {
                acts.push(self.stop());
                ui.close();
            }
        });
        fills
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    /// His two screens, a bar at the foot of the first, and Pyr's slim window near its left edge.
    fn around(pyr: Option<Rect>) -> Around {
        let screens = vec![(r(0.0, 0.0, 3840.0, 2160.0), r(0.0, 0.0, 3840.0, 2088.0)), (r(3840.0, 0.0, 1920.0, 1080.0), r(3840.0, 0.0, 1920.0, 1080.0))];
        Around { screens, pyr, shares: Vec::new(), k: 1.5 }
    }

    /// A window's painted again when it has a new picture or its lights have changed, laid out when that's another size, and left alone else.
    #[test]
    fn its_only_painted_for_something_new() {
        let on = ((1920, 1080), 7);
        assert_eq!(again(Some(on), on, false), Again::Rest);
        assert_eq!(again(Some(((1920, 1080), 8)), on, false), Again::Paint);
        assert_eq!(again(Some(on), on, true), Again::Paint);
        assert_eq!(again(Some(((1280, 720), 8)), on, false), Again::LayOut);
        assert_eq!(again(None, on, true), Again::Rest);
    }

    /// The first time it's beside Pyr's window, all of it on the screen, in the share's shape and as big whatever that is; and there's a place
    /// for it with Pyr's window hidden, and with no screen to be told of.
    #[test]
    fn it_opens_beside_pyr_the_first_time() {
        let pyr = r(200.0, 300.0, 480.0, 1100.0);
        for (w, h) in [(1920.0, 1080.0), (3440.0, 1440.0), (1080.0, 1920.0), (1000.0, 1000.0)] {
            let shape: f32 = w / h;
            let to = opens(&around(Some(pyr)), Kept::default(), shape);
            assert_eq!((to.min.x, to.min.y), (680.0, 300.0), "{shape}");
            assert!((to.aspect_ratio() - shape).abs() < 0.005 && (to.area().sqrt() - 720.0).abs() < 2.0, "{to:?}");
        }
        let alone = opens(&around(None), Kept::default(), 16.0 / 9.0);
        assert!(r(0.0, 0.0, 3840.0, 2088.0).contains_rect(alone), "{alone:?}");
        assert!(opens(&Around { k: 1.0, ..Default::default() }, Kept::default(), 1.5).is_positive());
    }

    /// After that it's where it was left: on the screen, or on the side of Pyr's window it was stuck to, wherever that is by now. A share of
    /// another shape has as much room as the last.
    #[test]
    fn it_opens_where_the_last_one_was() {
        let at = r(1200.0, 700.0, 960.0, 540.0);
        let kept = Kept { at: Some(at), on: None };
        assert_eq!(opens(&around(None), kept, 16.0 / 9.0), at);
        let tall = opens(&around(None), kept, 9.0 / 16.0);
        assert!((tall.area().sqrt() - at.area().sqrt()).abs() < 2.0 && (tall.aspect_ratio() - 9.0 / 16.0).abs() < 0.005, "{tall:?}");
        // Stuck to Pyr's right side, 40 pixels down from its top.
        let on = Some(Stuck { side: Side::Right, along: 40.0, from_end: false });
        let pyr = r(500.0, 100.0, 480.0, 1100.0);
        assert_eq!(opens(&around(Some(pyr)), Kept { on, ..kept }, 16.0 / 9.0), r(980.0, 140.0, 960.0, 540.0));
        // No room there now: it's on the other side.
        let pyr = r(3300.0, 100.0, 480.0, 1100.0);
        let to = opens(&around(Some(pyr)), Kept { on, ..kept }, 16.0 / 9.0);
        assert_eq!((to.max.x, to.min.y), (3300.0, 140.0));
        // The screen it was on is gone: beside Pyr's.
        let gone = Kept { at: Some(r(9000.0, 100.0, 960.0, 540.0)), on: None };
        assert_eq!(opens(&around(Some(r(200.0, 300.0, 480.0, 1100.0))), gone, 16.0 / 9.0).min, pos2(680.0, 300.0));
        // One's out there already: it isn't on that.
        let mut busy = around(None);
        busy.shares.push(at);
        assert!(!opens(&busy, kept, 16.0 / 9.0).shrink(1.0).intersects(at));
    }

    /// Where it was is in the settings in whole pixels, and comes back out of them; what makes no sense there is as if it weren't.
    #[test]
    fn its_place_is_kept() {
        for on in [None, Some(Stuck { side: Side::Left, along: -12.0, from_end: true }), Some(Stuck { side: Side::Bottom, along: 300.0, from_end: false })] {
            let kept = Kept { at: Some(r(-1900.0, 40.0, 800.0, 450.0)), on };
            let mut set = Settings::default();
            assert_eq!(Kept::of(&set), Kept::default());
            kept.keep(&mut set);
            assert_eq!(Kept::of(&set), kept);
        }
        let odd = Settings { popped_at: Some([10, 10, 0, -4]), popped_on: Some([9, 0, 0]), ..Default::default() };
        assert_eq!(Kept::of(&odd), Kept::default());
        // They stay over the other windows till I say otherwise, and only come out by themselves once I've had one out.
        assert!(Settings::default().popped_on_top && !Settings::default().compact_popped);
    }

    /// It's lifted off right where its picture is in Pyr's own window, bars beside it left out.
    #[test]
    fn its_lifted_off_its_picture() {
        let pyr = r(-1500.0, 90.0, 450.0, 1000.0);
        let tile = r(20.0, 200.0, 240.0, 135.0);
        assert_eq!(placed(pyr, tile, 16.0 / 9.0, 1.5), r(-1470.0, 390.0, 360.0, 203.0));
        let tall = placed(pyr, tile, 0.5, 1.5);
        assert!((tall.height() - 203.0).abs() <= 1.0 && (tall.aspect_ratio() - 0.5).abs() < 0.01 && (tall.center().x - (-1500.0 + 140.0 * 1.5)).abs() <= 1.0, "{tall:?}");
    }

    /// In Pyr's own window there's its picture till its own is there, then a line that it folds up into, then an empty place that unfolds for it
    /// to fly to, and its picture again under it. One that goes straight out is only ever that line.
    #[test]
    fn whats_there_of_it_in_pyr() {
        let now = Instant::now();
        let long_ago = now.checked_sub(Duration::from_secs(5)).unwrap_or(now);
        let done = |t: There| matches!(t, There::Line { left, open: true } if left == 0.0);
        assert_eq!(There::of(None, false), There::Picture);
        assert_eq!(There::of(Some(Stage::Made(now)), false), There::Picture);
        assert!(matches!(There::of(Some(Stage::Open(now)), false), There::Line { left, open: true } if left > 0.7));
        assert!(done(There::of(Some(Stage::Open(long_ago)), false)));
        assert!(matches!(There::of(Some(Stage::Leaving { since: now, sent: None }), false), There::Place(a) if a < 0.3));
        assert_eq!(There::of(Some(Stage::Leaving { since: long_ago, sent: Some(now) }), true), There::Place(1.0));
        assert_eq!(There::of(Some(Stage::Back(0)), true), There::Picture);
        // Straight out: no picture that's there for a moment and folds up again.
        for stage in [None, Some(Stage::Made(now))] {
            assert_eq!(There::of(stage, true), There::Line { left: 0.0, open: false });
        }
        assert!(done(There::of(Some(Stage::Open(now)), true)));
        // Which it does if it's to be out and its picture never was in Pyr's window: from the first frame on, if that's how the last one was.
        let key = VideoKey { session: 3, track: track::SCREEN };
        let mut p = Popped::default();
        assert_eq!((p.there(key, false), p.there(key, true)), (There::Picture, There::of(None, true)));
        p.wishes(key, true);
        assert_eq!(p.there(key, false), There::of(None, true));
        p.places.insert(key, (r(0.0, 0.0, 9.0, 9.0), 1));
        assert_eq!(p.there(key, false), There::Picture, "it's lifted off from there");
        p.wishes(key, false);
        assert_eq!(p.there(key, true), There::Picture);
    }

    /// Its room in Pyr's own window folds up quickly and is gone.
    #[test]
    fn its_room_folds_up() {
        assert_eq!((left(0.0), left(FOLDS), left(9.0)), (1.0, 0.0, 0.0));
        assert!(left(FOLDS * 0.5) < 0.2);
    }

    /// Two that are to go out together go one after the other: the second only once the first is where it goes, and so it comes to rest clear of
    /// that. (They landed on the same spot.)
    #[test]
    fn one_goes_out_after_the_other() {
        let key = |session| VideoKey { session, track: track::SCREEN };
        let (a, b) = (key(3), key(4));
        assert_eq!(next_out(&[a, b], &[]), Some(a));
        assert_eq!(next_out(&[a, b], &[(a, true)]), None, "it's on its way");
        assert_eq!(next_out(&[a, b], &[(a, false)]), Some(b));
        assert_eq!(next_out(&[a, b], &[(a, false), (b, true)]), None);
        assert_eq!(next_out(&[a, b], &[(b, false), (a, false)]), None);
        assert_eq!(next_out(&[], &[]), None);
        // Wherever the last one was left, and with nothing of that known.
        for kept in [Kept::default(), Kept { at: Some(r(900.0, 500.0, 960.0, 540.0)), on: None }] {
            let mut there = around(Some(r(200.0, 300.0, 480.0, 1100.0)));
            let first = opens(&there, kept, 16.0 / 9.0);
            there.shares.push(first);
            let second = opens(&there, kept, 16.0 / 9.0);
            assert!(!second.shrink(1.0).intersects(first), "{first:?} {second:?}");
        }
    }

    /// Out of full screen it's where it was, to the pixel; and with that screen unplugged meanwhile, on one that's there.
    #[test]
    fn out_of_full_screen_it_can_be_seen() {
        let on = |a: &Around, at: Rect| a.screens.iter().any(|s| s.1.contains_rect(at));
        let both = around(None);
        for was in [r(4100.0, 200.0, 960.0, 540.0), r(-300.0, 1700.0, 961.0, 541.0)] {
            assert_eq!(before(&both, was, 16.0 / 9.0), was);
        }
        let mut one = around(Some(r(200.0, 300.0, 480.0, 1100.0)));
        one.screens.truncate(1);
        let to = before(&one, r(4100.0, 200.0, 960.0, 540.0), 16.0 / 9.0);
        assert!(on(&one, to), "{to:?}");
    }

    /// The slim window's strip pressed and held still for as long as anybody likes, and then dragged: it's the hand's, magnet and all, and
    /// never the desktop's own dragging. And where the hand can't, that has it at once.
    #[test]
    fn held_still_its_still_the_hands() {
        let press = |down| egui::Event::PointerButton { pos: pos2(60.0, 12.0), button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
        for can in [true, false] {
            let ctx = egui::Context::default();
            let took = std::cell::Cell::new(0);
            let mut desktops = 0;
            let mut frame = |time: f64, events: Vec<egui::Event>| {
                let input = egui::RawInput { time: Some(time), events, screen_rect: Some(r(0.0, 0.0, 340.0, 600.0)), ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        // (As in titlebar.rs.)
                        let drag = ui.interact(r(0.0, 0.0, 300.0, 28.0), ui.id().with("drag"), Sense::click_and_drag());
                        let mine = drag.is_pointer_button_down_on()
                            && drags(ctx, can, |_, _| {
                                took.set(took.get() + 1);
                                true
                            });
                        desktops += usize::from(!mine && drag.drag_started_by(egui::PointerButton::Primary));
                    });
                });
            };
            frame(0.0, vec![egui::Event::PointerMoved(pos2(60.0, 12.0))]);
            frame(0.1, vec![press(true)]);
            // (Longer than any click is.)
            for i in 1..80 {
                frame(0.1 + i as f64 * 0.1, Vec::new());
            }
            for i in 1..30 {
                frame(9.0 + i as f64 * 0.016, vec![egui::Event::PointerMoved(pos2(60.0 + i as f32 * 3.0, 12.0 + i as f32))]);
            }
            frame(10.0, vec![press(false)]);
            assert_eq!((took.get(), desktops), if can { (1, 0) } else { (0, 1) }, "{can}");
        }
    }

    /// The same picture smaller isn't another shape; one that's turned is.
    #[test]
    fn a_smaller_one_is_the_same_shape() {
        assert!(!other(1920.0 / 1080.0, 1280.0 / 720.0) && !other(1920.0 / 1080.0, 854.0 / 480.0) && !other(3440.0 / 1440.0, 1720.0 / 720.0));
        assert!(other(16.0 / 9.0, 16.0 / 10.0) && other(16.0 / 9.0, 9.0 / 16.0));
    }
}
