//! Bomb Pots (Flash Pots until 0.13.4) at the app: the card in the sit & gos (play one for 100 to
//! 100,000 chips), the prize wheel spinning at the table, the fuse burning down, and the bang.
//!
//! The server keeps the time (Unix ms): when the wheel was spun and when the bomb goes off. The
//! app draws from those, so everyone at the table sees the same wheel and the same fuse.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::net::{ToServer, TourneyId, TourneyPhase, TourneyView};
use pyr_poker::tourney::{BOMB_BUY_INS, BOMB_FUSE_MS, BOMB_SEATS, BOMB_WAIT_MS, MULTIPLIERS, SMALL_BOMB_BUY_INS, WHEEL_MS};

use super::cards::chips_text;
use crate::app::PyrApp;
use crate::casino::{col, ease_out, glow_text, look, pics, radial, rise};
use crate::theme;

const TAU: f32 = std::f32::consts::TAU;
/// The wheel's segments, clockwise from the top: mostly 3s, the big ones few (the odds are the
/// server's; this is the picture).
const WHEEL: [u32; 16] = [3, 5, 3, 8, 3, 15, 3, 5, 3, 40, 3, 8, 3, 150, 5, 1000];
/// How long the wheel turns at the least (an older server leaves five seconds for the wheel);
/// it comes in for this long first.
const SPIN_S: f32 = 3.2;
const INTRO_S: f32 = 0.55;
/// The bang, then the warning stays.
const BOOM_S: f32 = 3.0;
/// The winner's moment after the last hand: the crown win (0.13.4), timed off films of 0.13.28's
/// (it fades out over its last 0.3 s).
const FINALE_S: f32 = 12.4;
const FINALE_OUT_S: f32 = 0.3;
/// A moment before it, to see the last hand's board and who took it (0.13.28's starts 2 s after
/// 0.13.0's, filmed side by side on the same game).
const FINALE_BEAT_S: f32 = 4.4;

/// What's been played for each Bomb Pot: the wheel (its start, the peg under the pointer and
/// when a click was last heard, the landing), the fuse's hiss, the last second ticked, the bang
/// (and when it was first seen), and the winner's moment (seen it being played; when it began;
/// dismissed).
#[derive(Default, Clone, Copy)]
pub struct BombFx {
    wheel: bool,
    seg: Option<usize>,
    clicked: Option<Instant>,
    landed: bool,
    counted: bool,
    /// When its fuse was last seen burning here (or its wheel turning): the bang's for whoever was there.
    burnt: Option<Instant>,
    fuse: bool,
    tick: u64,
    boom: Option<Instant>,
    running: bool,
    finale: Option<Instant>,
    finale_done: bool,
    finale_sounded: bool,
    finale_counted: bool,
}

impl BombFx {
    /// It's gone off: whether that's seen and heard here. It is by whoever was watching it burn till then, and by nobody who opens its table minutes later, on another page or with
    /// Pyr started again, or who saw it lit, went to the lobby and is back. (Not by any clock: the news of it waits for the board of a hand everybody's all in on, eight seconds
    /// nearly, and a PC's own clock may be some seconds off.)
    fn bangs(&self, now: Instant) -> bool {
        self.boom.is_some() || self.burnt.is_some_and(|t| now.duration_since(t) < Duration::from_secs(2))
    }
}

pub type BombSounds = HashMap<TourneyId, BombFx>;

fn wall() -> u64 {
    pyr_proto::now_ms().max(0) as u64
}

/// Its prize multiplier, once the wheel's stopped on it, `now` by the house's clock. (It was on the lobby's card, and all over the tournament's own page, with the
/// wheel still turning at the table beside them. 0.16.32.)
pub(super) fn picked(v: &TourneyView, now: u64) -> Option<u32> {
    let b = v.bomb?;
    let m = b.multiplier?;
    // (Once a hand's been dealt it's stopped, whatever my PC's clock says: one that's well behind, with Pyr started again since, had it turning for minutes.)
    let dealt = b.exploded || v.phase != TourneyPhase::Running || v.entrants.iter().any(|e| e.chips != v.rules.stack);
    let turning = !dealt && Wheel::of(v).is_some_and(|w| now.saturating_sub(w.spun_ms) as f32 / 1000.0 < INTRO_S + w.spins());
    (!turning).then_some(m)
}

/// How big `glow_text`'s to say something so it's no wider than `room`: `size`, if that's no wider. (Whoever won's name goes in it: "THE BOUNTY HUNTER WINS!" was cut
/// off at both ends with two pages side by side.)
fn fitting(p: &egui::Painter, text: &str, size: f32, room: f32) -> f32 {
    let wide = p.layout_no_wrap(text.to_string(), crate::casino::said_font(text, theme::bold_font(size)), Color32::WHITE).size().x;
    size * (room / wide.max(1.0)).min(1.0)
}

/// A multiplier's color on the wheel.
fn seg_color(m: u32) -> Color32 {
    match m {
        3 => Color32::from_rgb(0x24, 0x3a, 0x7a),
        5 => Color32::from_rgb(0x1c, 0x6a, 0x7a),
        8 => Color32::from_rgb(0x1f, 0x7a, 0x48),
        15 => Color32::from_rgb(0x6a, 0x2a, 0x9a),
        40 => Color32::from_rgb(0xd0, 0x6a, 0x14),
        150 => Color32::from_rgb(0xc0, 0x1c, 0x2e),
        _ => Color32::from_rgb(0xe0, 0xa8, 0x20),
    }
}

/// A cartoon bomb: a black ball with a shine, its cap, and a fuse (lit: sparking, with
/// `left` of it to burn, from 1 to 0).
pub fn bomb_icon(p: &egui::Painter, c: Pos2, r: f32, t: f32, lit: bool, left: f32) {
    p.circle_filled(c + vec2(r * 0.1, r * 0.16), r, Color32::from_black_alpha(90));
    // The ball, lit from the top left: light at that point, dark round the edge.
    let light = c - vec2(r * 0.35, r * 0.35);
    let mut m = egui::Mesh::default();
    m.colored_vertex(light, Color32::from_rgb(0x6a, 0x6a, 0x78));
    let n = 48;
    for i in 0..=n {
        let a = i as f32 / n as f32 * TAU;
        m.colored_vertex(c + vec2(a.cos(), a.sin()) * r, Color32::from_rgb(0x0e, 0x0e, 0x12));
    }
    for i in 1..=n as u32 {
        m.add_triangle(0, i, i + 1);
    }
    p.add(Shape::mesh(m));
    p.circle_stroke(c, r, Stroke::new(1.0f32, Color32::from_rgb(0x08, 0x08, 0x0a)));
    p.circle_filled(c + vec2(-r * 0.36, -r * 0.38), r * 0.2, Color32::from_white_alpha(70));
    p.circle_filled(c + vec2(-r * 0.2, -r * 0.52), r * 0.08, Color32::from_white_alpha(110));
    // The cap.
    let a = -0.85f32;
    let neck = c + vec2(a.cos(), a.sin()) * r * 0.92;
    let (ux, uy) = (vec2(a.cos(), a.sin()), vec2(-a.sin(), a.cos()));
    let cap = [neck - uy * r * 0.26, neck + uy * r * 0.26, neck + uy * r * 0.26 + ux * r * 0.3, neck - uy * r * 0.26 + ux * r * 0.3];
    p.add(Shape::convex_polygon(cap.to_vec(), Color32::from_rgb(0x70, 0x70, 0x7a), Stroke::new(1.0f32, Color32::from_rgb(0x30, 0x30, 0x36))));
    // The fuse: a curl from the cap, as much of it as is left.
    let base = neck + ux * r * 0.3;
    let n = 16;
    let shown = ((n as f32) * left.clamp(0.06, 1.0)).ceil() as usize;
    let pts: Vec<Pos2> = (0..=shown)
        .map(|i| {
            let k = i as f32 / n as f32;
            base + vec2(k * r * 0.75, -k * r * 0.55) + vec2(0.0, -(k * std::f32::consts::PI).sin() * r * 0.28)
        })
        .collect();
    p.add(Shape::line(pts.clone(), Stroke::new((r * 0.1).max(1.5), Color32::from_rgb(0xc8, 0xa8, 0x70))));
    if lit && let Some(tip) = pts.last() {
        let flick = 0.75 + 0.25 * (t * 31.0).sin().abs();
        radial(p, *tip, r * 0.55 * flick, Color32::from_rgba_unmultiplied(0xff, 0xc0, 0x40, 200), Color32::TRANSPARENT);
        for k in 0..7 {
            let ang = k as f32 / 7.0 * TAU + t * 9.0;
            let len = r * (0.22 + 0.18 * ((t * 23.0 + k as f32 * 1.7).sin().abs()));
            p.line_segment([*tip, *tip + vec2(ang.cos(), ang.sin()) * len], Stroke::new(1.5f32, Color32::from_rgb(0xff, 0xe0, 0x80)));
        }
        p.circle_filled(*tip, r * 0.1, Color32::WHITE);
    }
}

/// Where things are on the wheel's pictures, of its rim's half: how wide each picture is, where the slices begin and end, the bulbs (the first at the top),
/// the pointer's pivot, how far under that its picture's middle is, and the end of the bomb's fuse.
const DISK: f32 = 1.72;
const RIM: f32 = 2.04;
const HUB: f32 = 0.48;
const POINTER: f32 = 0.24;
const SLICES: (f32, f32) = (0.216, 0.788);
const BULB: f32 = 0.912;
const BULBS: usize = 32;
const PIVOT: f32 = 0.985;
const HANGS: f32 = 0.090;
const FUSE: egui::Vec2 = vec2(0.1498, -0.1053);

/// The wheel's pictures, asked for before they're wanted: it comes in all at once, or not at all. Whether they're all there.
fn wheel_ready(ctx: &egui::Context) -> bool {
    ["bombwheel-disk", "bombwheel-rim", "bombwheel-hub", "bombwheel-pointer"].iter().fold(true, |all, name| pics::tex(ctx, name, 1024).is_some() && all)
}

