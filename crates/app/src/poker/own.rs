//! Somebody of the casino's own, made in its control room (0.18.1). Blue, Dec 30, 2026: "allow me to delete characters that can be played with deleted from added in the the CMS menu".
//!
//! A picture of them (picked, or dropped here), a ring round their face, a name and a story, and they're in: to be played as, at the tables, in the album, for everybody who's here. They stand on the left as
//! they would on a page of their own; on the right is how a seat shows them, as it's written and as the ring's moved. What becomes of the picture is `cutout`'s; from the button on it's the server's
//! (`CmsReq::Own`), and they're somebody like everybody else (`pyr_poker::roster::Own`).
//!
//! What's been begun is kept (`CmsUi::drafts`), whatever else is opened meanwhile, till they're in or it's thrown away.

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, ColorImage, CornerRadius, Order, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use image::RgbaImage;
use pyr_engine::Engine;
use pyr_engine::files::Kept;
use pyr_engine::state::ServerView;
use pyr_poker::avatars::SETS;
use pyr_poker::roster::{NO_LINE, NO_STORY, OWN_FACT, OWN_LINE, OWN_NAME, OWN_STORY, Own};

use super::cast::{self, WIDE};
use super::cutout::{self, Cutout, Ground};
use crate::app::PyrApp;
use crate::casino::lobby::fitted;
use crate::casino::{col, look};
use crate::theme;

/// Somebody who's being made here, or made anew.
pub struct Making {
    /// All that's written of them. (Their face is `face` till they go.)
    who: Own,
    /// As they are here now, for somebody who's being changed.
    was: Option<Own>,
    made: Option<Made>,
    /// A thread's at their picture.
    at_it: Option<mpsc::Receiver<Result<Made, String>>>,
    /// Where it was clicked for more of it to go, as shares of the picture they're cut out of.
    spots: Vec<[f32; 2]>,
    clearing: bool,
    /// Where their face is in the figure (`Own::at`).
    face: [f32; 4],
    /// Their picture's another than the server has.
    anew: bool,
    /// One's been chosen that a thread's still at.
    chosen: bool,
    /// The one they have here couldn't be read: it isn't tried again on this card.
    unread: bool,
    /// How a seat shows them: of which face, how big and of which picture that is.
    seat: Option<([f32; 4], u32, u32, TextureHandle)>,
    sent: Option<Sent>,
    /// What's wrong, said over the buttons.
    wrong: Option<String>,
    /// "Cancel" was pressed with something to lose: the next press is meant.
    throwing: Option<Instant>,
}

/// Somebody cut out of a picture, as they're shown.
struct Made {
    /// What they're cut out of.
    from: Arc<RgbaImage>,
    cut: Arc<Cutout>,
    /// Small, for a seat.
    small: RgbaImage,
    /// As high as the card shows them: to be given to the graphics card, and there.
    shown: Option<ColorImage>,
    tex: Option<TextureHandle>,
    /// The how manyeth of these it is.
    n: u32,
}

/// How far they've come on their way to the server.
enum Sent {
    /// Their picture's still being cut out: they go as soon as it is.
    Waits,
    /// Their picture's being made small.
    Packing(mpsc::Receiver<Result<Vec<u8>, String>>),
    /// The server's been asked, and that's the number it was asked under.
    Asked(u64),
}

enum Source {
    /// A file as it was picked.
    File(Vec<u8>),
    /// One that was dropped here: it's read on the thread as well.
    Dropped(PathBuf),
    /// The picture somebody here has.
    Theirs(Kept),
    /// The same one, with something more to go.
    Same(Arc<RgbaImage>),
}

/// So high is a copy of them that a seat's made out of, over and over as the ring's moved.
const SMALL: u32 = 480;
/// The least and the most a ring's across, as a share of the figure.
const LEAST: f32 = 0.05;
const MOST: f32 = 2.4;
/// How long "Cancel" waits for the second press.
const MEANT: Duration = Duration::from_secs(4);
/// The biggest file there is a picture of somebody in, in bytes. (Not a film that was dropped here by mistake: all of it would be read first.)
const FILE: u64 = 150 << 20;

/// Works on a picture on a thread of its own; `high`: how many pixels high they're shown.
fn work(from: Source, spots: Vec<[f32; 2]>, face: [f32; 4], high: u32, ctx: &egui::Context) -> mpsc::Receiver<Result<Made, String>> {
    let (tell, told) = mpsc::channel();
    let ctx = ctx.clone();
    let work = move || {
        let made = made_of(from, &spots, face, high);
        let _ = tell.send(made);
        ctx.request_repaint();
    };
    // (No thread to be had: it's heard as one that ended without a word.)
    let _ = std::thread::Builder::new().name("pyr-cutout".into()).spawn(work);
    told
}

fn made_of(from: Source, spots: &[[f32; 2]], face: [f32; 4], high: u32) -> Result<Made, String> {
    let unread = "Pyr can't read that one. A PNG, JPEG, GIF or WebP picture works.";
    let of_a_file = |bytes: &[u8]| {
        let img = crate::images::upright(bytes).map_err(|_| unread.to_string())?;
        let img = cutout::to_work_on(img.into_rgba8());
        let cut = cutout::cut_out(img.clone(), spots);
        Ok::<_, String>((Arc::new(img), cut))
    };
    let (from, cut) = match from {
        Source::File(bytes) => of_a_file(&bytes)?,
        Source::Dropped(at) => {
            if std::fs::metadata(&at).map_err(|_| unread)?.len() > FILE {
                return Err("That file's too big for a picture of somebody. A PNG, JPEG, GIF or WebP picture works.".into());
            }
            of_a_file(&std::fs::read(&at).map_err(|_| unread)?)?
        }
        Source::Theirs(file) => {
            let bytes = file.bytes().ok_or("Their picture can't be read just now. Pick a new one, or try again in a moment.")?;
            let img = cutout::unpacked(&bytes)?;
            let whole = Cutout { img: img.clone(), ground: Ground::Clear, face, part: [0.0, 0.0, 1.0, 1.0] };
            (Arc::new(img), whole)
        }
        Source::Same(img) => {
            let cut = cutout::cut_out((*img).clone(), spots);
            (img, cut)
        }
    };
    let small = cutout::smaller(cut.img.clone(), SMALL, 2 * SMALL);
    let shown = cast::down_to(cut.img.clone(), 1.0, high.clamp(64, cut.img.height().max(64)));
    Ok(Made { from, cut: Arc::new(cut), small, shown: Some(shown), tex: None, n: 0 })
}

/// Where somebody's face is once another part of the same picture is cut out (`was` and `now`: `Cutout::part`).
fn moved(face: [f32; 4], was: [f32; 4], now: [f32; 4]) -> [f32; 4] {
    within([(was[0] + face[0] * was[2] - now[0]) / now[2], (was[1] + face[1] * was[3] - now[1]) / now[3], face[2] * was[3] / now[3], face[3]])
}

fn within(f: [f32; 4]) -> [f32; 4] {
    [f[0].clamp(0.0, 1.0), f[1].clamp(0.0, 1.0), f[2].clamp(LEAST, MOST), f[3]]
}

/// How far over the middle of what a seat shows its ring's middle is, in how wide that is (as `cast::bust` cuts it).
const LOW: f32 = 0.5 - 0.5 / WIDE;

