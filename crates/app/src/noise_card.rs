//! The card that says there's noise around you (0.16.27, Blue, Dec 23: "if you detect background noise, let the
//! person know that Pyr is detecting background noise, then recommends Voice Isolation, use your /game-dev skills
//! to make it look amazing").
//!
//! What moves in it is your own microphone, as it sounds now: it comes in on the left with everything there is in
//! it, goes through a fire, and what comes out on the right is what voice isolation would send of that (the
//! engine's `ear` has both). The more there is to burn, the higher the fire. Turned on, the fire sweeps back over
//! all of it, and the noise is gone.
//!
//! It stands on the voice panel, clear of its buttons and the call's, and moves without anything being laid out
//! for it (`eframe::again`).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::epaint::RectShape;
use eframe::egui::{self, Align2, Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::ear::{Lanes, Noise, STAYS};
use pyr_engine::room::Kind;
use pyr_engine::state::AppState;

use crate::app::{Act, PyrApp};
use crate::{icons, theme};

/// How wide it is, where there's room (compact mode's window hasn't).
const W: f32 = 372.0;
const PAD: f32 = 16.0;

fn inside(ctx: &egui::Context) -> f32 {
    W.min(ctx.content_rect().width() - 18.0) - 2.0 * PAD
}
const LANE_H: f32 = 86.0;
/// A bar of the sound and the gap after it, how wide the bar is, and how many moments (10 ms) are in it.
const STEP: f32 = 5.0;
const BAR: f32 = 3.0;
const EACH: u64 = 7;
/// How long it takes to come and to go.
const COMES: f32 = 0.32;
const LEAVES: f32 = 0.24;
/// The fire's lit this long after the card's there (first you see the noise), and has burnt its way to the end of
/// the lane so long after that.
const LIT: f32 = 0.7;
const BURNS: f32 = 0.9;
/// How long it takes it to sweep back over everything once voice isolation's on.
const SWEEPS: f32 = 0.95;

/// What's answered on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// None yet: it's on the window now.
    Seen,
    TurnOn,
    NotNow,
}

/// The card while it's there.
pub struct Card {
    noise: Noise,
    opened: Instant,
    leaving: Option<Instant>,
    stream: Arc<Mutex<Stream>>,
}

/// What it's about, in a few words.
fn says(noise: &Noise) -> (&'static str, &'static str) {
    if noise.on.is_some() {
        return ("Voice Isolation is on", "Now they only hear you.");
    }
    let what = match noise.kind {
        Kind::Steady => "It sounds like a fan or a hum. Voice Isolation takes it out, so your friends only hear you.",
        Kind::Voices => "It sounds like a TV or people talking. Voice Isolation takes them out, so your friends only hear you.",
        Kind::Clatter => "It sounds like typing or clicks. Voice Isolation takes them out, so your friends only hear you.",
        Kind::Other => "There's more than your voice in your microphone. Voice Isolation takes the rest out.",
    };
    ("Pyr hears background noise", what)
}