/// A piece of a ring round `c`, from `inner` to `outer` out and from angle `from` on, `wide` round: `colour` at so far out (0 to 1) and so far round.
fn ring_piece(p: &egui::Painter, c: Pos2, (inner, outer): (f32, f32), from: f32, wide: f32, (rows, steps): (u32, u32), colour: impl Fn(f32, f32) -> Color32) {
    let mut m = egui::Mesh::default();
    for j in 0..=rows {
        let out = j as f32 / rows as f32;
        for i in 0..=steps {
            let along = i as f32 / steps as f32;
            let (y, x) = (from + wide * along).sin_cos();
            m.colored_vertex(c + vec2(x, y) * egui::lerp(inner..=outer, out), colour(out, along));
        }
    }
    let across = steps + 1;
    for j in 0..rows {
        for i in 0..steps {
            let q = j * across + i;
            m.add_triangle(q, q + 1, q + across);
            m.add_triangle(q + 1, q + across + 1, q + across);
        }
    }
    p.add(Shape::mesh(m));
}

/// The prize wheel at `angle`, centered on `c`, its rim `r` out: `swept` is how far it's turned since the frame before, which it's drawn all the way along
/// (as a camera has it: a wheel this fast drawn where it is alone stands still, or goes backwards). The slice `lit` shining and the others in the dark,
/// `since` when; the lights round its rim chasing (`spinning`) or flashing; its pointer kicked aside by the pegs as they pass (`flap`, 0 to 1).
#[allow(clippy::too_many_arguments)]
fn prize_wheel(p: &egui::Painter, c: Pos2, r: f32, angle: f32, swept: f32, lit: Option<(usize, f32)>, t: f32, spinning: bool, flap: f32) {
    let ctx = p.ctx().clone();
    // It stands off the page.
    radial(p, c + vec2(0.0, r * 0.08), r * 1.24, Color32::from_black_alpha(235), Color32::TRANSPARENT);
    let n = ((swept.abs() / 0.011).ceil() as usize).clamp(1, 10);
    for i in 0..n {
        // (Each a little less solid than the one before: together, as if they'd all been there as long.)
        art(p, &ctx, "bombwheel-disk", c, r * DISK, angle - swept * i as f32 / n as f32, Color32::WHITE.gamma_multiply(1.0 / (i + 1) as f32));
    }
    let seg = TAU / WHEEL.len() as f32;
    let slices = (r * SLICES.0, r * SLICES.1);
    if let Some((won, since)) = lit {
        let k = rise::sm(since / 0.30);
        let a0 = |i: usize| angle + i as f32 * seg - TAU / 4.0;
        for i in (0..WHEEL.len()).filter(|i| *i != won) {
            ring_piece(p, c, slices, a0(i), seg, (1, 6), |_, _| Color32::from_black_alpha((150.0 * k) as u8));
        }
        // (Bright at once, and then breathing.)
        let beat = 0.13 + 0.55 * (1.0 - since / 0.45).max(0.0).powi(2) + 0.10 * (since * 5.0).sin().max(0.0);
        ring_piece(p, c, slices, a0(won), seg, (3, 6), |out, along| rise::lit(Color32::from_rgb(255, 246, 222), beat * k * (0.45 + 0.55 * out) * (0.6 + 0.4 * (along * std::f32::consts::PI).sin())));
        for side in [a0(won), a0(won) + seg] {
            ring_piece(p, c, slices, side - 0.022, 0.044, (1, 2), |_, along| rise::lit(Color32::from_rgb(255, 222, 140), if along == 0.5 { 0.9 * k } else { 0.0 }));
        }
    }
    // The light on its glass stays where it is as it turns.
    ring_piece(p, c, (r * 0.26, r * 0.80), TAU * 0.515, TAU * 0.23, (4, 18), |out, along| {
        let soft = |x: f32| (x * std::f32::consts::PI).sin().max(0.0);
        rise::lit(Color32::from_rgb(255, 248, 236), 0.115 * soft(out).powf(0.8) * soft(along).powi(2))
    });
    radial(p, c + vec2(r * 0.014, r * 0.026), r * 0.32, Color32::from_black_alpha(190), Color32::TRANSPARENT);
    art(p, &ctx, "bombwheel-rim", c, r * RIM, 0.0, Color32::WHITE);
    let glow = match lit {
        Some((i, _)) if !spinning => crate::casino::mix(seg_color(WHEEL[i]), Color32::from_rgb(255, 236, 190), 0.45),
        _ => Color32::from_rgb(255, 190, 84),
    };
    for b in 0..BULBS {
        let (x, y) = (b as f32 / BULBS as f32 * TAU).sin_cos();
        let at = c + vec2(x, -y) * r * BULB;
        let on = if spinning { (BULBS + b - (t * 16.0) as usize % BULBS) % 4 < 2 } else if lit.is_some() { (t * 6.0) as usize % 2 == b % 2 } else { true };
        if on {
            radial(p, at, r * 0.066, rise::lit(glow, 0.62), Color32::TRANSPARENT);
            radial(p, at, r * 0.021, rise::lit(Color32::from_rgb(255, 244, 214), 0.85), rise::lit(glow, 0.30));
        } else {
            p.circle_filled(at, r * 0.017, Color32::from_black_alpha(96));
        }
    }
    art(p, &ctx, "bombwheel-hub", c, r * HUB, 0.0, Color32::WHITE);
    fuse_sparks(p, c + FUSE * r, r * 0.12, t);
    // The pointer, at the top, on its pivot: kicked aside by each peg as it passes.
    let pivot = c - vec2(0.0, r * PIVOT);
    let tilt = -flap * 0.42;
    let mid = pivot + vec2(-tilt.sin(), tilt.cos()) * r * HANGS;
    art(p, &ctx, "bombwheel-pointer", mid + vec2(r * 0.012, r * 0.024), r * POINTER, tilt, Color32::from_black_alpha(120));
    art(p, &ctx, "bombwheel-pointer", mid, r * POINTER, tilt, Color32::WHITE);
}

/// What flies off a lit fuse's end, `r` far.
fn fuse_sparks(p: &egui::Painter, tip: Pos2, r: f32, t: f32) {
    let flick = 0.78 + 0.22 * (t * 31.0).sin().abs();
    radial(p, tip, r * 1.5 * flick, rise::lit(Color32::from_rgb(255, 150, 50), 0.60), Color32::TRANSPARENT);
    radial(p, tip, r * 0.55 * flick, rise::lit(Color32::from_rgb(255, 240, 200), 0.95), Color32::TRANSPARENT);
    for i in 0..12u32 {
        // (Each its own way, its own while, again and again.)
        let every = 0.26 + 0.22 * h01(i, 41);
        let k = (t / every + h01(i, 43)).fract();
        let turn = (h01(i, 47) + (t / every + h01(i, 43)).floor() * 0.381).fract() * TAU;
        let way = vec2(turn.cos(), turn.sin());
        let at = |k: f32| tip + way * r * (0.2 + 1.15 * ease_out(k)) + vec2(0.0, r * 0.5 * k * k);
        p.line_segment([at((k - 0.16).max(0.0)), at(k)], Stroke::new((r * 0.075).max(1.0) * (1.0 - 0.6 * k), rise::lit(Color32::from_rgb(255, 214, 120), 0.95 * (1.0 - k))));
    }
}

/// How long after it's landed the prize has been counted.
const COUNTED_S: f32 = 1.7;

/// A spin of the prize wheel: what it gives and when it was spun, what it cost to play, and how long there is before the first hand (seconds).
pub struct Wheel {
    pub multiplier: u32,
    pub spun_ms: u64,
    pub buy_in: u64,
    pub prize: u64,
    pub window: f32,
}

impl Wheel {
    /// A Bomb Pot's, once it's been spun.
    fn of(v: &TourneyView) -> Option<Wheel> {
        let b = v.bomb?;
        let (multiplier, spun_ms) = (b.multiplier?, b.spun_ms?);
        // (The first hand comes when the wheel's window is over.)
        let window = b.goes_off_ms.map(|g| g.saturating_sub(b.fuse_ms).saturating_sub(spun_ms) as f32 / 1000.0).unwrap_or(WHEEL_MS as f32 / 1000.0).clamp(4.0, 12.0);
        Some(Wheel { multiplier, spun_ms, buy_in: v.rules.buy_in, prize: v.prize_pool, window })
    }

    /// How long it turns.
    pub fn spins(&self) -> f32 {
        (self.window - INTRO_S - 3.2).max(SPIN_S)
    }