/// The ring of a seat on the figure, that's at `fig`: its middle, and the half of it across.
fn ring(face: [f32; 4], fig: Rect) -> (Pos2, f32) {
    (fig.min + vec2(face[0] * fig.width(), (face[1] + face[2] * LOW) * fig.height()), face[2] * fig.height() / (2.0 * WIDE))
}

/// And the other way: where their face is, for a ring that's there.
fn face_in(c: Pos2, r: f32, up: f32, fig: Rect) -> [f32; 4] {
    let side = (r * 2.0 * WIDE / fig.height()).clamp(LEAST, MOST);
    within([(c.x - fig.left()) / fig.width(), (c.y - fig.top()) / fig.height() - side * LOW, side, up])
}

/// There's no picture of somebody new yet.
const NO_PICTURE: &str = "Choose a picture of them first.";

/// What's wanting, before the server's asked.
fn wanting(who: &Own, pictured: bool) -> Option<&'static str> {
    if !pictured {
        Some(NO_PICTURE)
    } else if who.name.chars().count() < 2 {
        Some("Give them a name.")
    } else {
        None
    }
}

/// The server's reason, as a sentence. ("they need a name")
pub(super) fn sentence(e: &str) -> String {
    let mut c = e.trim().chars();
    let first: String = c.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let rest = c.as_str();
    let stop = if rest.ends_with(['.', '!', '?', ')']) { "" } else { "." };
    format!("{first}{rest}{stop}")
}

/// What was asked for on the card.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    Pick,
    Add,
    Cancel,
    Shut,
}

impl Making {
    /// Somebody new, or whoever goes by `key` here.
    pub(super) fn begun(s: &ServerView, key: &str) -> Option<Making> {
        let was = if key.is_empty() { None } else { Some(s.poker.cast.own(key)?.clone()) };
        let who = was.clone().unwrap_or_default();
        Some(Making { face: who.at(), who, was, made: None, at_it: None, spots: Vec::new(), clearing: false, anew: false, chosen: false, unread: false, seat: None, sent: None, wrong: None, throwing: None })
    }

    /// A picture of them: another than there was.
    fn takes(&mut self, from: Source, high: u32, ctx: &egui::Context) {
        (self.spots, self.clearing, self.wrong, self.chosen) = (Vec::new(), false, None, true);
        self.at_it = Some(work(from, Vec::new(), self.face, high, ctx));
    }

    /// The same, with these spots of it gone.
    fn again(&mut self, high: u32, ctx: &egui::Context) {
        let Some(made) = &self.made else { return };
        self.at_it = Some(work(Source::Same(made.from.clone()), self.spots.clone(), self.face, high, ctx));
    }

    /// What a thread's at, if one is, is the picture they have here, as it came from the server: nothing's another by it.
    fn at_theirs(&self) -> bool {
        self.made.is_none() && self.was.is_some() && !self.chosen
    }

    /// What the thread's made, once it has. Whoever was only waiting for that goes.
    pub(super) fn step(&mut self, ctx: &egui::Context) {
        let Some(told) = &self.at_it else { return };
        let made = match told.try_recv() {
            Ok(made) => made,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("That didn't work. Try it once more.".into()),
        };
        let (theirs, waits) = (self.at_theirs(), matches!(self.sent, Some(Sent::Waits)));
        (self.at_it, self.chosen) = (None, false);
        match made {
            Ok(mut new) => {
                let same = self.made.as_ref().is_some_and(|m| Arc::ptr_eq(&m.from, &new.from));
                if same && let Some(m) = &self.made {
                    self.face = moved(self.face, m.cut.part, new.cut.part);
                } else if !theirs {
                    self.face = within(new.cut.face);
                }
                self.anew |= !theirs;
                new.n = self.made.as_ref().map_or(0, |m| m.n + 1);
                self.made = Some(new);
                self.wrong = self.wrong.take().filter(|w| w != NO_PICTURE);
                if waits {
                    self.goes(ctx);
                }
            }
            Err(e) => {
                self.wrong = Some(e);
                self.unread |= theirs;
                if waits {
                    self.sent = None;
                }
            }
        }
    }

    /// Whether anything would be lost with it.
    fn worth_keeping(&self) -> bool {
        let as_they_were = self.was.as_ref().map_or_else(|| self.made.is_none() && self.who == Own::default(), |w| !self.anew && Own { face: thousandths(self.face), ..self.who.clone() } == *w);
        // (A picture that's still being cut out as well: it was gone with a card that was shut in that moment.)
        !as_they_were || self.chosen
    }

    /// What there is of them so far, to call it by: "Juno".
    pub(super) fn called(&self) -> &str {
        self.who.name.trim()
    }

    /// They're to go to the server: their picture's made small first, if it's another. One that's still being cut out is waited for. (It was left behind, and gone with the card once the server had said yes to the rest.)
    fn goes(&mut self, ctx: &egui::Context) {
        // (Somebody who's here already has a picture here, seen on the card yet or not.)
        let pictured = self.made.is_some() || self.at_it.is_some() || self.was.is_some();
        (self.sent, self.wrong) = (None, wanting(&self.who.clone().tidied(), pictured).map(String::from));
        if self.wrong.is_some() {
            return;
        }
        if self.at_it.is_some() && !self.at_theirs() {
            self.sent = Some(Sent::Waits);
            return;
        }
        let (tell, told) = mpsc::channel();
        if self.anew && let Some(made) = &self.made {
            let (cut, ctx) = (made.cut.clone(), ctx.clone());
            let pack = move || {
                let _ = tell.send(cutout::packed(&cut.img, pyr_proto::control::MAX_AVATAR_BYTES as usize));
                ctx.request_repaint();
            };
            let _ = std::thread::Builder::new().name("pyr-cutout".into()).spawn(pack);
        } else {
            let _ = tell.send(Ok(Vec::new()));
        }
        self.sent = Some(Sent::Packing(told));
    }

    /// As they're sent, and as the server will have them (but for their key and their picture).
    pub(super) fn written(&self) -> Own {
        Own { face: thousandths(self.face), ..self.who.clone() }.tidied()
    }

    /// Once their picture's small enough, the server's asked for them.
    pub(super) fn sends(&mut self, engine: &Engine, server: &str) {
        let Some(Sent::Packing(told)) = &self.sent else { return };
        match told.try_recv() {
            Ok(Ok(picture)) => {
                self.sent = Some(Sent::Asked(engine.cast_own(server, self.written(), (!picture.is_empty()).then_some(picture))));
            }
            Ok(Err(e)) => (self.sent, self.wrong) = (None, Some(e)),
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => (self.sent, self.wrong) = (None, Some("That didn't work. Try it once more.".into())),
        }
    }

    /// Whether that's what it was asked under.
    pub(super) fn asked(&self, n: u64) -> bool {
        matches!(self.sent, Some(Sent::Asked(of)) if of == n)
    }

    /// The server wouldn't have them, and why.
    pub(super) fn refused(&mut self, why: &str) {
        (self.sent, self.wrong) = (None, Some(sentence(why)));
    }

    // ---- The card ----