impl PyrApp {
    pub(crate) fn noise_card(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let now = Instant::now();
        // (The call it's about is the one I'm in. A dialog, or the soundboard, is where it'd be: it waits.)
        let noise = st.noise.filter(|n| st.call.as_ref().is_some_and(|c| c.joined_at == n.call));
        if self.ui.dialog.is_some() || self.soundboard_open() {
            return;
        }
        match (noise, &mut self.noise) {
            (Some(n), Some(c)) if c.noise.call == n.call => (c.noise, c.leaving) = (n, None),
            (Some(n), card) => *card = Some(Card { noise: n, opened: now, leaving: None, stream: Arc::default() }),
            (None, card) => {
                // (It goes the way it came.)
                let going = |c: &mut Card| now - *c.leaving.get_or_insert(now) < Duration::from_secs_f32(LEAVES);
                card.take_if(|c| !going(c));
            }
        }
        let Some(card) = &self.noise else { return };
        self.noise_shows = true;
        let noise = card.noise;
        if noise.seen.is_none() && card.leaving.is_none() {
            acts.push(Act::Noise(Answer::Seen));
        }
        // In from the left, and out by the same way.
        let secs = |t: Instant| (now - t).as_secs_f32();
        let here = ease(secs(card.opened) / COMES) * (1.0 - ease(card.leaving.map_or(0.0, |l| secs(l) / LEAVES)));
        if here < 1.0 {
            ctx.request_repaint();
        }
        let screen = ctx.content_rect();
        // It stands on the voice panel, if that's there, and points to it.
        let panel = self.ui.voice_panel.filter(|(_, pass)| *pass == ctx.cumulative_pass_nr()).map(|(r, _)| r);
        // (0.17.2: with a game open it's under the bar over that, as what else waits for an answer is. At the foot of the page it stood on what the game's played with.)
        let game = self.ui.program_bar.is_some();
        let foot = match panel {
            _ if game => pos2(screen.left() + 84.0, self.ui.under_bar),
            Some(r) => pos2(r.left() + 8.0, r.top() - 12.0),
            None => pos2(screen.left() + 84.0, screen.bottom() - 16.0),
        };
        let pos = pos2(foot.x - (1.0 - here) * 36.0, foot.y);
        let (title, about) = says(&noise);
        let (engine, stream, opened) = (self.engine.clone(), card.stream.clone(), card.opened);
        let mut answer = None;
        let shown = egui::Area::new(egui::Id::new("noise-card")).order(egui::Order::Foreground).pivot(if game { Align2::LEFT_TOP } else { Align2::LEFT_BOTTOM }).fixed_pos(pos).constrain(false).show(ctx, |ui| {
            ui.set_opacity(here);
            let edge = Stroke::new(1.0_f32, theme::EMBER().gamma_multiply(0.6));
            let frame = egui::Frame::new()
                .fill(theme::ELEV())
                .stroke(edge)
                .corner_radius(14)
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(150) })
                .inner_margin(PAD)
                .show(ui, |ui| {
                    let room = inside(ui.ctx());
                    ui.set_width(room);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    header(ui, title, about, noise.on.is_some());
                    ui.add_space(12.0);
                    let (lane, _) = ui.allocate_exact_size(vec2(room, LANE_H), Sense::hover());
                    lane_of(ui.painter(), lane, engine, stream, opened, noise.on);
                    ui.add_space(6.0);
                    names(ui, noise.on.is_some());
                    ui.add_space(12.0);
                    answer = buttons(ui, &noise);
                });
            if panel.is_some() && !game {
                // (The little point under it, over the frame's own edge.)
                let r = frame.response.rect;
                let (x, y) = (r.left() + 27.0, r.bottom() - 1.0);
                let p = [pos2(x - 8.0, y), pos2(x, y + 8.0), pos2(x + 8.0, y)];
                ui.painter().add(Shape::convex_polygon(p.to_vec(), theme::ELEV(), Stroke::NONE));
                ui.painter().line_segment([p[0] + vec2(0.0, 0.5), p[1] + vec2(0.0, 0.5)], edge);
                ui.painter().line_segment([p[1] + vec2(0.0, 0.5), p[2] + vec2(0.0, 0.5)], edge);
            }
        });
        if card.leaving.is_none() {
            acts.extend(answer.map(Act::Noise));
        }
        // (It's over a program that's open inside Pyr too. The others are at the other side of the window: they go under it only where there's no room beside it.)
        let r = shown.response.rect;
        self.ui.over_program.push(crate::plugins::programs::Card { rect: r, round: 14.0 });
        if game && r.right() + 400.0 > screen.right() {
            self.ui.under_bar = self.ui.under_bar.max(r.bottom() + 10.0);
        }
    }

    /// What was answered.
    pub(crate) fn noise_answered(&mut self, what: Answer) {
        match what {
            Answer::Seen => self.engine.noise_seen(),
            Answer::NotNow => self.engine.noise_not_now(),
            Answer::TurnOn => self.engine.noise_turn_on(),
        }
    }

    /// Whether it's there to be seen moving: the window's painted again for that. (Not while it waits behind Settings, or
    /// something fills the screen.)
    pub(crate) fn noise_moves(&self) -> bool {
        self.noise_shows
    }
}