    /// It, `since` seconds after it was spun, on a page (`area`, the table's bar along its top): it comes in big over the table, spins, slows to a creep over
    /// the last pegs (its pointer kicked aside by each), rocks to a stop, and the prize it landed on bursts out, counting up. (`t`: the clock its lights go
    /// by; `frame`: how long since it was last drawn.)
    pub fn draw(&self, p: &egui::Painter, area: Rect, since: f32, t: f32, frame: f32) {
        let m = self.multiplier;
        let mut p = p.clone();
        p.set_opacity(p.opacity() * ((self.window + 0.6 - since) / 0.9).clamp(0.0, 1.0) * (since / 0.3).clamp(0.0, 1.0));
        let s = since - INTRO_S;
        let after = s - self.spins();
        let (landed, big) = (after >= 0.0, m >= 40);
        // The room goes dark, a light on the wheel.
        p.rect_filled(area, 0, Color32::from_black_alpha(196));
        let Moment { c, r, title, foot, k, list } = moment(Rect::from_min_max(pos2(area.left(), area.top() + 56.0), area.max));
        // (A big prize shakes it as it lands.)
        let c = c + if landed && big { rise::knock(after * 0.45, 16.0 * k) } else { egui::Vec2::ZERO };
        let r = r * (0.55 + 0.45 * crate::casino::ease_back((since / INTRO_S).min(1.0)));
        let i = landing(m, self.spun_ms);
        let colour = seg_color(m);
        let glow = if landed { crate::casino::mix(colour, col::GOLD2, 0.25) } else { col::GOLD };
        let strong = if landed { 0.62 + 0.38 * (1.0 - after / 0.8).max(0.0) } else { 0.26 };
        radial(&p, c, r * 1.95, rise::lit(glow, 0.34 * strong), Color32::TRANSPARENT);
        rise::beams(&p, c, r * 2.5, 19, 0.62, t * 0.12, glow, 0.52 * strong);
        rise::beams(&p, c, r * 1.9, 11, 0.40, -t * 0.08, Color32::from_rgb(255, 214, 140), 0.40 * strong);
        let turning = s > 0.0 && !landed;
        let angle = wheel_angle(i, s.max(0.0), self.spins());
        let swept = if turning { angle - wheel_angle(i, (s - frame * 0.9).max(0.0), self.spins()) } else { 0.0 };
        let past = under_pointer(angle).1;
        let flap = if turning && past < 0.22 { 1.0 - past / 0.22 } else { 0.0 };
        if wheel_ready(p.ctx()) {
            prize_wheel(&p, c, r, angle, swept, landed.then_some((i, after)), t, turning, flap);
        }
        if let Some(list) = list {
            let mut p = p.clone();
            p.set_opacity(p.opacity() * rise::sm((since - 0.35) / 0.4));
            prizes(&p, list, self.buy_in, landed.then_some((m, after)));
        }
        let room = area.width() - 40.0;
        if !landed {
            rise::words(&p, title, "SPINNING FOR THE PRIZE", 46.0 * k, &look::GOLD, since - 0.10, k, room);
            rise::under(&p, foot, &format!("{} to play, and the winner takes it all", chips_text(self.buy_in)), (25.0 * k).round().max(15.0), col::GOLD2, since - 0.45, k);
            return;
        }
        // The prize bursts out: a flash and a ring of its own light, embers off the rim, and for a big one confetti and two more bursts beside it.
        let warm = crate::casino::mix(colour, Color32::from_rgb(255, 226, 160), 0.45);
        radial(&p, c, r * (1.0 + 1.1 * (after / 0.34).min(1.0)), rise::lit(Color32::from_rgb(255, 246, 226), 0.80 * (1.0 - after / 0.34).max(0.0).powi(2)), Color32::TRANSPARENT);
        rise::wave(&p, c, r * 0.95, r * if big { 2.6 } else { 1.9 }, 26.0 * k, warm, after / 0.85);
        rise::wave(&p, c, r * 0.95, r * 1.55, 13.0 * k, Color32::from_rgb(255, 240, 210), (after - 0.08) / 0.7);
        rise::embers(&p, c, r * 0.98, k * if big { 1.5 } else { 1.0 }, if big { 74 } else { 40 }, 10, warm, after);
        rise::embers(&p, c, r * 0.94, k * 0.7, 26, 40, Color32::from_rgb(255, 176, 76), after - 0.05);
        if m >= 15 {
            let colors = [crate::casino::mix(colour, Color32::WHITE, 0.25), col::GOLD2, Color32::WHITE, col::EMBER];
            burst(&p, c - vec2(0.0, r * 1.02), r * if big { 1.9 } else { 1.2 }, after, &colors, if big { 90 } else { 50 }, 7);
            if big {
                burst(&p, c + vec2(-r * 1.15, -r * 0.3), r * 1.3, after - 0.35, &colors, 50, 19);
                burst(&p, c + vec2(r * 1.15, -r * 0.3), r * 1.3, after - 0.55, &colors, 50, 23);
            }
        }
        // The multiplier over the bomb, in gold with its own colour round it.
        let metal = look::Metal { face: look::GOLD.face, edge: look::GOLD.edge, glow: crate::casino::mix(colour, Color32::WHITE, 0.15) };
        let come = rise::sm(after / 0.16);
        radial(&p, c, r * 0.62, Color32::from_black_alpha((235.0 * come) as u8), Color32::TRANSPARENT);
        let mut q = p.clone();
        q.set_opacity(q.opacity() * come);
        let size = r * if m >= 1000 { 0.36 } else if m >= 100 { 0.42 } else { 0.50 };
        let gleam = (0.35..1.25).contains(&after).then_some((after - 0.35) / 0.9);
        look::metal(&q, c + vec2(0.0, r * 0.10 * (1.0 - ease_out(after / 0.22))), Align2::CENTER_CENTER, &format!("{m}×"), theme::display_font("anton", size.round()), &metal, 1.0, gleam);
        let word = match m {
            1000 => "JACKPOT!",
            150 => "MEGA PRIZE!",
            40 => "HUGE PRIZE!",
            15 => "BIG PRIZE!",
            _ => "THE PRIZE",
        };
        rise::words(&p, title, word, if m >= 15 { 58.0 } else { 46.0 } * k, &metal, after, k, room);
        // What it comes to, counting up from the buy-in.
        let part = ((after - 0.3) / (COUNTED_S - 0.3)).clamp(0.0, 1.0);
        let shown = self.buy_in as f64 + self.prize.saturating_sub(self.buy_in) as f64 * ease_out(part) as f64;
        prize_plate(&p, foot, shown.round() as u64, self.prize, 36.0 * k, crate::casino::mix(colour, Color32::WHITE, 0.2), after);
    }
}

/// How far under that plate the middle of its line is.
fn line_under(size: f32) -> f32 {
    (size * 0.44).max(9.5)
}

/// What the wheel gave, on a plate: `shown` of the `whole` of it so far, and whose it'll be.
fn prize_plate(p: &egui::Painter, at: Pos2, shown: u64, whole: u64, size: f32, colour: Color32, since: f32) {
    let mut p = p.clone();
    p.set_opacity(p.opacity() * rise::sm((since - 0.12) / 0.18));
    let font = || theme::display_font("anton", size.round());
    // (As wide as it'll come to, so nothing shifts as it counts.)
    let full = p.layout_no_wrap(chips_text(whole), font(), Color32::WHITE).size().x;
    let word = p.layout_no_wrap("PRIZE".into(), theme::display_font("bebas", (size * 0.72).round()), colour);
    let gap = size * 0.34;
    let plate = Rect::from_center_size(at, vec2(full + gap + word.size().x + size * 1.5, size * 1.56));
    look::fill(&p, plate, plate.height() / 2.0, 1, |_, y| crate::casino::mix(Color32::from_rgb(20, 10, 10), Color32::from_rgb(48, 26, 18), y));
    look::gold_rim(&p, plate, plate.height() / 2.0, 1.5, 0.35 + 0.65 * (1.0 - (since - COUNTED_S).abs() * 3.0).max(0.0));
    let x = plate.left() + size * 0.75;
    p.galley(pos2(x, at.y - word.size().y / 2.0 + size * 0.03), word.clone(), colour);
    look::metal(&p, pos2(x + word.size().x + gap, at.y), Align2::LEFT_CENTER, &chips_text(shown), font(), &look::GOLD, 0.5, (COUNTED_S..COUNTED_S + 0.8).contains(&since).then_some((since - COUNTED_S) / 0.8));
    p.text(pos2(at.x, plate.bottom() + line_under(size)), Align2::CENTER_CENTER, "The winner takes it all", theme::bold_font((size * 0.42).max(12.0)), Color32::from_white_alpha(205));
}

/// How often one of the wheel's prizes comes, in words: so many in ten thousand.
fn how_often(weight: u32) -> String {
    let all: u32 = MULTIPLIERS.iter().map(|m| m.1).sum();
    if weight * 2 > all {
        // (Two times in three: "one in one" says nothing.)
        return "2 in 3".into();
    }
    format!("1 in {}", chips_text((all as f64 / weight.max(1) as f64).round() as u64))
}

/// Where the wheel's moment goes on a page: its middle and its rim's half, the title's middle and size, the middle of what's under it, how big all that is,
/// and the list of prizes beside it, where there's room for one.
struct Moment {
    c: Pos2,
    r: f32,
    title: Pos2,
    foot: Pos2,
    k: f32,
    list: Option<Rect>,
}

/// How wide the list is, at its own size.
const LIST_W: f32 = 266.0;
/// The chat's button is at the page's right edge, and nothing of this is under it.
const CHAT: f32 = 42.0;

/// It, on `page` (what's under the table's bar).
fn moment(page: Rect) -> Moment {
    let k = (page.height() / 880.0).min(page.width() / 620.0).clamp(0.46, 1.15);
    // (Never less under it than the plate and the line under that need: those don't get as small as all the rest.)
    let (over, under) = (88.0 * k, (108.0 * k).max(66.0));
    let room = ((page.height() - over - under) / 2.04).min(page.width() * 0.5 / 1.05).clamp(40.0, 350.0);
    // The list beside it, if it needn't be much smaller for that.
    let (wide, high) = (LIST_W * k.max(0.84), 412.0 * k.max(0.84));
    let beside = ((page.width() * 0.5 - wide - 32.0 - CHAT) / 1.03).min(room);
    let has = beside >= 0.80 * room && beside >= 150.0 && high <= page.height() - 24.0;
    let r = if has { beside } else { room };
    let c = pos2(page.center().x, page.top() + over + r * 1.02 + ((page.height() - over - under) / 2.0 - r * 1.02).max(0.0));
    let list = has.then(|| Rect::from_center_size(pos2((c.x + r * 1.03 + page.right() - CHAT) / 2.0, c.y), vec2(wide, high)));
    Moment { c, r, title: pos2(c.x, c.y - r * 1.02 - over * 0.56), foot: pos2(c.x, c.y + r * 1.02 + under * 0.46), k, list }
}

/// The wheel's prizes, what each comes to and how often it does; the one it's landed on lit up.
fn prizes(p: &egui::Painter, r: Rect, buy_in: u64, lit: Option<(u32, f32)>) {
    let z = r.width() / LIST_W;
    look::panel(p, r, 14.0, col::GOLD, 0.0);
    p.text(pos2(r.center().x, r.top() + 24.0 * z), Align2::CENTER_CENTER, "THE PRIZES", theme::display_font("bebas", 22.0 * z), col::GOLD2);
    let from = r.top() + 46.0 * z;
    let high = (r.bottom() - 12.0 * z - from) / MULTIPLIERS.len() as f32;
    for (i, (m, weight)) in MULTIPLIERS.iter().rev().enumerate() {
        let row = Rect::from_min_size(pos2(r.left() + 10.0 * z, from + high * i as f32), vec2(r.width() - 20.0 * z, high)).shrink2(vec2(0.0, 3.0 * z));
        let mine = lit.is_some_and(|l| l.0 == *m);
        let quiet = if mine || lit.is_none() { 1.0 } else { 0.38 };
        let colour = seg_color(*m);
        if let Some((_, since)) = lit.filter(|_| mine) {
            let k = rise::sm(since / 0.25);
            look::fill(p, row, 9.0 * z, 1, |_, y| crate::casino::mix(colour, Color32::BLACK, 0.30 + 0.35 * y).gamma_multiply(k));
            look::gold_rim(p, row, 9.0 * z, 1.5, 0.4 + 0.6 * (since * 5.0).sin().max(0.0));
        }
        let pill = Rect::from_min_size(row.min + vec2(7.0 * z, (row.height() - 30.0 * z) / 2.0), vec2(66.0, 30.0) * z);
        look::fill(p, pill, 8.0 * z, 1, |_, y| crate::casino::mix(crate::casino::mix(colour, Color32::WHITE, 0.16), Color32::BLACK, 0.40 * y).gamma_multiply(quiet));
        p.rect_stroke(pill, theme::r((8.0 * z) as u8), Stroke::new(1.0f32, Color32::from_white_alpha((46.0 * quiet) as u8)), StrokeKind::Inside);
        p.text(pill.center(), Align2::CENTER_CENTER, format!("{m}×"), theme::display_font("anton", 17.0 * z), Color32::WHITE.gamma_multiply(quiet));
        let often = p.text(pos2(row.right() - 9.0 * z, row.center().y), Align2::RIGHT_CENTER, how_often(*weight), theme::font(14.0 * z), col::MUTED.gamma_multiply(quiet));
        let chips = buy_in * *m as u64;
        let words = if chips >= 1_000_000 { super::cards::chips_short(chips) } else { chips_text(chips) };
        let much = crate::casino::lobby::fitted(p, &words, theme::bold_font(17.0 * z), col::GOLD2.gamma_multiply(quiet), often.left() - pill.right() - 20.0 * z, 1);
        p.galley(pos2(pill.right() + 12.0 * z, row.center().y - much.size().y / 2.0), much, col::GOLD2);
    }
}