    /// Them, standing, with a seat's ring round their face; or, till there's a picture, where it goes.
    fn stands(&mut self, ui: &mut egui::Ui, r: Rect) -> Option<Does> {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        look::panel(&p, r, look::ROUND, col::GOLD, 0.25);
        let foot = Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 54.0), r.max - vec2(14.0, 14.0));
        let mut does = None;
        if self.made.is_none() {
            // (Theirs can't be had: that's said, with the way to give them another. It said "Cutting them out…" for good.)
            let lost = self.at_it.is_none() && self.was.as_ref().is_some_and(cast::is_lost);
            let at_it = self.at_it.is_some() || self.was.is_some() && !self.unread && !lost;
            does = nobody_yet(ui, r, at_it, lost);
        } else {
            self.shows(ui, r, foot);
            let mut x = foot.left();
            let mut b = |ui: &mut egui::Ui, words: &str, gold: bool| {
                let wide = ui.painter().layout_no_wrap(words.to_string(), theme::bold_font(14.5), Color32::WHITE).size().x + 24.0;
                let at = Rect::from_min_size(pos2(x, foot.top()), vec2(wide, 40.0));
                x += wide + 7.0;
                let hit = if gold { look::gold_button(ui, at, ("own", words), words, 14.5) } else { look::dark_button(ui, at, ("own", words), words, 14.5) };
                hit.clicked()
            };
            if b(ui, "New picture", false) {
                does = Some(Does::Pick);
            }
            if b(ui, if self.clearing { "Done clearing" } else { "Clear a spot" }, self.clearing) {
                self.clearing = !self.clearing;
            }
            if !self.spots.is_empty() && self.at_it.is_none() && b(ui, "Undo", false) {
                self.spots.pop();
                self.again(self.high(&ctx, r), &ctx);
            }
        }
        if ui.is_enabled() && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let in_it = r.shrink(3.0);
            p.rect_filled(in_it, CornerRadius::same(look::ROUND as u8), Color32::from_rgba_unmultiplied(0x2a, 0x10, 0x04, 200));
            p.rect_stroke(in_it, CornerRadius::same(look::ROUND as u8), Stroke::new(3.0f32, col::GOLD), StrokeKind::Inside);
            look::metal(&p, in_it.center(), Align2::CENTER_CENTER, "DROP THEM HERE", theme::display_font("anton", 30.0f32.min(in_it.width() * 0.10)), &look::GOLD, 0.7, None);
        }
        does
    }

    /// Where they stand in the card, over its buttons and the line above those.
    fn room(r: Rect) -> Rect {
        Rect::from_min_max(r.min + vec2(18.0, 18.0), r.max - vec2(18.0, 54.0 + 46.0))
    }

    /// So many pixels high they're shown there.
    fn high(&self, ctx: &egui::Context, r: Rect) -> u32 {
        (Self::room(r).height() * ctx.pixels_per_point()).round().max(64.0) as u32
    }

    fn shows(&mut self, ui: &mut egui::Ui, r: Rect, foot: Rect) {
        let ctx = ui.ctx().clone();
        let Some(made) = &mut self.made else { return };
        if let Some(img) = made.shown.take() {
            made.tex = Some(ctx.load_texture("own-figure", img, TextureOptions::LINEAR));
        }
        let (place, part, up) = (made.cut.ground == Ground::Place, made.cut.part, self.face[3]);
        let Some(tex) = made.tex.clone() else { return };
        let room = Self::room(r);
        let shape = made.cut.img.width() as f32 / made.cut.img.height() as f32;
        let high = room.height().min(room.width() / shape);
        let size = vec2(high * shape, high);
        // (Somebody stands on the floor; a portrait hangs in the middle.)
        let fig = if place { Rect::from_center_size(room.center(), size) } else { Rect::from_min_size(pos2(room.center().x - size.x / 2.0, room.bottom() - high), size) };
        let p = ui.painter().with_clip_rect(r.shrink(2.0).intersect(ui.clip_rect()));
        cast::glow(&p, fig.center(), room.height() * 0.56, [0.96, 0.60, 0.28], 0.20);
        if !place {
            cast::floor(&p, fig.center_bottom(), size.x.min(room.width() * 0.7) * 0.52);
        }
        p.image(tex.id(), fig, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);

        let (mut c, mut rr) = ring(self.face, fig);
        let body = Rect::from_min_max(r.min, pos2(r.right(), foot.top() - 6.0));
        let on = ui.interact(body, ui.id().with("own-stage"), Sense::click_and_drag());
        let knob = |c: Pos2, rr: f32| c + Vec2::splat(std::f32::consts::FRAC_1_SQRT_2) * rr;
        let grip = ui.interact(Rect::from_center_size(knob(c, rr), Vec2::splat(30.0)).intersect(body), ui.id().with("own-knob"), Sense::drag());
        let (mut put, mut again) = (false, false);
        if self.clearing {
            if on.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if let Some(at) = on.interact_pointer_pos().filter(|at| on.clicked() && fig.contains(*at) && self.at_it.is_none()) {
                let (u, v) = ((at.x - fig.left()) / fig.width(), (at.y - fig.top()) / fig.height());
                self.spots.push([part[0] + u * part[2], part[1] + v * part[3]]);
                again = true;
            }
        } else {
            if grip.hovered() || grip.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            } else if on.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if on.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            if let Some(at) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
                (rr, put) = ((at - c).length().max(8.0), true);
            } else if on.dragged() {
                (c, put) = (c + on.drag_delta(), true);
            } else if let Some(at) = on.interact_pointer_pos().filter(|_| on.clicked()) {
                (c, put) = (at, true);
            }
            let turned = if on.hovered() || grip.hovered() { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
            if turned != 0.0 {
                (rr, put) = (rr * (turned * 0.0022).exp(), true);
            }
        }
        if put {
            self.face = face_in(c, rr, up, fig);
            (c, rr) = ring(self.face, fig);
        }
        if again {
            self.again(self.high(&ctx, r), &ctx);
        }
        // The ring.
        let quiet = if self.clearing { 0.35 } else { 1.0 };
        p.circle_stroke(c, rr, Stroke::new(6.0f32, Color32::from_black_alpha((120.0 * quiet) as u8)));
        look::ring(&p, c, rr + 1.5, 3.0, col::GOLD.gamma_multiply(quiet));
        if !self.clearing {
            let near = ctx.animate_bool_with_time(grip.id.with("near"), grip.hovered() || grip.dragged(), 0.12);
            let k = knob(c, rr);
            p.circle_filled(k, 7.5 + near, col::GOLD);
            p.circle_stroke(k, 7.5 + near, Stroke::new(2.0f32, Color32::from_rgb(0x4a, 0x2c, 0x08)));
        }
        let hint = if self.at_it.is_some() {
            "One moment…"
        } else if self.clearing {
            "Click what should be see-through: a gap by an arm, a shadow. Click a hole to fill it."
        } else if place {
            "It keeps its background, so they sit inside the ring. Drag the ring to their face."
        } else {
            "Drag the ring to their face. Scroll to make it bigger or smaller."
        };
        let g = in_the_middle(&p, hint, theme::font(14.0), look::QUIET, r.width() - 28.0);
        p.galley(pos2(r.center().x, foot.top() - 24.0 - g.size().y / 2.0), g, look::QUIET);
    }

    /// How a seat shows them, their name in gold beside it.
    fn seat(&mut self, ui: &mut egui::Ui, r: Rect) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let r0 = r.height() * 0.345;
        let at = pos2(r.left() + r0 * 1.42 + 4.0, r.bottom() - r0 - 8.0);
        if let Some(made) = &self.made {
            let px = cast::step(r0 * 1.06 * ctx.pixels_per_point());
            if !self.seat.as_ref().is_some_and(|(f, x, n, _)| *f == self.face && *x == px && *n == made.n) {
                let img = cast::bust(made.small.clone(), self.face, px, false);
                self.seat = Some((self.face, px, made.n, ctx.load_texture("own-seat", img, TextureOptions::LINEAR)));
            }
        }
        cast::framed_in(&p, self.seat.as_ref().map(|s| &s.3), at, r0, col::GOLD, 4.0, 0.0, 1.0);
        let x = at.x + r0 * 1.42 + 16.0;
        let w = (r.right() - x).max(80.0);
        let name = self.who.name.trim().to_uppercase();
        let (name, metal) = if name.is_empty() { ("WHO ARE THEY?".to_string(), &look::ASH) } else { (name, &look::GOLD) };
        let mut size = 34.0f32;
        size *= (w / p.layout_no_wrap(name.clone(), theme::display_font("anton", size), Color32::WHITE).size().x.max(1.0)).min(1.0);
        let line = self.who.line.trim();
        let line = fitted(&p, if line.is_empty() { NO_LINE } else { line }, theme::font(16.0), col::GOLD2, w, 2);
        let top = at.y - (size * 1.2 + 6.0 + line.size().y) / 2.0;
        look::metal(&p, pos2(x, top + size * 0.6), Align2::LEFT_CENTER, &name, theme::display_font("anton", size), metal, 0.6, None);
        p.galley(pos2(x, top + size * 1.2 + 6.0), line, col::GOLD2);
    }

    /// What's written of them.
    fn words(&mut self, ui: &mut egui::Ui) {
        let w = &mut self.who;
        let id = ui.id().with("own-words");
        field(ui, id, "Name", "Juno", &mut w.name, OWN_NAME, 1);
        ui.add_space(APART);
        field(ui, id, "In a line", NO_LINE, &mut w.line, OWN_LINE, 1);
        ui.add_space(APART);
        caption(ui, "The company they came in", None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(7.0, 7.0);
            for (i, set) in SETS.iter().enumerate() {
                look::option(ui, &mut w.set, i as u8, set.name);
            }
        });
        ui.add_space(12.0);
        if ui.available_width() >= 430.0 {
            ui.columns(2, |c| {
                field(&mut c[0], id, "From", "the house with two doors", &mut w.from, OWN_FACT, 1);
                field(&mut c[1], id, "Brought", "a key that fits everything", &mut w.brought, OWN_FACT, 1);
            });
        } else {
            field(ui, id, "From", "the house with two doors", &mut w.from, OWN_FACT, 1);
            ui.add_space(APART);
            field(ui, id, "Brought", "a key that fits everything", &mut w.brought, OWN_FACT, 1);
        }
        ui.add_space(APART);
        field(ui, id, "Plays", "with one ear to the table", &mut w.plays, OWN_FACT, 1);
        ui.add_space(APART);
        field(ui, id, "Their story", NO_STORY, &mut w.story, OWN_STORY, 5);
    }

    /// What's wrong, if anything is, and the two ways out. `r`: where they are; how much of it, from its foot up, they take.
    fn ways(&mut self, ui: &mut egui::Ui, r: Rect) -> (f32, Option<Does>) {
        let ctx = ui.ctx().clone();
        let mut does = None;
        let b = Rect::from_min_max(pos2(r.left(), r.bottom() - 48.0), r.max);
        let gold = Rect::from_min_size(b.min, vec2((b.width() * 0.62).min(260.0), 48.0));
        let words = if self.was.is_some() { ("Save", "Saving…") } else { ("Add them to the casino", "On their way in…") };
        if self.sent.is_some() {
            look::quiet_button(ui.painter(), gold, words.1, 16.5);
        } else if look::gold_button(ui, gold, "own-add", words.0, 16.5).clicked() {
            does = Some(Does::Add);
        }
        // (Cancel throws it away: with something to lose, it asks once.)
        let meant = self.throwing.is_some_and(|t| t.elapsed() < MEANT);
        if meant {
            ctx.request_repaint_after(MEANT);
        }
        let dark = Rect::from_min_size(gold.right_top() + vec2(10.0, 0.0), vec2((b.right() - gold.right() - 10.0).min(if meant { 170.0 } else { 120.0 }), 48.0));
        if look::dark_button(ui, dark, "own-cancel", if meant { "Throw it away?" } else { "Cancel" }, 15.5).clicked() {
            if meant || !self.worth_keeping() {
                does = Some(Does::Cancel);
            } else {
                self.throwing = Some(Instant::now());
            }
        }
        let mut high = 48.0;
        if let Some(wrong) = &self.wrong {
            let g = fitted(ui.painter(), wrong, theme::font(15.0), AMBER, r.width(), 3);
            high += g.size().y + 10.0;
            ui.painter().galley(pos2(r.left(), r.bottom() - high), g, AMBER);
        }
        (high, does)
    }
}