/// A microphone in a warm circle, what's going on, and what about it.
fn header(ui: &mut egui::Ui, title: &str, about: &str, on: bool) {
    let room = inside(ui.ctx());
    let x = 50.0;
    let text = |ui: &egui::Ui, s: &str, font, c, wrap| ui.painter().layout(s.to_string(), font, c, wrap);
    // (A skin's bold letters may be capitals, and wide: as big as fits.)
    let mut size = 16.0;
    let mut head = text(ui, title, theme::bold_font(size), theme::TEXT(), f32::INFINITY);
    while head.size().x > room - x && size > 11.0 {
        size -= 0.5;
        head = text(ui, title, theme::bold_font(size), theme::TEXT(), f32::INFINITY);
    }
    let body = text(ui, about, theme::font(12.5), theme::MUTED(), room - x);
    // (As tall whichever it says: the card doesn't jump when it's turned on.)
    let h = (head.size().y + 3.0 + body.size().y).max(54.0);
    let (r, _) = ui.allocate_exact_size(vec2(room, h), Sense::hover());
    let p = ui.painter();
    let c = pos2(r.left() + 19.0, r.top() + 21.0);
    p.circle_filled(c, 19.0, theme::EMBER().gamma_multiply(0.18));
    if on {
        icons::done(p, Rect::from_center_size(c, vec2(22.0, 22.0)), theme::ONLINE());
    } else {
        icons::mic(p, Rect::from_center_size(c, vec2(21.0, 21.0)), theme::EMBER2(), false);
    }
    // (One line and a circle: the line's beside its middle.)
    let top = r.top() + ((42.0 - head.size().y - 3.0 - body.size().y) / 2.0).max(0.0);
    let under = top + head.size().y + 3.0;
    p.galley(pos2(r.left() + x, top), head, theme::TEXT());
    p.galley(pos2(r.left() + x, under), body, theme::MUTED());
}

/// What each side of the fire is.
fn names(ui: &mut egui::Ui, on: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(inside(ui.ctx()), 14.0), Sense::hover());
    let p = ui.painter();
    if !on {
        p.text(r.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, "Your microphone now", theme::font(11.5), theme::MUTED());
    }
    p.text(r.right_center() - vec2(2.0, 0.0), Align2::RIGHT_CENTER, if on { "What your friends hear" } else { "With Voice Isolation" }, theme::font(11.5), theme::EMBER2());
}