/// A little hash for where things go (the same each frame, different for each `i`).
fn h01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// Sparks and confetti flying out of `c` and falling, `k` seconds after the burst.
fn burst(p: &egui::Painter, c: Pos2, size: f32, k: f32, colors: &[Color32], n: u32, salt: u32) {
    if k < 0.0 || k > 2.4 {
        return;
    }
    let fade = (1.0 - k / 2.4).clamp(0.0, 1.0);
    for i in 0..n {
        let a = h01(i, salt) * TAU;
        let speed = size * (0.45 + h01(i, salt + 1) * 0.9);
        let d = speed * ease_out((k / 1.1).min(1.0));
        let q = c + vec2(a.cos(), a.sin()) * d + vec2(0.0, k * k * size * 0.35);
        let color = colors[(i as usize) % colors.len()];
        if i % 3 == 0 {
            // (A scrap of confetti, tumbling.)
            let w = 5.0 * (k * 9.0 + i as f32).sin().abs() + 1.0;
            p.rect_filled(Rect::from_center_size(q, vec2(w, 7.0)), 1.0, color.gamma_multiply(fade));
        } else {
            p.circle_filled(q, 2.2 + 1.8 * fade, color.gamma_multiply(fade));
        }
    }
}

/// Which of the wheel's segments the spin lands on: one of those that show the multiplier, each as likely as the next (by when it was spun). (Till 0.16.32 it was
/// one just past a bigger prize wherever there was one, so that every small prize was a near miss. How close it was is as true as what it gave now.)
fn landing(multiplier: u32, spun_ms: u64) -> usize {
    let spots: Vec<usize> = WHEEL.iter().enumerate().filter(|(_, m)| **m == multiplier).map(|(i, _)| i).collect();
    if spots.is_empty() {
        return 0;
    }
    spots[(h01(spun_ms as u32, (spun_ms >> 32) as u32 ^ 0x5bd1) * spots.len() as f32) as usize % spots.len()]
}

/// The wheel's angle `s` seconds into a spin of `spin` seconds, landing on segment `i`: eight
/// turns, slowing to a long creep over the last few pegs, a little rock as it stops.
fn wheel_angle(i: usize, s: f32, spin: f32) -> f32 {
    let seg = TAU / WHEEL.len() as f32;
    // Segment i's middle at the top: angle = -(i + 1/2) segments; and eight turns to get there.
    let end = -(i as f32 + 0.5) * seg + 8.0 * TAU;
    let k = (s / spin).clamp(0.0, 1.0);
    let e = 1.0 - (1.0 - k).powf(4.6);
    let after = s - spin;
    let rock = if after > 0.0 && after < 0.9 { seg * 0.07 * (-after * 5.0).exp() * (after * 17.0).sin() * (1.0 - after / 0.9) } else { 0.0 };
    end * e + rock
}

/// Where the pointer is on the wheel at `angle`: the segment under it, and how far it's come
/// from the last peg (0 just past one, 1 at the next).
fn under_pointer(angle: f32) -> (usize, f32) {
    let n = WHEEL.len() as f32;
    let seg = TAU / n;
    let q = (-angle / seg).rem_euclid(n);
    let i = q.floor() as usize % WHEEL.len();
    (i, 1.0 - q.fract())
}

/// How far apart who's waiting stands on a card, from `x` to its `right`: closer together where there'd be no room left beside them for what's said.
pub(super) fn apart(x: f32, right: f32, seats: usize) -> f32 {
    ((right - x - 96.0) / seats.max(1) as f32).clamp(18.0, 38.0)
}

/// What's said of a queue, `at` the left of the middle of its two lines: how many are in, and when bots take what's empty. In as many words as there's room for up to `right` (in a quarter of the window the longer
/// ones ran out of the card), and with the dark behind them: on the picture's cards and chips they were hard to read, where the card's narrow.
pub(super) fn waiting_on(p: &egui::Painter, at: Pos2, right: f32, (n, of): (usize, usize), bots_in: u64) {
    let room = right - at.x;
    // (As long as they'd be with the widest digits: else the words changed from one second to the next.)
    let first = |ways: &[&str], tail: &str, font: &egui::FontId| {
        let wide = |w: &str| p.layout_no_wrap(format!("{w}{}", tail.replace(|c: char| c.is_ascii_digit(), "0")), font.clone(), Color32::WHITE).size().x;
        format!("{}{tail}", ways.iter().find(|w| wide(w) <= room).or(ways.last()).unwrap())
    };
    let (bold, plain) = (theme::bold_font(17.0), theme::font(14.5));
    let who = first(&["Waiting for players · ", "Waiting · ", ""], &format!("{n} of {of}"), &bold);
    let bots = first(&["Bots take any empty seats in ", "Bots take the rest in ", "Bots in ", ""], &format!("0:{bots_in:02}"), &plain);
    p.add(egui::epaint::RectShape::filled(Rect::from_min_size(at - vec2(6.0, 20.0), vec2(258f32.min(room + 12.0), 42.0)), theme::r(14), Color32::from_black_alpha(190)).with_blur_width(26.0));
    p.text(at - vec2(0.0, 9.0), Align2::LEFT_CENTER, who, bold, col::GOLD2);
    p.text(at + vec2(0.0, 11.0), Align2::LEFT_CENTER, bots, plain, col::MUTED);
}