/// What's to be put right is said in.
const AMBER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x5e);

fn thousandths(face: [f32; 4]) -> [u16; 4] {
    face.map(|v| (v * 1_000.0).round().clamp(0.0, 65_535.0) as u16)
}

/// The picture somebody has can't be had.
const LOST: &str = "Their picture isn't here";

/// Words in two lines at the most, each in the middle: they're put where the middle is to be.
fn in_the_middle(p: &egui::Painter, text: &str, font: egui::FontId, colour: Color32, wide: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, colour, wide.max(20.0));
    (job.halign, job.wrap.max_rows) = (egui::Align::Center, 2);
    p.layout_job(job)
}

/// Somebody's shoulders, from the left one's foot over to the right one's: so `wide` to either side of the middle of their `foot`, and so `high`.
fn shoulders(foot: Pos2, wide: f32, high: f32) -> Vec<Pos2> {
    // (The sine of half a turn comes out a hair below nought, and that has no such root: the right one had no end.)
    (0..=48).map(|i| i as f32 / 48.0 * std::f32::consts::PI).map(|a| foot + vec2(-a.cos() * wide, -a.sin().max(0.0).powf(0.75) * high)).collect()
}

/// Where there's no picture yet: somebody's outline, and the way to give them one.
fn nobody_yet(ui: &mut egui::Ui, r: Rect, at_it: bool, lost: bool) -> Option<Does> {
    let p = ui.painter().clone();
    let t = ui.input(|i| i.time) as f32;
    // (What's under the outline, and in a low window how much is left for it.)
    let under = 16.0 + 24.0 + 12.0 + 44.0 + 12.0 + 38.0;
    let tall = (r.height() * 0.40).min(r.height() - under - 30.0).clamp(44.0, 210.0);
    let top = r.center().y - (tall + under) / 2.0;
    let c = pos2(r.center().x, top + tall / 2.0);
    cast::glow(&p, c, tall * 0.9, [0.96, 0.60, 0.28], 0.16 + if at_it { 0.06 * (t * 4.0).sin() } else { 0.0 });
    let line = Stroke::new(2.0f32, col::GOLD.gamma_multiply(0.75));
    let head = (pos2(c.x, top + tall * 0.27), tall * 0.23);
    let round: Vec<Pos2> = (0..=48).map(|i| i as f32 / 48.0 * std::f32::consts::TAU).map(|a| head.0 + vec2(a.sin(), -a.cos()) * head.1).collect();
    let shoulders = shoulders(pos2(c.x, top + tall), tall * 0.46, tall * 0.42);
    // (The shoulders from their middle down to either side: they end alike.)
    let (left, right): (Vec<Pos2>, Vec<Pos2>) = (shoulders[..=24].iter().rev().copied().collect(), shoulders[24..].to_vec());
    for pts in [round, left, right] {
        p.extend(egui::Shape::dashed_line(&pts, line, 9.0, 6.0));
    }
    let mut y = top + tall + 16.0 + 12.0;
    let (say, does) = if at_it { ("Cutting them out…", None) } else { (if lost { LOST } else { "Drop a picture of them here" }, Some(())) };
    p.text(pos2(c.x, y), Align2::CENTER_CENTER, say, theme::bold_font(17.5), look::SAID);
    if does.is_none() {
        crate::casino::pace::ask(ui.ctx(), crate::casino::pace::SIXTY);
        return None;
    }
    y += 12.0 + 12.0;
    let b = Rect::from_min_size(pos2(c.x - 95.0, y), vec2(190.0, 44.0));
    let hit = look::gold_button(ui, b, "own-pick", "Choose a picture", 16.0).clicked();
    let about = if lost { "Pyr keeps looking for it. A new one takes its place." } else { "Head to toe looks best. A plain background goes away by itself." };
    p.galley(pos2(c.x, b.bottom() + 12.0), in_the_middle(&p, about, theme::font(14.0), look::QUIET, r.width() - 36.0), look::QUIET);
    hit.then_some(Does::Pick)
}