fn buttons(ui: &mut egui::Ui, noise: &Noise) -> Option<Answer> {
    let (r, _) = ui.allocate_exact_size(vec2(inside(ui.ctx()), 36.0), Sense::hover());
    if noise.on.is_some() {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "You can change it any time in Settings, Voice & Video.", theme::font(12.0), theme::MUTED());
        return None;
    }
    let mut answer = None;
    let no = 92.0;
    for (what, x, w, label) in [(Answer::NotNow, 0.0, no, "Not now"), (Answer::TurnOn, no + 8.0, r.width() - no - 8.0, "Turn on Voice Isolation")] {
        let b = Rect::from_min_size(pos2(r.left() + x, r.top()), vec2(w, 34.0));
        let resp = ui.interact(b, egui::Id::new(("noise-card", label)), Sense::click());
        let yes = what == Answer::TurnOn;
        let (fill, ink) = if yes { (theme::EMBER(), theme::on_ember()) } else { (theme::ELEV2(), theme::TEXT()) };
        let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let p = ui.painter();
        if yes && h > 0.0 {
            p.rect_filled(b.expand(2.0 * h), theme::r(11), theme::GLOW().gamma_multiply(0.25 * h));
        }
        p.rect_filled(b, theme::r(9), theme::mix(fill, Color32::WHITE, 0.10 * h));
        // (As big as fits, again.)
        let mut size = 13.5;
        while size > 9.0 && p.layout_no_wrap(label.into(), theme::bold_font(size), ink).size().x > w - 14.0 {
            size -= 0.5;
        }
        p.text(b.center(), Align2::CENTER_CENTER, label, theme::bold_font(size), ink);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            answer = Some(what);
        }
    }
    // How long it stays.
    let (seen, color) = (noise.seen, theme::EMBER().gamma_multiply(0.6 * ui.painter().opacity()));
    let line = Rect::from_min_size(pos2(r.left(), r.bottom() + 6.0), vec2(r.width(), 2.0));
    ui.painter().add(eframe::again::live(line, move || {
        let left = seen.map_or(1.0, |s| 1.0 - s.elapsed().as_secs_f32() / STAYS.as_secs_f32()).clamp(0.0, 1.0);
        RectShape::filled(line.with_max_x(line.left() + line.width() * left), 1.0, color).into()
    }));
    answer
}

/// From 0 to 1: quickly at first, then coming to rest.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// 0 up to `a`, 1 from `b` on, and smoothly from one to the other.
fn between(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy)]
struct Colors {
    noise: Color32,
    core: Color32,
    tip: Color32,
    glow: Color32,
    line: Color32,
}

/// The sound's bars, and the fire they go through.
#[derive(Default)]
struct Stream {
    /// The last there was of it: it's still there while the card goes.
    lanes: Lanes,
    drawn: Option<Instant>,
    /// Which moment's at the left now. (Moments come a few at a time: it goes on evenly, and keeps up with them.)
    head: f64,
    /// How much there is to burn (0 to 1).
    burning: f32,
    /// How long the fire has burnt, faster the higher it is.
    fire: f32,
    sparks: Vec<Spark>,
    seed: u32,
}

#[derive(Clone, Copy)]
struct Spark {
    at: Pos2,
    v: egui::Vec2,
    age: f32,
    life: f32,
    size: f32,
}

fn lane_of(p: &egui::Painter, lane: Rect, engine: Arc<Engine>, stream: Arc<Mutex<Stream>>, opened: Instant, on: Option<Instant>) {
    let round = theme::r(10);
    p.rect_filled(lane, round, theme::STAGE());
    let c = Colors { noise: theme::readable(theme::DIM(), theme::STAGE(), 3.0), core: theme::EMBER(), tip: theme::EMBER2(), glow: theme::GLOW(), line: theme::DIM() };
    let seen = p.opacity();
    // (Its sparks fly out of it a little.)
    let around = lane.expand2(vec2(4.0, 20.0));
    p.with_clip_rect(around.intersect(p.clip_rect())).add(eframe::again::live(around, move || {
        let now = Instant::now();
        let mut s = stream.lock().unwrap_or_else(|e| e.into_inner());
        let lanes = engine.noise_lanes().unwrap_or_else(|| std::mem::take(&mut s.lanes));
        let mut shape = Shape::Vec(s.draw(lane, &lanes, &c, now, (now - opened).as_secs_f32(), on.map(|t| (now - t).as_secs_f32())));
        s.lanes = lanes;
        if seen < 1.0 {
            egui::epaint::shape_transform::adjust_colors(&mut shape, move |c| *c = c.gamma_multiply(seen));
        }
        shape
    }));
}

/// How tall a bar is for a sound that loud (dBFS), against how loud you talk: 0 to 1.
fn height(db: f32, you: f32) -> f32 {
    ((db - you + 36.0) / 48.0).clamp(0.0, 1.0)
}