impl PyrApp {
    /// The Bomb Pot card in the sit & gos (0.13.4; 50,000 and 100,000 where the server has
    /// them, 0.13.6; the seats' pictures, 0.13.7), as 0.13.28 draws it, measured off its screen
    /// at 1100, 1280 and 1600 wide: what it is, a Play button for each buy-in, the one I'm
    /// waiting in (Leave, its five seats, the bots' countdown), or the one I'm playing. At
    /// least `least` high; how high it'd be by itself.
    pub fn time_bomb_card(&mut self, ui: &mut egui::Ui, s: &ServerView, least: f32) -> f32 {
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        // Mine: waiting or playing (the views the server sends me as I'm in it).
        let mine: Option<TourneyView> = s
            .poker
            .tourney
            .values()
            .filter(|v| v.bomb.is_some() && v.entrants.iter().any(|e| e.uid == me && e.place.is_none()) && matches!(v.phase, TourneyPhase::Registering | TourneyPhase::Running))
            .max_by_key(|v| v.id)
            .cloned();
        let buy_ins = if s.has(pyr_proto::control::BIG_BOMB_POTS_FEATURE) { &BOMB_BUY_INS[..] } else { &BOMB_BUY_INS[..SMALL_BOMB_BUY_INS] };
        let playing_now = s.poker.tourneys.as_ref().map(|l| l.iter().filter(|x| x.rules.bomb.is_some() && x.phase == TourneyPhase::Running).count()).unwrap_or(0);
        let ctx = ui.ctx().clone();
        let mut high = 0.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(28.0);
            let w = (ui.available_width() - 28.0).max(320.0);
            // What it is, wrapped at 46% of the card (0.13.28's lines at 1100, 1280 and 1600
            // wide): its lines set how tall the card is (the buttons 16 under them and 146 down
            // at the least, the card's foot 6 under those).
            let desc = ui.painter().layout(
                format!(
                    "Five players, 500 chips each, the blinds up every minute. The wheel picks the prize, up to 1,000 times the buy-in, and the winner takes it all. Get the chip lead before the fuse burns down: after {} minutes the Bomb Pot goes off and every hand is all in.",
                    BOMB_FUSE_MS / 60_000
                ),
                theme::font(15.0),
                col::TEXT,
                w * 0.46,
            );
            let own = (86.0 + desc.size().y + 16.0).max(150.0);
            high = own + 70.0;
            let by = own.max(least - 70.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, by + 70.0), Sense::hover());
            let p = ui.painter().clone();
            let kicker = if playing_now > 0 { format!("SIT & GO · {playing_now} GOING OFF NOW") } else { format!("SIT & GO · {BOMB_SEATS} PLAYERS") };
            self.feature(&p, r, "tile-bombpot", (0.5, 0.5), &kicker, "BOMB POT", desc, col::EMBER, 0.2);
            let x = r.left() + 26.0;
            // What I can do, on a row of buttons 44 tall.
            let row = Rect::from_min_size(pos2(x, r.top() + by), vec2(r.right() - 26.0 - x, 44.0));
            let c = row.center().y;
            match &mine {
                Some(v) if v.phase == TourneyPhase::Registering => {
                    // (Its wheel's next.)
                    wheel_ready(ui.ctx());
                    let b = Rect::from_min_size(pos2(x, c - 18.0), vec2(90.0, 36.0));
                    if look::dark_button(ui, b, ("leave", v.id), "Leave", 15.0).on_hover_text("Your buy-in back").clicked() {
                        self.engine.poker(&s.key, ToServer::TourneyUnregister { id: v.id });
                    }
                    // The seats: who's in (their pictures in an ember ring), and the empty ones.
                    let (from, right) = (x + 120.0, r.right() - 14.0);
                    let step = apart(from, right, v.rules.max_players);
                    for k in 0..v.rules.max_players {
                        let at = pos2(from + step * k as f32, c);
                        let e = v.entrants.get(k);
                        p.circle_filled(at, 15.0, if e.is_some() { col::EMBER } else { Color32::from_white_alpha(14) });
                        if e.is_some() {
                            // (0.13.28's gold ring: 14.8 to 16.65 out, matched side by side.)
                            p.circle_stroke(at, 14.8, Stroke::new(1.85f32, col::GOLD2));
                        } else {
                            p.circle_stroke(at, 15.0, Stroke::new(1.5f32, Color32::from_white_alpha(50)));
                        }
                        if let Some(e) = e {
                            match e.bot {
                                Some(level) => super::cast::bot_face(&p, at, 14.0, &e.name, level),
                                None => {
                                    let face = self.face(&ctx, s, &e.uid);
                                    crate::app::avatar(&p, at, 14.0, &e.uid, &e.name, false, theme::SIDE(), face);
                                }
                            }
                        }
                    }
                    let n = v.entrants.len();
                    let bots_in = (v.rules.start_ms.saturating_sub(wall()) / 1000).min(BOMB_WAIT_MS / 1000);
                    waiting_on(&p, pos2(from + step * v.rules.max_players as f32, c), right, (n, v.rules.max_players), bots_in);
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
                Some(v) => {
                    let b = Rect::from_min_size(pos2(x, row.top() + 4.0), vec2(170.0, 38.0));
                    if let Some(t) = v.my_table
                        && look::gold_button(ui, b, ("to-my-table", t), "Go to my table", 16.0).clicked()
                    {
                        self.open_table(&s.key, t);
                    }
                    let prize = match picked(v, s.poker.house_ms(v.id)) {
                        Some(m) => format!("{m}× · prize {}", chips_text(v.prize_pool)),
                        None if v.bomb.is_some_and(|b| b.multiplier.is_some()) => {
                            ui.ctx().request_repaint_after(Duration::from_millis(250));
                            "The wheel's turning…".to_string()
                        }
                        None => String::new(),
                    };
                    p.text(pos2(b.right() + 16.0, c - 8.0), Align2::LEFT_CENTER, "You're in a Bomb Pot", theme::bold_font(17.0), col::GOLD2);
                    p.text(pos2(b.right() + 16.0, c + 12.0), Align2::LEFT_CENTER, prize, theme::font(14.5), col::MUTED);
                }
                None => {
                    let chips = s.poker.me.as_ref().map(|m| m.chips).unwrap_or(0);
                    for (buy_in, b) in buy_ins.iter().zip(crate::casino::lobby::buy_ins(row, buy_ins.len())) {
                        let can = chips >= *buy_in;
                        let resp = crate::casino::lobby::buy_in(ui, b, ("bomb", *buy_in), *buy_in, can);
                        // (And how often: the wheel's own list isn't there on a small page.)
                        let often = || MULTIPLIERS.map(|(m, weight)| format!("{m}×: {}", how_often(weight))).join("\n");
                        let tip = if can { format!("{} chips to play; win up to {}\n\nThe wheel gives\n{}", chips_text(*buy_in), chips_text(*buy_in * 1000), often()) } else { format!("You need {} chips", chips_text(*buy_in)) };
                        if resp.on_hover_text(tip).clicked() && can {
                            self.engine.poker(&s.key, ToServer::TimeBomb { buy_in: *buy_in });
                        }
                    }
                    // How it starts, 16 right of them where it fits 12 inside the card (0.13.28
                    // shows it at 1330 wide, not 1328).
                    let hint = p.layout_no_wrap(format!("Starts with five in; bots fill empty seats after {} s", BOMB_WAIT_MS / 1000), theme::font(14.0), col::MUTED);
                    let hx = x + 122.0 * buy_ins.len() as f32 + 6.0;
                    if hx + hint.size().x <= r.right() - r.height() * 1.5 {
                        p.galley(pos2(hx, c - hint.size().y / 2.0), hint, col::MUTED);
                    }
                }
            }
        });
        high
    }

    /// At a Bomb Pot's table: the wheel while it spins, then the fuse and the prize over the
    /// felt; the bang when it goes off; and their sounds.
    pub fn bomb_overlay(&mut self, ui: &mut egui::Ui, s: &ServerView, tid: TourneyId, felt_c: Pos2, felt_a: f32, felt_b: f32) {
        let Some(v) = s.poker.tourney.get(&tid) else { return };
        let Some(b) = v.bomb else { return };
        let now = s.poker.house_ms(tid);
        let t = ui.ctx().input(|i| i.time) as f32;
        let p = ui.painter().clone();
        let mut fx = self.poker.bomb_fx.get(&tid).copied().unwrap_or_default();
        let mut cues: Vec<Cue> = Vec::new();
        // The wheel: from the spin until the first hand's dealt.
        if self.bomb_wheel(ui, v, now, &mut fx, t, &mut cues) {
            fx.burnt = Some(Instant::now());
            self.poker.bomb_fx.insert(tid, fx);
            self.play_bomb(cues);
            return;
        }
        // The fuse (or, gone off, the warning), over the felt's top edge.
        let at = felt_c - vec2(0.0, felt_b * 0.62 + 6.0);
        if b.exploded {
            if fx.bangs(Instant::now()) {
                let first = *fx.boom.get_or_insert_with(|| {
                    cues.push(Cue::Boom);
                    Instant::now()
                });
                let k = first.elapsed().as_secs_f32();
                if k < BOOM_S {
                    boom(&p, ui.max_rect(), felt_c, felt_a, k);
                }
            }
            // (No wider than it has to be: the bets of whoever's at the top come up against its ends.)
            let plate = Rect::from_center_size(at, vec2(232.0, 40.0));
            let pulse = 0.8 + 0.2 * (t * 5.0).sin().abs();
            look::shadow(&p, plate, 20.0, 0.8);
            look::fill(&p, plate, 20.0, 1, |_, y| crate::casino::mix(Color32::from_rgb(0xc8, 0x22, 0x1e), Color32::from_rgb(0x5a, 0x08, 0x0c), y));
            look::gold_rim(&p, plate, 20.0, 2.0, 0.3 + 0.7 * pulse);
            bomb_icon(&p, plate.left_center() + vec2(24.0, 2.0), 13.0, t, false, 0.05);
            p.text(plate.center() + vec2(12.0, 1.0), Align2::CENTER_CENTER, "ALL IN EVERY HAND", theme::display_font("anton", 20.0), Color32::from_rgb(0xff, 0xf2, 0xde));
            p.text(at + vec2(0.0, 32.0), Align2::CENTER_CENTER, format!("Winner takes {}", chips_text(v.prize_pool)), theme::bold_font(13.0), col::GOLD2);
        } else if let Some(off) = b.goes_off_ms {
            fx.burnt = Some(Instant::now());
            let left_ms = off.saturating_sub(now);
            let secs = left_ms.div_ceil(1000);
            let frac = left_ms as f32 / b.fuse_ms.max(1) as f32;
            let hot = secs <= 30;
            let urgent = secs <= 10;
            if hot {
                // (The bang's film and what it leaves are read by the time they're wanted.)
                let _ = (pics::tex(ui.ctx(), "bomb-bang", 0), pics::tex(ui.ctx(), "bomb-scorch", 0));
            }
            let plate = Rect::from_center_size(at, vec2(236.0, 44.0));
            let pulse = if urgent { 0.5 + 0.5 * (t * 10.0).sin().abs() } else if hot { 0.7 + 0.3 * (t * 4.0).sin().abs() } else { 1.0 };
            p.rect_filled(plate, theme::r(22), Color32::from_black_alpha(200));
            p.rect_stroke(plate, theme::r(22), Stroke::new(if hot { 2.0f32 } else { 1.0 }, if hot { Color32::from_rgb(0xff, 0x5a, 0x3a).gamma_multiply(pulse) } else { col::GOLD_DARK }), StrokeKind::Inside);
            bomb_icon(&p, plate.left_center() + vec2(26.0, 4.0), 15.0, t, true, frac);
            let clock = format!("{}:{:02}", secs / 60, secs % 60);
            p.text(plate.left_center() + vec2(56.0, 0.0), Align2::LEFT_CENTER, clock, theme::bold_font(22.0), if hot { Color32::from_rgb(0xff, 0x7a, 0x5a) } else { Color32::WHITE });
            p.text(plate.right_center() - vec2(16.0, 7.0), Align2::RIGHT_CENTER, format!("PRIZE {}", chips_text(v.prize_pool)), theme::bold_font(12.5), col::GOLD2);
            p.text(plate.right_center() - vec2(16.0, -9.0), Align2::RIGHT_CENTER, b.multiplier.map(|m| format!("{m}× the buy-in")).unwrap_or_default(), theme::font(11.0), col::MUTED);
            if hot {
                p.text(at + vec2(0.0, 34.0), Align2::CENTER_CENTER, "When it goes off, every hand is all in", theme::bold_font(12.5), Color32::from_rgb(0xff, 0x9a, 0x7a).gamma_multiply(pulse));
            }
            // A hiss at ten seconds, a tick for each of the last five.
            if secs <= 10 && secs > 5 && !fx.fuse {
                fx.fuse = true;
                cues.push(Cue::Fuse);
            }
            if (1..=5).contains(&secs) && fx.tick != secs {
                fx.tick = secs;
                cues.push(Cue::Tick);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        self.poker.bomb_fx.insert(tid, fx);
        self.play_bomb(cues);
    }

    fn play_bomb(&mut self, cues: Vec<Cue>) {
        if self.poker.casino.mute {
            return;
        }
        for c in cues {
            let vol = match c {
                Cue::Boom | Cue::Jackpot => 1.0,
                Cue::ReelStop => 0.55,
                _ => 0.8,
            };
            self.engine.play_poker(c, 0.0, vol);
        }
    }

    /// The prize wheel, from its spin until the first hand's dealt (the server says when: the window it leaves before the first hand), and its sounds. True
    /// while it's showing.
    fn bomb_wheel(&mut self, ui: &mut egui::Ui, v: &TourneyView, now: u64, fx: &mut BombFx, t: f32, cues: &mut Vec<Cue>) -> bool {
        let Some(w) = Wheel::of(v) else { return false };
        let (multiplier, spun_ms) = (w.multiplier, w.spun_ms);
        let since = now.saturating_sub(spun_ms) as f32 / 1000.0;
        if since >= w.window + 0.6 {
            return false;
        }
        let frame = ui.ctx().input(|i| i.stable_dt).clamp(0.004, 0.034);
        w.draw(ui.painter(), ui.max_rect(), since, t, frame);
        // The launch, a click for each peg (as many as can be heard), the landing, and the prize when it's all been counted.
        if !fx.wheel && since < 1.5 {
            cues.push(Cue::ReelSpin);
        }
        fx.wheel = true;
        let s = since - INTRO_S;
        let under = under_pointer(wheel_angle(landing(multiplier, spun_ms), s.max(0.0), w.spins())).0;
        if s > 0.0 && s < w.spins() && fx.seg != Some(under) {
            fx.seg = Some(under);
            if fx.clicked.is_none_or(|at| at.elapsed() >= Duration::from_millis(70)) {
                fx.clicked = Some(Instant::now());
                cues.push(Cue::ReelStop);
            }
        }
        if s >= w.spins() && !fx.landed {
            fx.landed = true;
            cues.push(match multiplier {
                150.. => Cue::Jackpot,
                15.. => Cue::WinBig,
                _ => Cue::WinSmall,
            });
        }
        if s >= w.spins() + COUNTED_S && !fx.counted {
            fx.counted = true;
            cues.push(Cue::Chips);
        }
        ui.ctx().request_repaint();
        true
    }

    /// The end of a Bomb Pot I played: the crown win (0.13.4), big over everything for twelve
    /// seconds (click to go on), as 0.13.28 shows it: their picture pops up as a ring of light
    /// goes out from it, the laurel comes round it, the crown drops onto it and sways, then
    /// WINS! (or YOU WIN!) and the prize counting up; coins pouring down, fireworks going off.
    pub(super) fn bomb_finale(&mut self, ctx: &egui::Context, s: &ServerView, area: Rect) {
        let me = s.me.as_ref().map(|m| m.user_id.clone()).unwrap_or_default();
        // A Bomb Pot I'm in, seen being played, now over.
        let mut show: Option<TourneyView> = None;
        for (id, v) in &s.poker.tourney {
            if v.bomb.is_none() || !v.entrants.iter().any(|e| e.uid == me) || !self.told_here(*id) {
                continue;
            }
            let fx = self.poker.bomb_fx.entry(*id).or_default();
            if v.phase == TourneyPhase::Running {
                fx.running = true;
            }
            if v.phase == TourneyPhase::Finished && fx.running && !fx.finale_done {
                if fx.finale.is_none() {
                    fx.finale = Some(Instant::now());
                }
                if show.is_none() {
                    show = Some(v.clone());
                }
            }
        }
        let Some(v) = show else { return };
        let mut fx = self.poker.bomb_fx.get(&v.id).copied().unwrap_or_default();
        let since = fx.finale.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0) - FINALE_BEAT_S;
        // (Its laurel and crown read while the last hand shows, so they're there in time.)
        let _ = (pics::tex(ctx, "win-laurel", 1024), pics::tex(ctx, "win-crown", 1024));
        if since < 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(-since));
            return;
        }
        if since >= FINALE_S {
            fx.finale_done = true;
            self.poker.bomb_fx.insert(v.id, fx);
            return;
        }
        let Some(winner) = v.entrants.iter().find(|e| e.place == Some(1)).cloned() else { return };
        let mine = winner.uid == me;
        let my_place = v.entrants.iter().find(|e| e.uid == me).and_then(|e| e.place);
        let prize = v.payouts.first().copied().unwrap_or(v.prize_pool).max(winner.prize);
        let mut cues = Vec::new();
        if !fx.finale_sounded {
            fx.finale_sounded = true;
            cues.push(if mine { Cue::Jackpot } else { Cue::WinBig });
        }
        let t = ctx.input(|i| i.time) as f32;
        let face = if winner.bot.is_none() { self.face(ctx, s, &winner.uid) } else { None };
        let mut dismiss = false;
        egui::Area::new(egui::Id::new(("bomb-finale", v.id))).order(egui::Order::Foreground).fixed_pos(area.min).show(ctx, |ui| {
            let resp = ui.allocate_rect(Rect::from_min_size(area.min, area.size()), Sense::click());
            if resp.clicked() && since > 1.2 {
                dismiss = true;
            }
            let p = ui.painter_at(area);
            let fade = (since / 0.35).clamp(0.0, 1.0) * ((FINALE_S - since) / FINALE_OUT_S).clamp(0.0, 1.0);
            p.rect_filled(area, 0, Color32::from_black_alpha((215.0 * fade) as u8));
            let c = area.center() - vec2(0.0, area.height() * 0.08);
            let unit = (area.height() * 0.11).clamp(48.0, 96.0);
            // (Its rays turn at 0.23 a second, 0.13.28's: 0.92 of the table's.)
            let far = area.width().max(area.height()) * 0.8;
            rise::beams(&p, c, far, 24, 0.62, t * 0.23, Color32::from_rgb(0xff, 0xc8, 0x50), 0.30 * fade);
            rise::beams(&p, c, far * 0.7, 13, 0.40, -t * 0.15, Color32::from_rgb(0xff, 0xe2, 0xa0), 0.22 * fade);
            radial(&p, c, unit * 4.2, Color32::from_rgba_unmultiplied(0xff, 0xb0, 0x40, (90.0 * fade) as u8), Color32::TRANSPARENT);
            // Fireworks going off round the edges, one after another.
            let colors = [col::GOLD2, col::EMBER, Color32::from_rgb(0x6a, 0xe8, 0x8a), Color32::from_rgb(0x6a, 0xa8, 0xff), Color32::from_rgb(0xff, 0x6a, 0xc8), Color32::WHITE];
            for n in 0..14u32 {
                let at = 0.35 + n as f32 * 0.62;
                let k = since - at;
                if (0.0..2.4).contains(&k) {
                    let x = area.left() + area.width() * (0.12 + 0.76 * h01(n, 3));
                    let y = area.top() + area.height() * (0.12 + 0.38 * h01(n, 5));
                    let set = [colors[n as usize % colors.len()], colors[(n as usize + 2) % colors.len()], Color32::WHITE];
                    burst(&p, pos2(x, y), unit * (1.6 + h01(n, 9)), k, &set, 46, n * 31 + 1);
                }
            }
            // Coins pouring down, from a moment in.
            for n in 0..46u32 {
                let delay = 0.3 + h01(n, 11) * 3.0;
                let k = since - delay;
                if k < 0.0 {
                    continue;
                }
                let fall = (area.height() + 80.0) * ((k * (0.32 + h01(n, 13) * 0.3)) % 1.0);
                let x = area.left() + area.width() * h01(n, 17);
                let q = pos2(x + (k * 2.0 + n as f32).sin() * 14.0, area.top() - 40.0 + fall);
                look::coin(&p, q, 11.0 + h01(n, 23) * 11.0, k * (4.0 + h01(n, 19) * 5.0) + n as f32, (n as f32 * 1.7 + k * 0.6).sin() * 0.8, fade);
            }
            // The winner: their picture pops up as a ring of light goes out from it, the laurel
            // comes round it, then the crown drops onto it, swaying.
            let fr_full = unit * 0.9;
            let pop = crate::casino::ease_back((since / 0.5).clamp(0.0, 1.0));
            let fr = fr_full * pop.max(0.01);
            let wave = (since - 0.08) / 0.7;
            if (0.0..1.0).contains(&wave) {
                let rr = fr_full * (1.0 + 2.5 * ease_out((wave / 0.72).min(1.0)));
                p.circle_stroke(c, rr, Stroke::new(2.5f32, col::GOLD2.gamma_multiply((1.0 - wave) * fade)));
            }
            crate::casino::shed_round(&p, c, fr + 4.0, 46.0, Color32::from_rgba_unmultiplied(0xff, 0xd0, 0x60, (138.0 * fade) as u8));
            let laurel = ((since - 0.8) / 0.3).clamp(0.0, 1.0);
            if laurel > 0.0 {
                art(&p, ctx, "win-laurel", c + vec2(0.0, fr_full * 0.09), fr_full * 3.1 * (0.85 + 0.15 * ease_out(laurel)), 0.0, Color32::WHITE.gamma_multiply(laurel * fade));
            }
            p.circle_filled(c, fr + 5.0, col::GOLD.gamma_multiply(fade));
            match winner.bot {
                Some(level) => super::cast::bot_face(&p, c, fr, &winner.name, level),
                None => crate::app::avatar(&p, c, fr, &winner.uid, &winner.name, false, Color32::BLACK, face),
            }
            let drop = (since - 1.6) / 0.45;
            if drop > 0.0 {
                let fall = (1.0 - ease_out(drop.min(1.0))) * unit * 3.4;
                let at = pos2(c.x, c.y - fr_full - unit * 0.545 + 3.5 * (t * 1.6).sin() - fall);
                let tilt = 0.039 * (t * 1.32).sin();
                art(&p, ctx, "win-crown", at, unit * 2.3, tilt, Color32::WHITE.gamma_multiply(fade));
                // A glint on its band as it lands.
                let g = (since - 2.1) / 0.5;
                if (0.0..1.0).contains(&g) {
                    let (sn, cs) = tilt.sin_cos();
                    let q = at + vec2(-37.0 * cs - 51.0 * sn, -37.0 * sn + 51.0 * cs) * (unit / 88.0);
                    glint(&p, q, unit * 0.16 * (g * std::f32::consts::PI).sin(), fade);
                }
            }
            // WINNER (or YOU WIN), the prize counting up, and what it was.
            let tpop = crate::casino::ease_back(((since - 2.1) / 0.5).clamp(0.0, 1.0));
            let title = if mine { "YOU WIN!".to_string() } else { format!("{} WINS!", winner.name.to_uppercase()) };
            let ty = c.y + fr_full + unit * 1.3;
            let big = fitting(&p, &title, unit * 0.82, area.width() - 40.0);
            if since >= 2.1 {
                let at = pos2(c.x, ty);
                crate::casino::scaled(&p, at, tpop.max(0.05), |p| glow_text(p, at, Align2::CENTER_CENTER, &title, theme::bold_font(big), col::GOLD2.gamma_multiply(fade), col::EMBER.gamma_multiply(0.8 * fade)));
            }
            let k = ((since - 2.34) / 3.0).clamp(0.0, 1.0);
            let shown = (prize as f64 * ease_out(k) as f64).round() as u64;
            if k >= 1.0 && !fx.finale_counted {
                fx.finale_counted = true;
                cues.push(Cue::Chips);
            }
            let cy = ty + unit * 0.95;
            if since >= 2.3 {
                let count = format!("{} chips", chips_text(shown));
                let swell = if k >= 1.0 { 1.0 + 0.06 * ((since - 5.34) * 6.0).sin().max(0.0) } else { 1.0 };
                let at = pos2(c.x, cy);
                crate::casino::scaled(&p, at, swell, |p| glow_text(p, at, Align2::CENTER_CENTER, &count, theme::bold_font(unit * 0.62), Color32::WHITE.gamma_multiply(fade), col::GOLD.gamma_multiply(0.7 * fade)));
            }
            let m = v.bomb.and_then(|b| b.multiplier).unwrap_or(0);
            let sub = format!("Bomb Pot · {} buy-in · {}× the buy-in", chips_text(v.rules.buy_in), m);
            p.text(pos2(c.x, cy + unit * 0.6), Align2::CENTER_CENTER, sub, theme::bold_font(15.0), col::GOLD2.gamma_multiply(0.85 * fade));
            if !mine && let Some(place) = my_place {
                p.text(pos2(c.x, cy + unit * 0.6 + 26.0), Align2::CENTER_CENTER, format!("You finished {}", super::tourneys::ordinal(place)), theme::bold_font(14.0), Color32::WHITE.gamma_multiply(0.75 * fade));
            }
            if since > 3.9 {
                p.text(area.center_bottom() - vec2(0.0, 28.0), Align2::CENTER_CENTER, "Click to go on", theme::font(13.0), Color32::from_white_alpha((150.0 * fade) as u8));
            }
        });
        if dismiss {
            fx.finale_done = true;
        }
        self.poker.bomb_fx.insert(v.id, fx);
        self.play_bomb(cues);
        ctx.request_repaint();
    }
}