/// What a line of the form is of; and how much of it's written, once that's nearly all there may be.
fn caption(ui: &mut egui::Ui, of: &str, much: Option<(usize, usize)>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, of, theme::bold_font(14.5), look::QUIET);
    if let Some((n, most)) = much {
        ui.painter().text(r.right_center() - vec2(2.0, 0.0), Align2::RIGHT_CENTER, format!("{n} of {most}"), theme::font(13.5), if n >= most { col::GOLD2 } else { look::FAINT });
    }
}

/// The room between two of what's written, besides what's always between things.
const APART: f32 = 8.0;

fn field(ui: &mut egui::Ui, id: egui::Id, of: &str, hint: &str, text: &mut String, most: usize, rows: usize) {
    let n = text.chars().count();
    caption(ui, of, (rows > 1 || n * 4 >= most * 3).then_some((n, most)));
    let edit = if rows > 1 { egui::TextEdit::multiline(text).desired_rows(rows) } else { egui::TextEdit::singleline(text) };
    let resp = ui.add(edit.id(id.with(of)).margin(egui::Margin::symmetric(12, 9)).hint_text(hint).desired_width(ui.available_width()).char_limit(most));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, of));
}

// ---- Pictures for them ----

fn picked_id() -> egui::Id {
    egui::Id::new("a picture for a character")
}

fn shown_id() -> egui::Id {
    egui::Id::new("the card a character's made on")
}

/// A picture was chosen for whoever's being made on the server at `key`.
pub(crate) fn picked(ctx: &egui::Context, key: String, bytes: Vec<u8>) {
    ctx.data_mut(|d| d.insert_temp(picked_id(), Arc::new((key, bytes))));
    ctx.request_repaint();
}

/// Whether what's dropped on the window is a picture for somebody who's being made (their card's up): the chat has none of it then.
pub(crate) fn takes_drops(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(shown_id())).is_some_and(|at| at + 1 >= pass)
}

impl PyrApp {
    /// The card somebody's made on, over the control room (`Cast::making`: whose key; nobody's, for somebody new).
    pub(super) fn own_card(&mut self, ctx: &egui::Context, s: &ServerView, whole: Rect) {
        let Some(key) = self.poker.cast.making.clone() else { return };
        let id = (s.key.clone(), key.clone());
        let Some(mut m) = self.poker.cms.drafts.remove(&id).or_else(|| Making::begun(s, &key)) else {
            self.poker.cast.making = None;
            return;
        };
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(shown_id(), pass));
        // (While they're on their way the card's shut but for the ways out of it, as it's seen: what was typed or dropped then was gone with it at the server's yes.)
        let sent = m.sent.is_some();
        let shut = |ui: &mut egui::Ui| {
            if sent {
                ui.visuals_mut().disabled_alpha = 1.0;
                ui.disable();
            }
        };
        let mut does = None;
        egui::Area::new(look::own(ctx, "cast-own")).order(Order::Foreground).fixed_pos(whole.min).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.set_clip_rect(whole);
            let a = look::coming(ctx, ui.id().with("in"), 0.18);
            cast::house(ui, whole, a);
            ui.set_opacity(a);
            // As much of the page as it's good for, in the middle of it.
            let card = Rect::from_center_size(whole.center(), vec2((whole.width() - 60.0).min(1_180.0), (whole.height() - 36.0).min(900.0)));
            let p = ui.painter().clone();
            let title = m.was.as_ref().map_or("A NEW CHARACTER".to_string(), |w| w.name.to_uppercase());
            look::metal(&p, pos2(card.left(), card.top() + 24.0), Align2::LEFT_CENTER, &title, theme::display_font("anton", 36.0), &look::GOLD, 0.7, None);
            if look::cross(ui, Rect::from_center_size(pos2(card.right() - 18.0, card.top() + 24.0), vec2(36.0, 36.0))).clicked() {
                does = Some(Does::Shut);
            }
            let under = Rect::from_min_max(card.min + vec2(0.0, 60.0), card.max);
            let wide = whole.width() >= 760.0;
            let (stage, words) = if wide {
                let w = (under.width() * 0.44).clamp(320.0, 520.0);
                (Rect::from_min_size(under.min, vec2(w, under.height())), Rect::from_min_max(under.min + vec2(w + 28.0, 0.0), under.max))
            } else {
                let h = (under.height() * 0.50).max(236.0);
                (Rect::from_min_size(under.min, vec2(under.width(), h)), Rect::from_min_max(under.min + vec2(0.0, h + 10.0), under.max))
            };
            // The picture that was chosen, or dropped anywhere on the window; or the one they have here.
            let high = m.high(ctx, stage);
            let chosen = ctx.data_mut(|d| d.remove_temp::<Arc<(String, Vec<u8>)>>(picked_id())).filter(|c| c.0 == s.key).map(|c| Source::File(c.1.clone()));
            let dropped = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
            let dropped = dropped.into_iter().find_map(|f| f.bytes.map(|b| Source::File(b.to_vec())).or_else(|| f.path.map(Source::Dropped)));
            if let Some(from) = chosen.or(dropped).filter(|_| !sent) {
                m.takes(from, high, ctx);
            } else if m.made.is_none() && m.at_it.is_none() && !m.unread && let Some(file) = m.was.as_ref().and_then(cast::file_of) {
                m.at_it = Some(work(Source::Theirs(file), Vec::new(), m.face, high, ctx));
            }
            let on_it = ui.scope(|ui| {
                shut(ui);
                m.stands(ui, stage)
            });
            does = on_it.inner.or(does);