impl Stream {
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        if self.seed == 0 {
            self.seed = 0x9e37_79b9;
        }
        self.seed as f32 / u32::MAX as f32
    }

    /// The lane as it is `age` seconds after the card opened, and `on` after voice isolation was turned on.
    fn draw(&mut self, lane: Rect, lanes: &Lanes, c: &Colors, now: Instant, age: f32, on: Option<f32>) -> Vec<Shape> {
        let mut out = Vec::new();
        let dt = self.drawn.map_or(0.0, |d| (now - d).as_secs_f32()).min(0.1);
        self.drawn = Some(now);
        // Even as the sound comes in fits and starts: a little behind it, and closing in.
        let to = lanes.n as f64 - 4.0;
        self.head += f64::from(dt) * 100.0;
        if (to - self.head).abs() > 40.0 {
            self.head = to;
        }
        self.head += (to - self.head) * f64::from((dt * 3.0).min(1.0));

        let inner = lane.shrink2(vec2(9.0, 8.0));
        let (left, right, mid) = (inner.left(), inner.right(), inner.center().y);
        let half = inner.height() / 2.0;
        // Where the fire is, how strong, and how far to its right the noise is burnt already.
        let sweep = on.map_or(0.0, |s| between(0.0, SWEEPS, s));
        let fire = inner.center().x + (left - 26.0 - inner.center().x) * sweep;
        let heat = between(LIT - 0.25, LIT + 0.15, age) * (1.0 - on.map_or(0.0, |s| between(SWEEPS * 0.8, SWEEPS * 1.2, s)));
        let burnt = if on.is_some() { right + 40.0 } else { fire + (right + 40.0 - fire) * ease((age - LIT) / BURNS) };
        let gone = |x: f32| between(fire - 7.0, fire + 8.0, x) * (1.0 - between(burnt - 16.0, burnt, x)) * f32::from(u8::from(age > LIT - 0.25 || on.is_some()));

        // The line it all lies on.
        out.push(Shape::line_segment([pos2(left, mid), pos2(right, mid)], Stroke::new(1.0_f32, c.line.gamma_multiply(0.35))));
        // The bars, from the latest, on the left, to the oldest.
        let you = lanes.you.unwrap_or(-28.0);
        let (px, len) = (STEP / EACH as f32, lanes.last.len() as i64);
        let (mut near, mut to_burn) = (0.0f32, 0.0f32);
        let mut k = (self.head / EACH as f64).floor() as i64;
        while k >= 0 {
            let x = left + (self.head - (k as f64 * EACH as f64 + EACH as f64 / 2.0)) as f32 * px;
            if x > right {
                break;
            }
            let (mut before, mut after) = (-100.0f32, -100.0f32);
            for m in k * EACH as i64..(k + 1) * EACH as i64 {
                if let Some(t) = usize::try_from(len - (lanes.n as i64 - m)).ok().and_then(|i| lanes.last.get(i)) {
                    (before, after) = (before.max(t.before), after.max(t.after));
                }
            }
            k -= 1;
            let (raw, clean) = (height(before, you), height(after, you));
            if (x - fire).abs() < 24.0 {
                near += 1.0;
                to_burn += (raw - clean).max(0.0);
            }
            let g = gone(x);
            let v = raw + (clean - raw) * g;
            let h = (v * half).max(1.0);
            // (They come and go at the ends.)
            let there = between(left - 2.0, left + 14.0, x) * (1.0 - between(right - 14.0, right + 2.0, x));
            let bar = Rect::from_min_max(pos2(x - BAR / 2.0, mid - h), pos2(x + BAR / 2.0, mid + h));
            let voice = theme::mix(c.core, c.tip, (v * 1.3).min(1.0));
            if g > 0.5 && v > 0.08 {
                out.push(RectShape::filled(bar.expand(1.8), CornerRadius::same(3), c.glow.gamma_multiply(0.26 * (g - 0.5) * 2.0 * there)).into());
            }
            let color = if v < 0.03 { theme::mix(c.noise, c.core, g).gamma_multiply(0.55) } else { theme::mix(c.noise, voice, g) };
            out.push(RectShape::filled(bar, CornerRadius::same(2), color.gamma_multiply(there)).into());
        }
        let much = (to_burn / near.max(1.0) * 2.2).clamp(0.0, 1.0) + if (0.01..0.99).contains(&sweep) { 0.7 } else { 0.0 };
        self.burning += (much - self.burning) * (1.0 - (-dt / 0.16).exp());
        self.fire += dt * (0.85 + 0.5 * self.burning);
        if heat > 0.0 {
            self.burn(&mut out, lane, fire, heat, 1.0 - between(0.0, 0.12, sweep), dt, c);
        }
        self.fly(&mut out, dt, c);
        out
    }

    /// The fire, on its logs till it sweeps off them, and the sparks it throws up.
    fn burn(&mut self, out: &mut Vec<Shape>, lane: Rect, x: f32, heat: f32, wood: f32, dt: f32, c: &Colors) {
        let b = self.burning.min(1.4);
        let foot = pos2(x, lane.bottom() - 3.0);
        let (h, w) = (lane.height() * (0.80 + 0.26 * b), 11.0 + 5.0 * b);
        // Its light on what's around it, brighter in the flicker.
        let flicker = 1.0 + 0.10 * wobble(self.fire * 9.0);
        light(out, pos2(x, lane.bottom() - h * 0.42), vec2(46.0 + 22.0 * b, h * 0.75), c.glow.gamma_multiply((0.30 + 0.16 * b) * heat * flicker));
        // Two little ones beside it, and it, from the deepest color in.
        let (deep, warm, bright) = (c.core.gamma_multiply(0.86), theme::mix(c.core, c.tip, 0.7), theme::mix(c.tip, Color32::WHITE, 0.6));
        for (dx, tall, wide, color, seed) in [(-0.95, 0.50, 0.55, deep, 5.1f32), (0.95, 0.44, 0.55, deep, 8.3), (-0.8, 0.30, 0.34, warm, 5.6), (0.8, 0.27, 0.34, warm, 8.9), (0.0, 1.0, 1.0, deep, 0.0), (0.0, 0.76, 0.68, warm, 1.7), (0.0, 0.46, 0.38, bright, 3.9)] {
            tongue(out, foot + vec2(dx * w, 0.0), h * tall * (0.35 + 0.65 * heat), w * wide, self.fire, seed, color.gamma_multiply(heat));
        }
        if wood > 0.0 {
            for (turn, color) in [(0.20f32, Color32::from_rgb(0x5d, 0x39, 0x23)), (-0.20, Color32::from_rgb(0x7d, 0x4e, 0x2f))] {
                log(out, pos2(x, lane.bottom() - 6.5), turn, color, heat * wood);
            }
        }
        let mut more = dt * (9.0 + 70.0 * b * b) * heat;
        while more > 0.0 && self.sparks.len() < 90 {
            if self.random() < more {
                let [a, y, v, s, l, z] = std::array::from_fn(|_| self.random());
                self.sparks.push(Spark {
                    at: pos2(x + (a - 0.5) * w * 1.6, lane.bottom() - h * (0.25 + 0.6 * y)),
                    v: vec2((v - 0.42) * 46.0, -(34.0 + 58.0 * s)),
                    age: 0.0,
                    life: 0.45 + 0.6 * l,
                    size: 0.7 + 1.0 * z,
                });
            }
            more -= 1.0;
        }
    }

    fn fly(&mut self, out: &mut Vec<Shape>, dt: f32, c: &Colors) {
        self.sparks.retain_mut(|s| {
            s.age += dt;
            // (Swaying up, slower and slower.)
            s.v *= 1.0 - 1.3 * dt;
            s.at += (s.v + vec2(12.0 * wobble(s.age * 11.0 + s.life * 40.0), 0.0)) * dt;
            let left = 1.0 - s.age / s.life;
            if left <= 0.0 {
                return false;
            }
            let color = theme::mix(c.core, theme::mix(c.tip, Color32::WHITE, 0.5), left);
            out.push(Shape::circle_filled(s.at, s.size * 2.6, c.glow.gamma_multiply(0.20 * left)));
            out.push(Shape::circle_filled(s.at, s.size, color.gamma_multiply(left.min(0.5) * 2.0)));
            true
        });
    }
}