/// A picture `w` across (in its own shape), its middle at `c`, turned `angle` (radians), tinted.
fn art(p: &egui::Painter, ctx: &egui::Context, name: &str, c: Pos2, w: f32, angle: f32, tint: Color32) {
    let Some(t) = pics::tex(ctx, name, 1024) else { return };
    let [tw, th] = t.size();
    let h = w * th as f32 / tw.max(1) as f32;
    let (sn, cs) = angle.sin_cos();
    let at = |dx: f32, dy: f32| c + vec2(dx * cs - dy * sn, dx * sn + dy * cs);
    let mut m = egui::Mesh::with_texture(t.id());
    for (q, uv) in [(at(-w / 2.0, -h / 2.0), pos2(0.0, 0.0)), (at(w / 2.0, -h / 2.0), pos2(1.0, 0.0)), (at(w / 2.0, h / 2.0), pos2(1.0, 1.0)), (at(-w / 2.0, h / 2.0), pos2(0.0, 1.0))] {
        m.vertices.push(egui::epaint::Vertex { pos: q, uv, color: tint });
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// A four-pointed glint `r` long, with a soft glow.
fn glint(p: &egui::Painter, c: Pos2, r: f32, fade: f32) {
    if r <= 0.5 {
        return;
    }
    radial(p, c, r * 1.4, Color32::from_white_alpha((120.0 * fade) as u8), Color32::TRANSPARENT);
    let w = r * 0.22;
    for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
        let d = vec2(dx, dy);
        let n = vec2(-dy, dx);
        p.add(Shape::convex_polygon(vec![c - d * r, c + n * w, c + d * r, c - n * w], Color32::WHITE.gamma_multiply(fade), Stroke::NONE));
    }
}

/// The bang's film: how many pictures to a row, and how many rows.
const FILM: (usize, usize) = (6, 6);

/// Which of its pictures it's at, `t` seconds in: the fire goes by as it was, and its smoke hangs over the table, slower and slower.
fn film_at(t: f32) -> f32 {
    let (rate, slow) = (24.0, 0.75);
    if t < slow { t * rate } else { slow * rate + (t - slow) * 9.0 }
}

/// The bang, `t` seconds in, over a table `a` wide to each side of `c`: a flash, the fire and its smoke, rings of light and embers, and BOOM! in the middle
/// of it.
pub fn boom(p: &egui::Painter, area: Rect, c: Pos2, a: f32, t: f32) {
    let ctx = p.ctx().clone();
    let k = (a / 420.0).clamp(0.42, 1.5);
    let mut p = p.with_clip_rect(area);
    p.set_opacity(p.opacity() * rise::sm((BOOM_S - t) / 0.55));
    // Its light on everything, white at first.
    let hot = (1.0 - t / 1.5).max(0.0).powi(2);
    radial(&p, c, area.width().max(area.height()) * 0.75, rise::lit(Color32::from_rgb(255, 120, 34), 0.62 * hot), Color32::TRANSPARENT);
    // The fire: from one picture to the next.
    if let Some(film) = pics::tex(&ctx, "bomb-bang", 0) {
        let (cols, rows) = FILM;
        let at = film_at(t);
        let thin = 1.0 - rise::sm((t - 1.15) / 1.15);
        let r = Rect::from_center_size(c, vec2(a, a) * 2.2);
        // (The next one coming up over the one before, that's there whole till it has: each half there, the table was to be seen through the fire.)
        for (i, solid) in [(at.floor() as usize, 1.0), (at.floor() as usize + 1, at.fract())] {
            if i < cols * rows && solid * thin > 0.01 {
                // (Not to its picture's very edge, or a line of the next one's in it.)
                let cell = vec2(1.0 / cols as f32, 1.0 / rows as f32);
                let uv = Rect::from_min_size(pos2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y), cell).shrink2(cell * 0.004);
                p.image(film.id(), r, uv, Color32::WHITE.gamma_multiply(solid * thin));
            }
        }
    }
    let warm = Color32::from_rgb(255, 176, 84);
    rise::wave(&p, c, a * 0.10, a * 1.9, 46.0 * k, Color32::from_rgb(255, 236, 200), t / 0.62);
    rise::wave(&p, c, a * 0.10, a * 1.35, 24.0 * k, warm, (t - 0.10) / 0.80);
    rise::embers(&p, c, a * 0.12, k * 1.9, 84, 3, warm, t);
    rise::embers(&p, c, a * 0.10, k * 1.15, 60, 23, Color32::from_rgb(255, 120, 40), t - 0.06);
    // What's still alight comes down for a while after.
    for i in 0..34u32 {
        let (from, life) = (0.35 + 0.5 * h01(i, 61), 1.1 + 1.0 * h01(i, 67));
        let u = (t - from) / life;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let (s, co) = (h01(i, 71) * TAU).sin_cos();
        let far = a * (0.25 + 0.95 * h01(i, 73));
        let at = c + vec2(co, s * 0.62) * far + vec2((t * 2.3 + i as f32).sin() * 9.0, u * 46.0 - 20.0) * k;
        let bright = (u * std::f32::consts::PI).sin() * (0.6 + 0.4 * (t * 13.0 + i as f32 * 2.0).sin());
        radial(&p, at, 7.0 * k, rise::lit(Color32::from_rgb(255, 130, 44), 0.75 * bright), Color32::TRANSPARENT);
        p.circle_filled(at, 1.4 * k, rise::lit(Color32::from_rgb(255, 226, 160), bright));
    }
    let flash = (1.0 - t / 0.24).max(0.0).powi(2);
    p.rect_filled(area, 0, rise::lit(Color32::from_rgb(255, 244, 222), 0.92 * flash));
    let at = c + rise::knock(t * 0.42, 22.0 * k);
    let size = (150.0 * k).round();
    // (Dark behind the words, or they're lost on the fire.)
    radial(&p, at, 330.0 * k, Color32::from_black_alpha((128.0 * rise::sm((t - 0.45) / 0.5)) as u8), Color32::TRANSPARENT);
    rise::words(&p, at - vec2(0.0, 8.0 * k), "BOOM!", size, &look::EMBER, t - 0.06, k, area.width() - 60.0);
    rise::under(&p, at + vec2(0.0, 94.0 * k), "Everyone's all in, every hand, till one is left", (27.0 * k).round().max(15.0), Color32::from_rgb(255, 232, 196), t - 0.30, k);
}