            let (taken, way) = m.ways(ui, words);
            does = way.or(does);
            // (On a low page they go up with the rest of it: there's little enough room for what's written.)
            let seat_high = if wide && under.height() > 620.0 { 148.0 } else { 112.0 };
            let seat = Rect::from_min_size(words.min, vec2(words.width(), seat_high));
            let beside = wide && under.height() > 470.0;
            if beside {
                m.seat(ui, seat);
            }
            let list = Rect::from_min_max(pos2(words.left(), if beside { seat.bottom() + 10.0 } else { words.top() }), pos2(words.right(), words.bottom() - taken - 12.0));
            let mut ui2 = ui.new_child(egui::UiBuilder::new().max_rect(list));
            shut(&mut ui2);
            self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("own-words").auto_shrink([false, false])).show(&mut ui2, |ui| {
                look::dress(ui);
                ui.set_width(list.width() - 14.0);
                if !beside {
                    let (r, _) = ui.allocate_exact_size(vec2(list.width() - 14.0, seat_high), Sense::hover());
                    m.seat(ui, r);
                    ui.add_space(8.0);
                }
                m.words(ui);
                self.ui.glide.here(ui, "own");
            });
        });
        match does {
            Some(Does::Pick) => crate::images::pick_async(crate::images::PickFor::Character(s.key.clone()), false, ctx),
            Some(Does::Add) => m.goes(ctx),
            Some(Does::Cancel | Does::Shut) => self.poker.cast.making = None,
            None => {}
        }
        // (What's been begun is kept; nothing is, of somebody who's only been looked at.)
        if does != Some(Does::Cancel) && (does != Some(Does::Shut) || m.worth_keeping()) {
            self.poker.cms.drafts.insert(id, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ring on the figure is the one a seat has: what's in its middle is in the seat's, whatever they're cut out of.
    #[test]
    fn the_ring_is_the_seats() {
        // A figure with a red dot where the ring's middle is said to be, and a blue one at its right edge.
        let (w, h) = (500u32, 1_000u32);
        let face = [0.46, 0.21, 0.40, 1.6];
        let fig = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32));
        let (c, rr) = ring(face, fig);
        let img = RgbaImage::from_fn(w, h, |x, y| {
            let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
            image::Rgba(if (q - c).length() < 14.0 { [255, 0, 0, 255] } else if (q - c - vec2(rr * 0.9, 0.0)).length() < 14.0 { [0, 0, 255, 255] } else { [90, 90, 90, 255] })
        });
        let r = 64u32;
        let seat = cast::bust(img, face, r, false);
        let [sw, sh] = seat.size;
        let find = |is: &dyn Fn(Color32) -> bool| {
            let all: Vec<(f32, f32)> = seat.pixels.iter().enumerate().filter(|(_, c)| is(**c)).map(|(i, _)| ((i % sw) as f32, (i / sw) as f32)).collect();
            assert!(!all.is_empty());
            (all.iter().map(|q| q.0).sum::<f32>() / all.len() as f32, all.iter().map(|q| q.1).sum::<f32>() / all.len() as f32)
        };
        let red = find(&|c| c.r() > 180 && c.b() < 60);
        let blue = find(&|c| c.b() > 180 && c.r() < 60);
        let (mx, my) = (sw as f32 / 2.0, sh as f32 - cast::FOOT * r as f32);
        assert!((red.0 - mx).abs() < 1.5 && (red.1 - my).abs() < 1.5, "{red:?}, and the seat's middle is at {mx}, {my}");
        assert!((blue.0 - mx - 0.9 * r as f32).abs() < 2.0 && (blue.1 - my).abs() < 1.5, "{blue:?}");
        // And there and back.
        let back = face_in(c, rr, 1.6, fig);
        assert!(face.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-3), "{back:?}");
        // As it's kept, in thousandths, it's the same to the eye.
        let kept = Own { face: thousandths(face), ..Default::default() }.at();
        assert!(face.iter().zip(kept).all(|(a, b)| (a - b).abs() < 6e-4));
    }

    /// More of the picture goes, and it's cut closer to them: the ring stays on their face.
    #[test]
    fn the_ring_stays_on_their_face() {
        let (was, now) = ([0.1, 0.0, 0.8, 1.0], [0.2, 0.05, 0.5, 0.9]);
        let face = [0.5, 0.3, 0.4, 1.6];
        let new = moved(face, was, now);
        // (Where it is in the whole picture, and how wide.)
        let there = |f: [f32; 4], p: [f32; 4]| [p[0] + f[0] * p[2], p[1] + f[1] * p[3], f[2] * p[3]];
        assert!(there(face, was).iter().zip(there(new, now)).all(|(a, b)| (a - b).abs() < 1e-5), "{new:?}");
        assert_eq!(new[3], 1.6);
        // It's never off them altogether, nor nothing, nor all the world.
        let far = face_in(pos2(-900.0, 5_000.0), 1e6, 1.0, Rect::from_min_size(Pos2::ZERO, vec2(100.0, 200.0)));
        assert_eq!(far, [0.0, 1.0, MOST, 1.0]);
        let own = Own { name: "Juno".into(), pic: "00".into(), face: thousandths(far), ..Default::default() };
        assert_eq!(own.check(), Ok(()));
        assert_eq!(Own { face: thousandths(face_in(Pos2::ZERO, 0.0, 1.6, Rect::from_min_size(Pos2::ZERO, vec2(100.0, 200.0)))), ..own }.check(), Ok(()));
    }

    /// Where the card's as big as it gets, on any big window, all there is to write is there at once, and nothing has to be scrolled to.
    #[test]
    fn all_there_is_to_write_is_there_at_once() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, None);
        let s = ServerView::new("k".into(), "S".into(), String::new());
        let mut m = Making::begun(&s, "").unwrap();
        m.who.story = "He came down for one quiet evening, and the lamps went out the first time he lost. ".repeat(4);
        m.who.story.truncate(OWN_STORY);
        // (The card, less its title; and its words, beside the picture, less the seat over them and the ways out under them. As it's set out in `own_card`.)
        let (card, picture) = (vec2(1_180.0, 900.0), 1_180.0 * 0.44);
        let room = vec2(card.x - picture - 28.0 - 14.0, card.y - 60.0 - 148.0 - 10.0 - 48.0 - 12.0);
        let mut high = 0.0;
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, card)), max_texture_side: Some(8_192), ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::Area::new("words".into()).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
                    look::dress(ui);
                    ui.set_width(room.x);
                    m.words(ui);
                    high = ui.min_rect().height();
                });
            });
        }
        assert!(high > 300.0 && high <= room.y, "{high} of {}", room.y);
    }

    /// A picture of somebody on a plain ground, in a coat of that colour: a head, and a body down to the foot of it.
    fn in_a_coat(coat: [u8; 3]) -> Vec<u8> {
        let figure = image::RgbImage::from_fn(300, 600, |x, y| {
            let (dx, dy) = (x as f32 - 150.0, y as f32 - 110.0);
            image::Rgb(if dx.hypot(dy) < 62.0 { [222, 170, 130] } else if y > 160 && dx.abs() < 84.0 && y < 580 { coat } else { [236, 236, 230] })
        });
        let mut png = std::io::Cursor::new(Vec::new());
        figure.write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    }

    /// Till a thread's done with their picture, or with whatever else it's at.
    fn till(m: &mut Making, ctx: &egui::Context, what: &str, is: impl Fn(&Making) -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !is(m) {
            assert!(Instant::now() < end, "it never came to this: {what}");
            std::thread::sleep(Duration::from_millis(3));
            m.step(ctx);
        }
    }

    /// (0.18.1, before it was out.) Save's pressed while a picture's still being cut out: they go with that one, once it's done. It was left behind, and nothing said so: the server had the rest, and the card shut with the new picture in it.
    #[test]
    fn whoevers_saved_goes_with_the_picture_that_was_chosen() {
        let ctx = egui::Context::default();
        let s = ServerView::new("k".into(), "S".into(), String::new());
        let mut m = Making::begun(&s, "").unwrap();
        // What's packed up for the server, of whom: the colour in the middle of their coat.
        let coat = |m: &Making| {
            let Some(Sent::Packing(told)) = &m.sent else { panic!("they aren't on their way") };
            let bytes = told.recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
            assert!(!bytes.is_empty(), "no picture goes with them");
            let img = cutout::unpacked(&bytes).unwrap();
            let p = img.get_pixel(img.width() / 2, img.height() * 2 / 3).0;
            assert_eq!(p[3], 255);
            if p[0] > p[2] { "red" } else { "blue" }
        };
        // Somebody new, with nothing yet; without a name; and then with one, their first picture still in the works.
        m.goes(&ctx);
        assert!(m.sent.is_none() && m.wrong.as_deref() == Some(NO_PICTURE));
        m.takes(Source::File(in_a_coat([30, 60, 150])), 300, &ctx);
        m.goes(&ctx);
        assert!(m.sent.is_none() && m.wrong.as_deref() == Some("Give them a name."), "{:?}", m.wrong);
        m.who.name = "Juno".into();
        m.goes(&ctx);
        assert!(matches!(m.sent, Some(Sent::Waits)) && m.wrong.is_none(), "{:?}", m.wrong);
        till(&mut m, &ctx, "they're on their way", |m| matches!(m.sent, Some(Sent::Packing(_))));
        assert_eq!(coat(&m), "blue");
        // The server wouldn't have them; another picture's chosen over the first, and Add's pressed right after.
        m.refused("they need another name");
        m.takes(Source::File(in_a_coat([160, 30, 40])), 300, &ctx);
        m.goes(&ctx);
        assert!(matches!(m.sent, Some(Sent::Waits)));
        till(&mut m, &ctx, "they're on their way again", |m| matches!(m.sent, Some(Sent::Packing(_))));
        assert_eq!(coat(&m), "red");
        // More of it's to go, and right after that they are.
        m.sent = None;
        m.spots.push([0.5, 0.5]);
        m.again(300, &ctx);
        m.goes(&ctx);
        assert!(matches!(m.sent, Some(Sent::Waits)));
        let was = m.made.as_ref().unwrap().n;
        till(&mut m, &ctx, "they're on their way once more", |m| matches!(m.sent, Some(Sent::Packing(_))));
        assert_eq!(m.made.as_ref().unwrap().n, was + 1);
        // One that can't be read stays, and it's said.
        m.sent = None;
        m.takes(Source::File(b"a song".to_vec()), 300, &ctx);
        m.goes(&ctx);
        till(&mut m, &ctx, "it's said", |m| m.at_it.is_none());
        assert!(m.sent.is_none() && m.wrong.as_deref().is_some_and(|w| w.starts_with("Pyr can't read that one")), "{:?}", m.wrong);
    }

    /// Somebody who's here has their picture here, whether it's come to this Pyr yet or not: what's written of them anew goes without it, and what else went wrong doesn't keep it from coming.
    #[test]
    fn whoevers_here_has_a_picture() {
        let ctx = egui::Context::default();
        let mut s = ServerView::new("k".into(), "S".into(), String::new());
        let juno = Own { key: "own0123abcd".into(), set: 3, name: "Juno".into(), line: "Knows every lock.".into(), pic: "ab".into(), face: [500, 200, 400, 1_000], ..Default::default() };
        let mut cast = pyr_poker::roster::Cast::default();
        assert_eq!(cast.adds(juno.clone()), Ok(true));
        s.poker.cast = Arc::new(pyr_poker::roster::Roster::of(&cast));
        let mut m = Making::begun(&s, &juno.key).unwrap();
        m.who.line = "Sleeps in the vault.".into();
        m.goes(&ctx);
        let Some(Sent::Packing(told)) = &m.sent else { panic!("{:?}", m.wrong) };
        assert!(told.recv().unwrap().unwrap().is_empty(), "the picture's the one they have");
        // A song's dropped on the card: that's said, and their own picture's still to come.
        m.sent = None;
        m.takes(Source::File(b"a song".to_vec()), 300, &ctx);
        till(&mut m, &ctx, "it's said", |m| m.at_it.is_none());
        assert!(m.wrong.is_some() && m.made.is_none() && !m.unread);
        // It comes, and as it does nothing's another by it. (Whatever was wrong is still said.)
        m.at_it = Some(work(Source::Same(Arc::new(RgbaImage::from_pixel(40, 80, image::Rgba([9, 9, 9, 255])))), Vec::new(), m.face, 300, &ctx));
        till(&mut m, &ctx, "it's there", |m| m.made.is_some());
        assert!(!m.anew && m.wrong.is_some() && m.face == juno.at(), "{:?}", m.face);
    }

    #[test]
    fn the_outlines_shoulders_end_alike() {
        let all = shoulders(pos2(300.0, 500.0), 90.0, 80.0);
        assert!(all.iter().all(|q| q.x.is_finite() && q.y.is_finite()), "{all:?}");
        for (l, r) in all.iter().zip(all.iter().rev()) {
            assert!((l.x + r.x - 600.0).abs() < 1e-3 && (l.y - r.y).abs() < 0.01, "{l:?} and {r:?}");
        }
        assert!((all[0].y - 500.0).abs() < 0.01 && (all[24].y - 420.0).abs() < 0.01);
    }

    /// (Dec 30, Blue: "allow me to delete characters that can be played with deleted from added in the the CMS menu".) All the way, on a real server: somebody new gets a picture, a name and a story, and they're in, to be looked at, picked,
    /// played as, and seen at a table; written anew they're so everywhere, with the picture they had; taken out they're nowhere but in the control room; and put back they're whole.
    #[cfg(target_os = "linux")]
    #[test]
    fn somebody_of_ones_own_comes_in_and_goes_out() {
        use crate::kit::{Kit, PATIENCE, Seen};
        use crate::poker::Tab;
        use crate::poker::cms::CmsPage;
        use pyr_poker::net::{CmsReq, ToServer};

        const PAGE: Vec2 = vec2(1_290.0, 976.0);
        const LONG: Vec2 = vec2(1_290.0, 9_000.0);
        // (However many the casino has of its own.)
        let many = pyr_poker::roster::Roster::default().everybody().len();
        /// Frames of the page till it's so.
        fn till(kit: &mut Kit, size: Vec2, what: &str, is: impl Fn(&Kit, &Seen) -> bool) -> Seen {
            let end = Instant::now() + PATIENCE;
            loop {
                let seen = kit.casino(size);
                if is(kit, &seen) {
                    return seen;
                }
                assert!(Instant::now() < end, "it never came to this: {what}. The page says {:?}", seen.words);
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        fn control_room(kit: &mut Kit) {
            kit.app.poker.cast.leave();
            (kit.app.poker.table, kit.app.poker.tab, kit.app.poker.cms.page) = (None, Tab::Cms, CmsPage::Cast);
        }

        let mut kit = Kit::new("own");
        // (The first thing drawn for a server begins at its lobby; and there's no control room till it's said that I'm the owner.)
        till(&mut kit, PAGE, "the way to the control room", |_, seen| seen.says("Control room"));
        control_room(&mut kit);
        till(&mut kit, PAGE, "the list of them", |_, seen| seen.says("Add a character") && seen.says(&format!("Everybody {many}")) && !seen.says("Added"));
        kit.click(PAGE, "Add a character");
        let seen = till(&mut kit, PAGE, "the card", |kit, _| kit.app.poker.cast.making.as_deref() == Some(""));
        assert!(seen.says("A NEW CHARACTER") && seen.says("Drop a picture of them here") && seen.says("Choose a picture"), "{:?}", seen.words);
        // Without a picture nobody's sent off, and it says what's wanting.
        kit.click(PAGE, "Add them to the casino");
        assert!(kit.casino(PAGE).says("Choose a picture of them first."));
        let w = 300;
        picked(&kit.ctx, kit.key.clone(), in_a_coat([30, 60, 150]));
        till(&mut kit, PAGE, "their picture, cut out", |_, seen| seen.says("Clear a spot") && seen.says("Drag the ring to their face"));
        assert!(!kit.casino(PAGE).says("Choose a picture of them first."), "there is one");
        let id = (kit.key.clone(), String::new());
        {
            let m = kit.app.poker.cms.drafts.get_mut(&id).unwrap();
            let cut = &m.made.as_ref().unwrap().cut;
            assert!(cut.ground == Ground::Plain && cut.img.width() < w && m.anew, "{:?}, {} wide", cut.ground, cut.img.width());
            // (the ring's round their head)
            let (cx, cy) = (m.face[0] * cut.img.width() as f32, (m.face[1] + m.face[2] * LOW) * cut.img.height() as f32);
            assert!((cx / cut.img.width() as f32 - 0.5).abs() < 0.12 && cy < 0.40 * cut.img.height() as f32, "{:?}", m.face);
            (m.who.name, m.who.line, m.who.from) = ("Juno".into(), "Knows every lock in town by its first name.".into(), "the house with two doors".into());
            m.who.set = 3;
        }
        // (Left and come back to: it's all still there.)
        kit.app.poker.cast.leave();
        till(&mut kit, PAGE, "the way back to them", |_, seen| seen.says("Go on with Juno"));
        kit.click(PAGE, "Go on with Juno");
        kit.click(PAGE, "Add them to the casino");
        // They're in, and there they stand.
        till(&mut kit, PAGE, "Juno, whole", |kit, seen| kit.app.poker.cast.one.as_ref().is_some_and(|o| o.who.name == "Juno") && seen.says("the house with two doors") && seen.says("Change"));
        assert!(kit.app.poker.cms.drafts.is_empty() && kit.app.poker.cast.making.is_none());
        let own = kit.view(|s| s.poker.cast.added().to_vec());
        assert!(own.len() == 1 && own[0].story.is_empty() && kit.view(|s| s.poker.cast.everybody().len()) == many + 1, "{own:?}");
        let (key, pic) = (own[0].key.clone(), own[0].pic.clone());
        let theirs = format!("cast-{key}");
        // On the control room's list, among those to pick from, on the lobby's card once I play as them, and in a seat; each time with their picture, which is there.
        control_room(&mut kit);
        till(&mut kit, LONG, "them on the list", |_, seen| seen.says(&format!("Everybody {}", many + 1)) && seen.says("Added 1") && seen.says("Juno") && seen.pictures.contains(&theirs));
        kit.app.poker.tab = Tab::Floor;
        kit.app.poker.cast.all = true;
        till(&mut kit, LONG, "them among those to pick from, and their picture there", |_, seen| seen.says("Juno") && seen.pictures.contains(&theirs) && cast::is_drawn(&key));
        kit.app.poker.cast.leave();
        kit.asks_till("I'm playing as Juno", ToServer::Equip { id: format!("{}{key}", pyr_poker::avatars::EQUIP) }, |s| s.poker.me.as_ref().is_some_and(|m| m.avatar.as_ref() == Some(&key)));
        till(&mut kit, LONG, "who I am, in the lobby", |_, seen| seen.says("Tonight you're Juno") && seen.says("Knows every lock in town"));

        // Written anew: a line, and the ring a little lower. The picture's the one they had.
        control_room(&mut kit);
        kit.app.poker.cast.making = Some(key.clone());
        till(&mut kit, PAGE, "their card, with their picture on it", |_, seen| seen.says("JUNO") && seen.says("Clear a spot"));
        let id = (kit.key.clone(), key.clone());
        let was = {
            let m = kit.app.poker.cms.drafts.get_mut(&id).unwrap();
            assert!(!m.anew && !m.worth_keeping() && m.who.line.starts_with("Knows every lock"), "{:?}", m.who);
            m.who.line = "Sleeps in the vault.".into();
            m.face[1] += 0.02;
            m.face
        };
        kit.click(PAGE, "Save");
        till(&mut kit, PAGE, "the line she has now", |kit, _| kit.view(|s| s.poker.cast.own(&key).is_some_and(|o| o.line == "Sleeps in the vault." && o.pic == pic && o.face == thousandths(was))));
        kit.app.poker.cast.leave();
        kit.app.poker.tab = Tab::Floor;
        till(&mut kit, LONG, "the lobby, with it", |_, seen| seen.says("Sleeps in the vault.") && !seen.says("Knows every lock"));

        // Taken out: nowhere but in the control room, and I'm nobody again.
        kit.asks_till("Juno's out", ToServer::Cms { req: CmsReq::Cast { key: key.clone(), on: false } }, |s| s.poker.cast.is_out(&key));
        till(&mut kit, LONG, "a lobby without them", |_, seen| !seen.says("Juno"));
        for all in [false, true] {
            kit.app.poker.cast.all = all;
            let seen = [0; 3].map(|_| kit.casino(LONG)).into_iter().last().unwrap();
            assert!(!seen.says("Juno") && !seen.pictures.contains(&theirs) && !seen.words.is_empty(), "everybody's up: {all}");
        }
        control_room(&mut kit);
        till(&mut kit, LONG, "them in the control room", |_, seen| seen.says("Juno") && seen.says("Taken out 1") && seen.says(&format!("{many} IN, 1 TAKEN OUT")));
        kit.asks_till("Juno's back", ToServer::Cms { req: CmsReq::Cast { key: key.clone(), on: true } }, |s| !s.poker.cast.is_out(&key));
        kit.app.poker.tab = Tab::Floor;
        till(&mut kit, LONG, "me as Juno again", |_, seen| seen.says("Tonight you're Juno"));
    }

    #[test]
    fn whats_wrong_is_a_sentence() {
        assert_eq!(sentence("they need a name"), "They need a name.");
        assert_eq!(sentence("Gary the Shark is somebody else here already: give them a name of their own"), "Gary the Shark is somebody else here already: give them a name of their own.");
        assert_eq!(sentence("Not connected to that server right now."), "Not connected to that server right now.");
        let juno = Own { name: "Juno".into(), ..Default::default() };
        assert_eq!((wanting(&juno, false), wanting(&Own::default(), true), wanting(&juno, true)), (Some("Choose a picture of them first."), Some("Give them a name."), None));
    }
}