/// Up and down between -1 and 1, never twice the same way.
fn wobble(x: f32) -> f32 {
    (x.sin() + 0.5 * (2.3 * x + 1.3).sin() + 0.25 * (4.1 * x + 0.7).sin()) / 1.75
}

/// One tongue of the fire: from its foot, `w` to each side where it's widest, up to a point that sways.
fn tongue(out: &mut Vec<Shape>, foot: Pos2, h: f32, w: f32, t: f32, seed: f32, color: Color32) {
    const N: usize = 20;
    let mut m = Mesh::default();
    for i in 0..=N {
        let y = i as f32 / N as f32;
        // Narrow at the foot, widest a quarter of the way up, and to a point from there.
        let wide = if y < 0.25 { 0.55 + 0.45 * between(0.0, 0.25, y) } else { ((1.0 - y) / 0.75).powf(0.85) };
        let half = w * wide * (1.0 + 0.24 * wobble(y * 5.0 - t * 7.0 + seed));
        let x = foot.x + w * 0.62 * y * wobble(y * 2.6 - t * 4.2 + seed * 2.0);
        let at = |dx: f32| pos2(x + dx, foot.y - y * h);
        let c = color.gamma_multiply((1.0 - y.powf(2.6)) * between(-0.06, 0.05, y));
        // (Soft at the edges.)
        let soft = 2.6;
        for (dx, c) in [(-half - soft, Color32::TRANSPARENT), (-half * 0.8, c), (half * 0.8, c), (half + soft, Color32::TRANSPARENT)] {
            m.colored_vertex(at(dx), c);
        }
        if i > 0 {
            let k = (4 * i) as u32;
            for j in 0..3 {
                m.add_triangle(k + j - 4, k + j - 3, k + j);
                m.add_triangle(k + j - 3, k + j, k + j + 1);
            }
        }
    }
    out.push(Shape::mesh(m));
}