/// What a bang left on the cloth, for as long as the game goes on after it.
pub fn scorch(p: &egui::Painter, c: Pos2, a: f32, b: f32) {
    if let Some(t) = pics::tex(p.ctx(), "bomb-scorch", 0) {
        p.image(t.id(), Rect::from_center_size(c, vec2(a, b) * 1.90), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its title, what's under it and the list of its prizes are all on the page, and none of them on another, whatever the page: a whole one, half of
    /// one, a quarter, a small window's.
    #[test]
    fn the_wheels_moment_fits_the_page() {
        for (w, h) in [(1288.0, 920.0), (2248.0, 1384.0), (1920.0, 1024.0), (640.0, 920.0), (640.0, 430.0), (900.0, 560.0), (420.0, 640.0), (360.0, 300.0)] {
            let page = Rect::from_min_size(pos2(312.0, 88.0), vec2(w, h));
            let Moment { c, r, title, foot, k, list } = moment(page);
            let wheel = Rect::from_center_size(c, vec2(2.0, 2.0) * r * 1.02);
            assert!(page.expand(0.5).contains_rect(wheel), "{w} by {h}: the wheel's at {wheel:?}");
            // (Its letters are 58 high at the most, and as wide as the page lets them.)
            let over = Rect::from_center_size(title, vec2(100.0, 62.0 * k));
            assert!(over.top() >= page.top() && over.bottom() <= wheel.top() + 1.0, "{w} by {h}: the title's at {over:?}, the wheel at {wheel:?}");
            let plate = Rect::from_center_size(foot, vec2(100.0, 36.0 * k * 1.56));
            assert!(plate.top() >= wheel.bottom() - 1.0 && plate.bottom() + line_under(36.0 * k) + (36.0 * k * 0.42).max(12.0) * 0.62 <= page.bottom() + 0.5, "{w} by {h}: what it came to is at {plate:?}");
            if let Some(list) = list {
                assert!(page.contains_rect(list) && list.left() >= wheel.right() && list.right() <= page.right() - CHAT, "{w} by {h}: the list's at {list:?}, the wheel at {wheel:?}");
            }
            assert_eq!(list.is_some(), w >= 1200.0, "{w} by {h}");
        }
    }

    /// What the wheel stops on isn't told anywhere before it has: 40 times is 40 times when it's landed, by the house's clock.
    #[test]
    fn the_pick_is_told_once_its_landed() {
        use pyr_poker::game::{Limit, Variant};
        use pyr_poker::net::{BombView, TourneyRules};
        let spun = 1_000_000u64;
        let of = |bomb: BombView| TourneyView {
            id: 4,
            rules: TourneyRules { name: String::new(), variant: Variant::Holdem, limit: Limit::NoLimit, seats: 5, stack: 500, buy_in: 100, min_players: 5, max_players: 5, start_ms: 0, level_ms: 1, levels: Vec::new(), late_levels: 0, added: 0, bomb: None, bounty: None },
            phase: TourneyPhase::Running,
            host: String::new(),
            entrants: Vec::new(),
            level: 0,
            next_level_ms: None,
            prize_pool: 4_000,
            payouts: vec![4_000],
            my_table: None,
            tables: Vec::new(),
            bomb: Some(bomb),
        };
        let bomb = BombView { fuse_ms: 180_000, multiplier: Some(40), spun_ms: Some(spun), goes_off_ms: Some(spun + 9_000 + 180_000), exploded: false };
        let v = of(bomb);
        let stops = Wheel::of(&v).map(|w| INTRO_S + w.spins()).unwrap();
        for (after, told) in [(0.0, None), (stops - 0.1, None), (stops + 0.1, Some(40)), (60.0, Some(40))] {
            assert_eq!(picked(&v, spun + (after * 1000.0) as u64), told, "{after} s after");
        }
        // (Once a hand's been dealt it has, whatever this PC's clock says: one that's a minute behind.)
        let early = spun - 60_000;
        assert_eq!(picked(&v, early), None);
        assert_eq!(picked(&of(BombView { exploded: true, ..bomb }), early), Some(40));
        assert_eq!(picked(&TourneyView { phase: TourneyPhase::Finished, ..v.clone() }, early), Some(40));
        let entrant = |chips| pyr_poker::net::EntrantView { uid: String::new(), name: String::new(), bot: None, chips, place: None, prize: 0, table: None, bounty: 0, bounties_won: 0 };
        assert_eq!(picked(&TourneyView { entrants: vec![entrant(500), entrant(500)], ..v.clone() }, early), None);
        assert_eq!(picked(&TourneyView { entrants: vec![entrant(480), entrant(520)], ..v.clone() }, early), Some(40));
        assert_eq!(picked(&of(BombView { multiplier: None, spun_ms: None, ..bomb }), spun), None, "not spun yet");
        assert_eq!(picked(&of(BombView { spun_ms: None, ..bomb }), spun), Some(40), "a server that doesn't say when");
    }

    /// The bang's for whoever's watching the fuse as it goes off, however long the news of it is held back by an all-in's board and whatever any clock says; and for nobody who
    /// comes later.
    #[test]
    fn the_bang_is_for_whoever_watched_it_burn() {
        let t = Instant::now();
        let s = Duration::from_secs_f32;
        assert!(!BombFx::default().bangs(t), "its table's opened long after");
        // (The fuse is at nothing for as long as that takes, and drawn all the while.)
        let mut fx = BombFx { burnt: Some(t + s(7.7)), ..Default::default() };
        assert!(fx.bangs(t + s(7.75)));
        assert!(!fx.bangs(t + s(40.0)), "seen lit, and away in the lobby since");
        fx.boom = Some(t + s(7.75));
        assert!(fx.bangs(t + s(10.0)), "it's going off");
    }

    /// Who's waited for, and when bots take what's empty, stays on its card, whole, whatever the page: Bounty Poker's ran out of it with four games open. And the words are the same from one second to the next.
    #[test]
    fn what_a_queue_says_stays_on_its_card() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        // (The casino's page by itself, half of it, a quarter; and the least a card's ever drawn, in a small window.)
        for (card, seats, says) in [(1232.0, 6, "Bots take any empty seats in 0:"), (584.0, 6, "Bots take the rest in 0:"), (584.0, 5, "Bots take any empty seats in 0:"), (440.0, 6, "Bots in 0:"), (320.0, 6, "0:"), (320.0, 5, "0:")] {
            for secs in [43, 11, 8, 0] {
                let (from, right) = (26.0 + 120.0, card - 14.0);
                let step = apart(from, right, seats);
                let out = ctx.run(egui::RawInput::default(), |ctx| {
                    waiting_on(&ctx.layer_painter(egui::LayerId::background()), pos2(from + step * seats as f32, 60.0), right, (1, seats), secs);
                });
                let said: Vec<(String, Rect)> = out.shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
                assert_eq!(said.len(), 2, "{said:?}");
                assert!(said.iter().all(|(_, r)| r.right() <= right + 0.5), "a card {card} wide with {seats} seats: {said:?}, and it ends at {right}");
                assert!(said[0].0.ends_with(&format!("1 of {seats}")) && said[1].0 == format!("{says}{secs:02}"), "a card {card} wide with {seats} seats: {said:?}");
                assert!(from + step * (seats - 1) as f32 + 15.0 < said[1].1.left(), "the last seat's under the words");
            }
        }
    }

    /// Whoever wins, and on whatever page, all of what's said of it is there.
    #[test]
    fn the_winners_name_fits() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for name in ["YOU WIN!", "THE SALAMANDER WINS!", "THE BOUNTY HUNTER WINS!", "WWWWWWWWWWWWWWWWWWWWWWWWWWWW WINS!"] {
                for (room, high) in [(1_900.0, 1_000.0), (660.0, 900.0), (320.0, 700.0)] {
                    let size = (high * 0.11f32).clamp(48.0, 96.0) * 0.82;
                    let big = fitting(&p, name, size, room);
                    let wide = p.layout_no_wrap(name.to_string(), crate::casino::said_font(name, theme::bold_font(big)), Color32::WHITE).size().x;
                    assert!(wide <= room * 1.03 && big <= size, "{name} is {wide} in {room}");
                    assert!(room < 1_000.0 || name.len() > 30 || big == size, "{name} has room to be big");
                }
            }
        });
    }

    /// The bang's film is all seen before it's over, and has as many pictures as there's room for on it.
    #[test]
    fn the_bang_is_seen_to_its_end() {
        let last = (FILM.0 * FILM.1 - 1) as f32;
        assert!(film_at(BOOM_S) >= last && film_at(1.5) < last, "{} at 1.5 s, {} at the end", film_at(1.5), film_at(BOOM_S));
        assert!((0..60).all(|i| film_at(i as f32 * 0.05 + 0.05) > film_at(i as f32 * 0.05)));
        for name in ["bomb-bang", "bomb-scorch", "coin"] {
            assert!(pics::has(name), "{name}");
        }
        let (_, data) = pics::bytes("bomb-bang").unwrap();
        let film = image::load_from_memory_with_format(data, image::ImageFormat::WebP).unwrap();
        assert_eq!((film.width() % FILM.0 as u32, film.height() % FILM.1 as u32, film.width() / FILM.0 as u32), (0, 0, film.height() / FILM.1 as u32));
    }

    /// What's said of each prize is what the server draws them by.
    #[test]
    fn how_often_each_prize_comes() {
        assert_eq!(MULTIPLIERS.map(|(m, w)| (m, how_often(w))).map(|(m, s)| format!("{m}x {s}")).join(", "), "3x 2 in 3, 5x 1 in 5, 8x 1 in 14, 15x 1 in 33, 40x 1 in 125, 150x 1 in 667, 1000x 1 in 5,000");
        assert!((0.62..0.72).contains(&(MULTIPLIERS[0].1 as f64 / MULTIPLIERS.iter().map(|m| m.1).sum::<u32>() as f64)));
    }

    /// The wheel that's drawn has its slices where the app has them, and is as wide as it says.
    #[test]
    fn the_picture_is_of_this_wheel() {
        let made = include_str!("../../../../rebuild/tools/release-0.16.32/prizewheel.py");
        assert!(made.contains(&format!("WHEEL = {WHEEL:?}")), "its slices");
        for (name, wide) in [("disk", DISK), ("rim", RIM)] {
            assert!(made.contains(&format!("shoot('{name}.png', {name}, 2 * {}", wide / 2.0)), "{name}");
        }
        assert!(made.contains(&format!("BULB = 0.640, 0.815, {BULB}")) && made.contains(&format!("BULBS = {BULBS}")));
        for name in ["bombwheel-disk", "bombwheel-rim", "bombwheel-hub", "bombwheel-pointer"] {
            assert!(pics::has(name), "{name}");
        }
    }

    #[test]
    fn the_wheel_lands_on_the_multiplier_under_the_pointer() {
        let seg = TAU / WHEEL.len() as f32;
        for (m, _) in pyr_poker::tourney::MULTIPLIERS {
            for spun in [0u64, 1, 7, 12_345, 99_999] {
                let i = landing(m, spun);
                assert_eq!(WHEEL[i], m);
                // At the end of the spin, segment i's middle is at the top (the pointer).
                let a = wheel_angle(i, SPIN_S + 1.0, SPIN_S);
                let mid = (a + i as f32 * seg + seg / 2.0).rem_euclid(TAU);
                assert!(mid < 1e-3 || (TAU - mid) < 1e-3, "{m}× segment {i}: {mid}");
            }
        }
        // Every multiplier the server can pick is on the wheel.
        for (m, _) in pyr_poker::tourney::MULTIPLIERS {
            assert!(WHEEL.contains(&m), "{m}");
        }
        // Each of the segments that show it is as likely as the next: nothing's arranged to look like a near miss. And the pointer's segment is the one landed on.
        let mut on = [0; WHEEL.len()];
        for k in 0..16_000u64 {
            let i = landing(3, 1_798_000_000_000 + k * 37);
            on[i] += 1;
            if k < 40 {
                assert_eq!(under_pointer(wheel_angle(i, SPIN_S + 1.0, SPIN_S)).0, i);
            }
        }
        let spots = WHEEL.iter().filter(|m| **m == 3).count();
        for (i, m) in WHEEL.iter().enumerate() {
            let share = on[i] as f32 / 16_000.0 * spots as f32;
            assert!(if *m == 3 { (0.85..1.15).contains(&share) } else { on[i] == 0 }, "{i}: {share}");
        }
    }
}