/// A log at the fire's foot, `turn` askew.
fn log(out: &mut Vec<Shape>, at: Pos2, turn: f32, color: Color32, seen: f32) {
    let (s, c) = turn.sin_cos();
    let put = |x: f32, y: f32| at + vec2(x * c - y * s, x * s + y * c);
    let ends = [-15.0f32, 15.0];
    out.push(Shape::line_segment(ends.map(|x| put(x, 0.0)), Stroke::new(5.4_f32, color.gamma_multiply(seen))));
    // (Lit from above, and cut at the ends.)
    out.push(Shape::line_segment(ends.map(|x| put(x * 0.9, -1.5)), Stroke::new(1.2_f32, theme::mix(color, Color32::from_rgb(0xff, 0xc2, 0x7a), 0.45).gamma_multiply(seen))));
    for x in ends {
        out.push(Shape::circle_filled(put(x, 0.0), 2.8, theme::mix(color, Color32::from_rgb(0xe8, 0xb8, 0x82), 0.55).gamma_multiply(seen)));
    }
}

/// A soft light, brightest in the middle.
fn light(out: &mut Vec<Shape>, at: Pos2, r: egui::Vec2, color: Color32) {
    const N: u32 = 28;
    let mut m = Mesh::default();
    m.colored_vertex(at, color);
    for ring in 1..=4u32 {
        let f = ring as f32 / 4.0;
        let c = color.gamma_multiply((1.0 - f).powi(2));
        for i in 0..N {
            let (s, cos) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(at + vec2(cos * r.x, s * r.y) * f, c);
        }
        for i in 0..N {
            let (a, b) = (1 + (ring - 1) * N + i, 1 + (ring - 1) * N + (i + 1) % N);
            if ring == 1 {
                m.add_triangle(0, a, b);
            } else {
                m.add_triangle(a - N, b - N, a);
                m.add_triangle(b - N, a, b);
            }
        }
    }
    out.push(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_engine::room::Tried;

    /// The bars that are drawn: where, and how tall (points).
    fn bars(shapes: &[Shape]) -> Vec<(f32, f32)> {
        let bar = |s: &Shape| match s {
            Shape::Rect(r) if (r.rect.width() - BAR).abs() < 0.1 => Some((r.rect.center().x, r.rect.height())),
            _ => None,
        };
        shapes.iter().filter_map(bar).collect()
    }

    /// What's shown is what the microphone and voice isolation gave: a fan all along on the left of the fire, and on
    /// the right nothing but the voice that was in it. Before the fire's lit it's all as it came in; once voice
    /// isolation's on and the fire's gone over it, all of it is as it goes out.
    #[test]
    fn the_noise_goes_in_and_only_the_voice_comes_out() {
        let c = Colors { noise: Color32::GRAY, core: Color32::RED, tip: Color32::GOLD, glow: Color32::GOLD, line: Color32::GRAY };
        let lane = Rect::from_min_size(pos2(100.0, 50.0), vec2(W - 2.0 * PAD, LANE_H));
        let fire = lane.center().x;
        // (A second and a half of talking, and as long a pause, over and over.)
        let talks = |n: u64| n % 300 < 150;
        let mut lanes = Lanes { you: Some(-28.0), ..Default::default() };
        for n in 0..500 {
            lanes.last.push_back(if talks(n) { Tried { before: -24.0, after: -25.0 } } else { Tried { before: -46.0, after: -100.0 } });
        }
        lanes.n = 500;
        let t = Instant::now();
        let at = |age: f32, on: Option<f32>| bars(&Stream::default().draw(lane, &lanes, &c, t, age, on));
        let fan = height(-46.0, -28.0) * (LANE_H - 16.0);
        assert!(fan > 14.0);

        let first = at(0.1, None);
        assert!(first.len() > 55 && first.iter().all(|(_, h)| *h >= fan - 0.1), "{first:?}");
        let then = at(LIT + BURNS + 0.1, None);
        let (left, right): (Vec<_>, Vec<_>) = then.iter().filter(|(x, _)| (x - fire).abs() > 12.0).partition(|(x, _)| *x < fire);
        assert!(left.iter().all(|(_, h)| *h >= fan - 0.1), "{left:?}");
        let (voice, calm): (Vec<_>, Vec<_>) = right.iter().partition(|(_, h)| *h > fan * 1.5);
        assert!(voice.len() > 8 && calm.len() > 8 && calm.iter().filter(|(_, h)| *h > 2.1).count() <= 2, "{right:?}");
        let on = at(5.0, Some(SWEEPS + 0.2));
        assert!(on.iter().filter(|(_, h)| (2.1..fan * 1.5).contains(h)).count() <= 2, "{on:?}");
        assert!(on.iter().filter(|(_, h)| *h <= 2.1).count() > 20);

        // Nothing heard yet, or no more: just the line.
        assert!(bars(&Stream::default().draw(lane, &Lanes::default(), &c, t, 1.0, None)).iter().all(|(_, h)| *h <= 2.1));
    }

    /// Whatever it hears, it says what that is and what'd help; and it names no names.
    #[test]
    fn it_says_what_it_hears_and_what_helps() {
        let mut n = Noise { call: Instant::now(), kind: Kind::Steady, seen: None, on: None };
        for kind in [Kind::Steady, Kind::Voices, Kind::Clatter, Kind::Other] {
            n.kind = kind;
            let (title, about) = says(&n);
            assert!(title.contains("background noise") && about.contains("Voice Isolation"));
        }
        n.on = Some(Instant::now());
        assert_eq!(says(&n).0, "Voice Isolation is on");
    }
}
