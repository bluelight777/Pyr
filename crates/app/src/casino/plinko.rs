//! Plinko at the app (0.13.5), as 0.13.28 drew it: on the left, Manual or Auto, the amount (typed,
//! halved or doubled), the difficulty, the rows (8 to 16), what it can pay and Drop a ball; on the
//! right, Meshy's temple behind a triangle of gold pegs that ring and light up as the balls strike
//! them, and the buckets, which are pressed down and lit when a ball lands, its multiple floating
//! up; the last ten buckets down the right. Balls can be dropped one after another while others
//! are still falling. (Sizes, colors and timings measured off 0.13.28's screen and filmed.)

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::casino::plinko::{self as pk, Risk};
use pyr_poker::casino::{Bet, Outcome};
use pyr_poker::net::RoundView;

use super::split::Soon;
use super::{col, look};
use crate::app::PyrApp;
use crate::poker::cards::chips_text;
use crate::theme;

/// From the ring to the first peg, then each row, then into the bucket (seconds: 0.13.28's, as
/// filmed: a tenth of a second a row).
const DROP_S: f32 = 0.22;
const ROW_S: f32 = 0.1;
const LAND_S: f32 = 0.1;
/// How long a struck peg stays lit (0.13.28's, filmed).
const LIT_S: f32 = 0.4;
/// How long a ball stays in its bucket's middle after landing before it's gone (0.13.28's, filmed).
const REST_S: f32 = 0.1;
/// How long a landing's multiple floats over its bucket (0.13.28's, filmed: it fades to nothing).
const FLOAT_S: f32 = 1.4;

/// The column on the board's right for the last results, and how many it shows.
const RESULTS_W: f32 = 70.0;
/// A board narrower than this has no room to give them one (a small page of several, 0.16.30): fewer of them, in the corner the pegs leave.
const NARROW: f32 = 360.0;
const RESULTS_SHOWN: usize = 10;

/// The running Auto play's button (0.13.28's).
const STOP_RED: Color32 = Color32::from_rgb(0xb0, 0x20, 0x2a);
const PEG: Color32 = Color32::from_rgb(0xc8, 0x92, 0x2a);

struct Ball {
    o: pk::Outcome,
    start: Instant,
    /// Pegs struck so far (each rings once), and whether it's in its bucket.
    struck: usize,
    landed: bool,
    /// Where it was drawn the frame before (its streak runs from there).
    last: Option<Pos2>,
}

pub struct PlinkoUi {
    pub chips: u64,
    amount: String,
    pub risk: Risk,
    pub rows: u8,
    auto_tab: bool,
    /// Playing by itself: games left (`auto::FOREVER`: until stopped), and whether a big win
    /// stops it (off unless ticked: wins never stop it otherwise).
    pub auto: super::auto::Auto,
    games: String,
    balls: Vec<Ball>,
    /// Pegs lit (row, peg) and buckets a ball landed in, since when.
    lit: HashMap<(u8, u8), Instant>,
    bounced: HashMap<u8, Instant>,
    /// The last balls' buckets (the bucket, of how many rows, its multiple, when), newest first.
    results: Vec<(u8, u8, u64, Instant)>,
    next_at: Option<Instant>,
}

impl Default for PlinkoUi {
    fn default() -> Self {
        PlinkoUi {
            chips: 100,
            amount: "100".into(),
            risk: Risk::Medium,
            rows: 16,
            auto_tab: false,
            auto: super::auto::Auto { left: 0, big_stops: false },
            games: "0".into(),
            balls: Vec::new(),
            lit: HashMap::new(),
            bounced: HashMap::new(),
            results: Vec::new(),
            next_at: None,
        }
    }
}

/// A multiple as the buckets show it: "10K×", "1.5K×", "110×", "7.5×", "4.0×", "2.79×", "0.29×"
/// (as a big win's words have it too).
pub fn label(x100: u64) -> String {
    pyr_poker::casino::plinko::label(x100)
}

/// The same in as few signs as say it: "110", "4", "1.2", ".29".
fn short(x100: u64) -> String {
    let l = label(x100);
    let l = l.trim_end_matches('×').trim_end_matches(".0");
    l.strip_prefix('0').unwrap_or(l).to_string()
}

/// The smallest a multiple's written.
const SMALL: f32 = 9.0;

/// A bucket's color: yellow in the middle to red at the edges (0.13.28's five, in between
/// for the rows that have more buckets).
fn bucket_color(k: usize, n: usize) -> Color32 {
    let c = n as f32 / 2.0;
    let d = ((k as f32 - c).abs() / c).clamp(0.0, 1.0);
    let stops = [(0.0, (0xff, 0xc8, 0x3a)), (0.25, (0xff, 0xa1, 0x2a)), (0.5, (0xff, 0x7a, 0x1a)), (0.75, (0xf3, 0x4a, 0x2a)), (1.0, (0xe8, 0x1a, 0x3a))];
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if d <= b {
            let t = (d - a) / (b - a);
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            return Color32::from_rgb(m(ca.0, cb.0), m(ca.1, cb.1), m(ca.2, cb.2));
        }
    }
    Color32::from_rgb(0xe8, 0x1a, 0x3a)
}

/// `c` with `white` of white mixed in.
fn whiter(c: Color32, white: f32) -> Color32 {
    let m = |x: u8| (x as f32 + (255.0 - x as f32) * white.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// `a` toward `b` by `t`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The board's geometry for `rows` in the board's panel: the top peg row's center, the spacing
/// across and down, and the pegs', the ball's and the ring's radii.
struct Board {
    top: Pos2,
    dx: f32,
    dy: f32,
    peg_r: f32,
    ball_r: f32,
    ring_r: f32,
    rows: usize,
}

impl Board {
    /// 0.13.28's layout (its pegs found and fitted at 1280 by 800, 1600 by 1000 and 1600 by 700,
    /// 8 to 16 rows, to a tenth of a pixel): the results take a column on the right; the rest
    /// less 24 each side holds the pegs, n + 2 spacings across (or the pegs are as tall as the
    /// panel allows), a little below the panel's middle.
    fn new(panel: Rect, rows: u8) -> Board {
        let n = rows as f32;
        let room = panel.width() - if panel.width() < NARROW { 0.0 } else { RESULTS_W };
        let dx = ((room - 48.0) / (n + 2.0)).min((panel.height() - 77.76) / (2.288 + 0.88 * (n - 1.0))).max(4.0);
        let dy = dx * 0.88;
        let mid = panel.top() + 4.9 + panel.height() / 2.0 - 0.35 * dx;
        let top = pos2(panel.left() + room / 2.0, mid - dy * (n - 1.0) / 2.0);
        // (Pegs and ring as 0.13.28's, at 6x and at each size: the ring no wider than 14.)
        Board { top, dx, dy, peg_r: (dx * 0.12).clamp(2.0, 6.0), ball_r: (dx * 0.32).clamp(4.0, 11.0), ring_r: (dx * 0.43).clamp(8.0, 14.0), rows: rows as usize }
    }

    /// Peg `j` (0 to `row + 2`) of row `row`.
    fn peg(&self, row: usize, j: usize) -> Pos2 {
        pos2(self.top.x + (j as f32 - (row as f32 + 2.0) / 2.0) * self.dx, self.top.y + row as f32 * self.dy)
    }

    /// Bucket `k`'s face (its foot shows 3 under it): 0.13.28's, measured at 6x at 8 and 16 rows.
    fn bucket(&self, k: usize) -> Rect {
        let c = pos2(self.top.x + (k as f32 - self.rows as f32 / 2.0) * self.dx, self.top.y + (self.rows as f32 - 1.0) * self.dy + self.dx * 0.835);
        Rect::from_center_size(c, vec2(self.dx * 0.9, self.dx * 0.79))
    }

    fn ring(&self) -> Pos2 {
        self.top - vec2(0.0, self.dx * 1.43)
    }

    /// Where a ball is `t` seconds after it was dropped, and how many pegs it has struck.
    fn ball_at(&self, path: &[bool], t: f32) -> (Pos2, usize) {
        let contact = self.peg_r + self.ball_r;
        let at_row = |row: usize, rights: usize| -> Pos2 { pos2(self.top.x + (2.0 * rights as f32 - row as f32) * self.dx / 2.0, self.top.y + row as f32 * self.dy - contact) };
        if t < DROP_S {
            let u = t / DROP_S;
            let a = self.ring();
            let b = at_row(0, 0);
            return (pos2(a.x, a.y + (b.y - a.y) * u * u), 0);
        }
        let n = path.len();
        let t = t - DROP_S;
        let i = (t / ROW_S) as usize;
        if i < n {
            let u = (t - i as f32 * ROW_S) / ROW_S;
            let rights = path[..i].iter().filter(|r| **r).count();
            let from = at_row(i, rights);
            let to_rights = rights + path[i] as usize;
            let to = if i + 1 < n {
                at_row(i + 1, to_rights)
            } else {
                let b = self.bucket(to_rights);
                pos2(b.center().x, b.top() - self.ball_r * 0.3)
            };
            // (A little hop off the peg, then down.)
            let hop = self.dy * 0.35;
            let y = from.y + (to.y - from.y) * u * u - hop * 4.0 * u * (1.0 - u) * 0.6;
            return (pos2(from.x + (to.x - from.x) * u, y), i + 1);
        }
        let rights = path.iter().filter(|r| **r).count();
        let b = self.bucket(rights);
        // (Into the bucket's middle, where it rests a moment after landing: 0.13.28's, filmed.)
        let u = ((t - n as f32 * ROW_S) / LAND_S).min(1.0);
        let from = b.top() - self.ball_r * 0.3;
        (pos2(b.center().x, from + (b.center().y - from) * u), n)
    }
}

/// How long a ball takes from the ring into its bucket.
fn fall_s(rows: usize) -> f32 {
    DROP_S + rows as f32 * ROW_S + LAND_S
}

impl PlinkoUi {
    /// A ball let go, which falls as `o` says it did.
    pub fn dropped(&mut self, o: pk::Outcome) {
        self.balls.push(Ball { o, start: Instant::now(), struck: 0, landed: false, last: None });
    }

    /// How long till the last of the balls is in its bucket.
    pub fn falling(&self) -> Duration {
        self.balls.iter().filter(|b| !b.landed).map(|b| Duration::from_secs_f32(fall_s(b.o.rows as usize)).saturating_sub(b.start.elapsed())).max().unwrap_or_default()
    }
}

impl PyrApp {
    pub(super) fn plinko_round(&mut self, r: &RoundView) {
        let Outcome::Plinko(o) = &r.outcome else { return };
        self.poker.casino.plinko.dropped(o.clone());
    }

    pub(super) fn plinko_drop(&mut self, s: &ServerView) {
        let ui = &self.poker.casino.plinko;
        let held: u64 = ui.balls.iter().filter(|b| !b.landed).map(|b| b.o.paid).sum();
        if ui.chips == 0 || ui.chips + held > super::chips_now(s) || self.poker.casino.busy() {
            self.poker.casino.plinko.auto.stop();
            return;
        }
        let Some(commit) = self.next_round(s) else { return self.play_soon(Soon::Plinko) };
        let bet = Bet::Plinko { chips: ui.chips, risk: ui.risk, rows: ui.rows };
        self.played_on(s, commit);
        self.poker.casino.pending = Some(Instant::now());
        self.engine.casino_play(&s.key, commit, bet);
    }

    pub(super) fn plinko_page(&mut self, ui: &mut egui::Ui, s: &ServerView, area: Rect) {
        let now = Instant::now();
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        // The temple behind everything, darkening down the page (0.13.28's: the picture at full
        // brightness under a shade from 39 of 255 at the top to 127 at the foot; fitted on its
        // screen at three sizes).
        super::pics::cover(&p, &ctx, "plinko-back", area, 1376, Color32::WHITE);
        super::vgrad(&p, area, Color32::from_black_alpha(39), Color32::from_black_alpha(127));
        let left = Rect::from_min_size(area.min + vec2(18.0, 18.0), vec2(332.0, area.height() - 36.0));
        let board_r = Rect::from_min_max(pos2(left.right() + 18.0, area.top() + 18.0), area.max - vec2(18.0, 18.0));
        self.plinko_controls(ui, s, left, now);
        let pk_ui = &self.poker.casino.plinko;
        let (risk, rows) = (pk_ui.risk, pk_ui.rows);
        // (Balls still falling keep the board they were dropped on.)
        let shown_rows = pk_ui.balls.last().map(|b| b.o.rows).unwrap_or(rows);
        let shown_risk = pk_ui.balls.last().map(|b| b.o.risk).unwrap_or(risk);
        let b = Board::new(board_r, shown_rows);
        let n = shown_rows as usize;
        // The board: dark glass, two glows behind the pegs (a warm one that swells every 4.8 s,
        // a wide violet one), a thin gold edge, its name in gold edged in black. (0.13.28's,
        // fitted on its screen at rest and at the swell's height, at three sizes and 8 to 16
        // rows: the glows go with the pegs, and past the board's edge.)
        p.rect_filled(board_r, theme::r(22), Color32::from_rgba_unmultiplied(11, 8, 19, 96));
        // (The swell, filmed: 31 of 255 at rest to 38 at its height, in seven steps up over 0.7 s,
        // held 0.8 s, seven down; 2.6 s at rest between.)
        let t = ctx.input(|i| i.time) as f32;
        let swell = ((t * 1.3).sin() * 1.2 - 0.1).clamp(0.0, 1.0);
        let rn = n as f32;
        super::radial(&p, pos2(b.top.x, b.top.y + b.dx * (0.3098 * rn + 0.1584)), b.dx * (0.6103 * rn + 0.37), Color32::from_rgba_unmultiplied(255, 146, 43, (31.0 + 7.0 * swell).round() as u8), Color32::TRANSPARENT);
        super::radial(&p, pos2(b.top.x, b.top.y + b.dx * (0.3943 * rn + 0.2238)), b.dx * (0.7538 * rn + 0.4552), Color32::from_rgba_unmultiplied(132, 72, 220, 31), Color32::TRANSPARENT);
        p.rect_stroke(board_r, theme::r(22), Stroke::new(1.5_f32, col::GOLD.gamma_multiply(0.45)), StrokeKind::Inside);
        super::glow_text(&p, board_r.left_top() + vec2(26.0, 26.0), Align2::LEFT_CENTER, &format!("PLINKO · {} · {} ROWS", shown_risk.name().to_uppercase(), shown_rows), theme::display_font("bebas", 24.0), col::GOLD2, Color32::from_black_alpha(160));
        // The ring the balls drop from, in a warm glow.
        let ring = b.ring();
        // (0.13.28's, filmed: its glow beats, 70 of 255 to 109 and back every 1.4 s; the ring gold
        // at 0.7.)
        super::radial(&p, ring, b.dx * 1.1, Color32::from_rgba_unmultiplied(255, 174, 74, (70.0 + 39.0 * (t * 2.2).sin().abs()).round() as u8), Color32::TRANSPARENT);
        p.circle_stroke(ring, b.ring_r, Stroke::new(1.5_f32, col::GOLD.gamma_multiply(0.7)));
        // Pegs: gold, lit pale with a soft disc around them for a moment when a ball strikes (0.13.28's,
        // filmed: 0.4 s, the disc shrinking to half as it fades).
        let lit_peg = Color32::from_rgb(0xf2, 0xda, 0x91);
        for row in 0..n {
            for j in 0..row + 3 {
                let c = b.peg(row, j);
                let glow = self.poker.casino.plinko.lit.get(&(row as u8, j as u8)).map(|t| (1.0 - (now - *t).as_secs_f32() / LIT_S).max(0.0)).unwrap_or(0.0);
                if glow > 0.0 {
                    p.circle_filled(c, b.dx * 0.5 * (0.5 + 0.5 * glow), Color32::from_rgba_unmultiplied(0xff, 0xd2, 0x78, (81.0 * glow) as u8));
                }
                // (0.13.28's, at 6x: a shadow a third of the peg under it, the shine white at 170.)
                p.circle_filled(c + vec2(0.0, b.peg_r * 0.35), b.peg_r, Color32::from_black_alpha(135));
                p.circle_filled(c, b.peg_r, mix(PEG, lit_peg, glow));
                p.circle_filled(c - vec2(b.peg_r * 0.3, b.peg_r * 0.35), b.peg_r * 0.38, Color32::from_white_alpha(170));
            }
        }
        // Buckets: pressed down and lit when a ball lands, their multiple floating up above.
        let table = pk::table(shown_risk, shown_rows);
        let mut floats = Vec::new();
        // (0.16.29: their multiples all one size, the most the longest of them has room for: "57×" was bigger than the "110×" beside it.)
        // (0.16.30: where that's too small to read, in fewer signs; and where that is too, under the board, what the ends pay and the middle. They lay over each other.)
        let as_big = |said: &dyn Fn(u64) -> String| 20.0 * b.dx * 0.8 / table.iter().map(|m| p.layout_no_wrap(said(*m), theme::bold_font(20.0), Color32::WHITE).size().x).fold(1.0f32, f32::max);
        let (whole, few) = (as_big(&label), as_big(&short));
        let said: Option<(fn(u64) -> String, f32)> = if whole >= SMALL { Some((label, whole.min(21.0))) } else if few >= SMALL { Some((short, few.min(21.0))) } else { None };
        for (k, m) in table.iter().enumerate() {
            let mut r = b.bucket(k);
            let since = self.poker.casino.plinko.bounced.get(&(k as u8)).map(|t| (now - *t).as_secs_f32());
            let mut flash = 0.0;
            if let Some(t) = since {
                // (0.13.28's, filmed at 8 and 16 rows: down 0.19 dx and back in 0.35 s; half white
                // at the landing, its own color again 0.6 s later.)
                if t < 0.35 {
                    r = r.translate(vec2(0.0, (std::f32::consts::PI * t / 0.35).sin() * b.dx * 0.19));
                }
                flash = (1.0 - t / 0.6).max(0.0) * 0.5;
                if t < FLOAT_S {
                    floats.push((b.bucket(k), *m, t));
                }
            }
            let c = bucket_color(k, n);
            // Its foot (its color at 0.45, 3 under the face), the face, a shine over its top two
            // fifths (white at 40): 0.13.28's, at 6x.
            p.rect_filled(r.translate(vec2(0.0, 3.0)), theme::r(6), c.gamma_multiply(0.45));
            p.rect_filled(r, theme::r(6), whiter(c, flash));
            let upper = Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * 0.4));
            p.rect_filled(upper, theme::r(4), Color32::from_white_alpha(40));
            match said {
                Some((said, size)) => {
                    p.text(r.center(), Align2::CENTER_CENTER, said(*m), theme::bold_font(size), Color32::from_rgb(0x2a, 0x08, 0x04));
                }
                None if k == 0 || k == n / 2 || k == n => {
                    p.text(r.center_bottom() + vec2(0.0, 15.0), Align2::CENTER_CENTER, label(*m), theme::bold_font(13.5), whiter(c, 0.35));
                }
                None => {}
            }
        }
        // The multiple floating up from the bucket a ball landed in (0.13.28's, filmed at 8 and 16
        // rows and caught at 3x): bold 15, light gold for a win and salmon for a loss, with a
        // black edge (glow_text's, at 160); from 11.4 over the bucket it rises 40.65 in its first
        // second, easing out, the same at every size, and fades from the landing to nothing.
        for (r, m, t) in floats {
            let a = (1.0 - t / FLOAT_S).max(0.0);
            let rise = 1.0 - (1.0 - t.min(1.0)).powi(3);
            let at = pos2(r.center().x, r.top() - 11.4 - 40.65 * rise);
            let c = if m >= 100 { col::GOLD2 } else { Color32::from_rgb(0xff, 0x9a, 0x6a) };
            super::glow_text(&p, at, Align2::CENTER_CENTER, &label(m), theme::bold_font(15.0), c.gamma_multiply(a), Color32::from_black_alpha((160.0 * a) as u8));
        }
        // The balls, falling.
        let mut struck: Vec<(u8, u8)> = Vec::new();
        let mut landed: Vec<(u8, u8, u64, u64, u64)> = Vec::new();
        let mut sounds = 0;
        for ball in self.poker.casino.plinko.balls.iter_mut() {
            let t = (now - ball.start).as_secs_f32();
            let (pos, hits) = b.ball_at(&ball.o.path, t);
            while ball.struck < hits.min(ball.o.path.len()) {
                let row = ball.struck;
                let rights = ball.o.path[..row].iter().filter(|r| **r).count();
                struck.push((row as u8, (rights + 1) as u8));
                ball.struck += 1;
                sounds += 1;
            }
            if !ball.landed && t >= fall_s(ball.o.path.len()) {
                ball.landed = true;
                landed.push((ball.o.bucket, ball.o.rows, ball.o.multiplier_x100, ball.o.paid, ball.o.chips));
            }
            if t < fall_s(ball.o.path.len()) + REST_S {
                // A faint ghost of it a little past where it was drawn the frame before (0.13.28's:
                // how far back is a frame's travel, so it shows on a slow machine and hardly at
                // all at 60 a second): warm, 1.2 r round, a pale gold half r round in its middle;
                // then one wide warm disc round the ball, the ball, its shine.
                if let Some(last) = ball.last {
                    let ghost = last + (pos - last) * 0.23;
                    if (pos - ghost).length() > 0.5 {
                        p.circle_filled(ghost, b.ball_r * 1.2, Color32::from_rgba_unmultiplied(0xff, 0x92, 0x28, 30));
                        p.circle_filled(ghost, b.ball_r * 0.5, Color32::from_rgba_unmultiplied(0xff, 0xd2, 0x78, 26));
                    }
                }
                p.circle_filled(pos, b.ball_r * 2.2, Color32::from_rgba_unmultiplied(0xff, 0x92, 0x28, 40));
                p.circle_filled(pos, b.ball_r, Color32::from_rgb(0xff, 0xb0, 0x4a));
                p.circle_filled(pos - vec2(b.ball_r * 0.3, b.ball_r * 0.35), b.ball_r * 0.45, Color32::from_rgb(0xff, 0xf6, 0xd8));
                ball.last = Some(pos);
            }
        }
        let rings: Vec<u8> = struck.iter().take(sounds.min(2)).map(|s| s.0).collect();
        let pu = &mut self.poker.casino.plinko;
        for k in struck {
            pu.lit.insert(k, now);
        }
        pu.lit.retain(|_, t| (now - *t).as_secs_f32() < LIT_S + 0.05);
        pu.bounced.retain(|_, t| (now - *t).as_secs_f32() < FLOAT_S);
        pu.balls.retain(|b| !b.landed || (now - b.start).as_secs_f32() < fall_s(b.o.path.len()) + 0.2);
        // Each peg its row's note; a bucket its own, louder when it pays more than the ball cost
        // (and no other win sound), as 0.13.28's.
        for row in rings {
            self.poker.casino.sound_in(0.0, Cue::Peg(row), 0.0, 0.5);
        }
        for (bucket, rows, m, paid, chips) in landed {
            let pu = &mut self.poker.casino.plinko;
            pu.bounced.insert(bucket, now);
            pu.results.insert(0, (bucket, rows, m, now));
            pu.results.truncate(RESULTS_SHOWN);
            let out = (bucket as i32 - rows as i32 / 2).unsigned_abs() as u8;
            self.poker.casino.sound_in(0.0, Cue::Bucket(out), 0.0, if paid > chips { 0.8 } else { 0.5 });
            // (Auto play: the next ball after this one, unless a big win stops it when ticked.)
            let big = m >= 1000;
            // A big win's shown once the bucket's lit and the win's floated up: 1.25 s after the
            // ball lands, as 0.13.28's (filmed: 1.15 and 1.35 s, at 11 times); balls keep
            // dropping under it.
            self.poker.casino.celebrate(paid, chips, false, 1.25);
            if self.poker.casino.plinko.auto.on() && !self.poker.casino.plinko.auto.spun(big) {
                self.poker.casino.plinko.next_at = None;
            }
        }
        // (The balance isn't held while a ball falls: it counts to what the ball pays as it's
        // dropped, and a level reached shows at once, as 0.13.28's do, filmed side by side.)
        // The last buckets, newest at the top of the column on the right, in their buckets'
        // colors (the older ones dimmer).
        let (mut y, most) = if board_r.width() < NARROW { (board_r.top() + 48.0, 4) } else { (board_r.top() + 35.0, RESULTS_SHOWN) };
        for (i, (bucket, rows, m, at)) in self.poker.casino.plinko.results.iter().take(most).enumerate() {
            let fresh = (now - *at).as_secs_f32();
            let a = (fresh / 0.15).min(1.0) * if i == 0 { 1.0 } else { 0.77 };
            // (17 in from the board's right, as 0.13.28's at 1280 and 1600 wide.)
            let r = Rect::from_min_size(pos2(board_r.right() - 17.0 - 56.0, y), vec2(56.0, 30.0));
            p.rect_filled(r, theme::r(7), bucket_color(*bucket as usize, *rows as usize).gamma_multiply(a));
            p.text(r.center(), Align2::CENTER_CENTER, label(*m), theme::bold_font(14.5), Color32::from_rgb(0x2a, 0x08, 0x04).gamma_multiply(a));
            y += 36.0;
        }
        // Auto play's next ball.
        if self.poker.casino.plinko.auto.on() {
            let due = self.poker.casino.plinko.next_at.is_none_or(|t| now >= t);
            if due && !self.poker.casino.busy() {
                self.poker.casino.plinko.next_at = Some(now + Duration::from_millis(420));
                self.plinko_drop(s);
            }
        }
    }

    /// The panel on the left, as 0.13.28's (measured off its screen at 1280 by 800: every row's
    /// place, the sizes of its words and its colours; the panel's always 300 wide).
    fn plinko_controls(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, _now: Instant) {
        let p = ui.painter().clone();
        // (0.16.29: the casino's own lacquer and buttons, and all of it inside the panel: its rows ran out to the panel's edge.)
        look::shadow(&p, r, 18.0, 0.7);
        look::fill(&p, r, 18.0, 1, |_, y| super::mix(look::TOP, look::FOOT, y).gamma_multiply(0.95));
        look::gold_rim(&p, r, 18.0, 1.5, 0.1);
        let (x, w) = (r.left() + 20.0, r.width() - 40.0);
        // The options, then the big button and what it can win. On a page too low for all of that the button's at the panel's foot, and what's over it
        // scrolls: Auto play's was under the page's edge with the casino made bigger, and it went on betting with no way to stop it.
        let tall = if self.poker.casino.plinko.auto_tab { AUTO_TALL } else { MANUAL_TALL };
        let button = if r.height() >= tall {
            let y = self.plinko_options(ui, r);
            Rect::from_min_size(pos2(x, y + 1.0), vec2(w, 54.0))
        } else {
            let button = Rect::from_min_size(pos2(x, r.bottom() - 16.0 - 54.0), vec2(w, 54.0));
            let over = Rect::from_min_max(r.min + vec2(0.0, 8.0), pos2(r.right(), button.top() - 10.0));
            let mut top = ui.new_child(egui::UiBuilder::new().max_rect(over));
            egui::ScrollArea::vertical().id_salt("pk-options").auto_shrink([false, false]).show(&mut top, |ui| {
                let from = ui.max_rect().min - vec2(0.0, 8.0);
                let y = self.plinko_options(ui, Rect::from_min_size(from, vec2(r.width(), tall)));
                ui.allocate_rect(Rect::from_min_max(from + vec2(0.0, 8.0), pos2(from.x + r.width(), y)), Sense::hover());
            });
            button
        };
        self.plinko_go(ui, s, button);
        if r.height() >= tall {
            let pu = &self.poker.casino.plinko;
            let most = pu.chips.saturating_mul(pk::top_x100(pu.risk, pu.rows)) / 100;
            let most = super::lobby::fitted(&p, &format!("The most this ball can win: {}", chips_text(most)), theme::font(15.0), col::MUTED, w, 2);
            p.galley(pos2(x, button.bottom() + 15.0), most, col::MUTED);
        }
    }

    /// Everything in the panel over its big button; how far down that goes.
    fn plinko_options(&mut self, ui: &mut egui::Ui, r: Rect) -> f32 {
        let p = ui.painter().clone();
        let x = r.left() + 20.0;
        let w = r.width() - 40.0;
        let mut y = r.top() + 20.0;
        // (Boxes a pixel lower than the words' rows would put them: 0.13.28's, measured.)
        let at = |x: f32, y: f32| pos2(x, y + 1.0);
        let pill = |ui: &mut egui::Ui, id: &str, rect: Rect, text: &str, on: bool, size: f32| -> egui::Response {
            if on { look::gold_button(ui, rect, ("pk", id), text, size) } else { look::dark_button(ui, rect, ("pk", id), text, size) }
        };
        // Manual or Auto.
        let tab = (w - 8.0) / 2.0;
        let auto_tab = self.poker.casino.plinko.auto_tab;
        if pill(ui, "manual", Rect::from_min_size(pos2(x, y), vec2(tab, 42.0)), "Manual", !auto_tab, 16.0).clicked() {
            self.poker.casino.plinko.auto_tab = false;
        }
        if pill(ui, "auto", Rect::from_min_size(pos2(x + tab + 8.0, y), vec2(tab, 42.0)), "Auto", auto_tab, 16.0).clicked() {
            self.poker.casino.plinko.auto_tab = true;
        }
        y += 66.0;
        // The amount: its field, then halve and double.
        p.text(pos2(x, y), Align2::LEFT_CENTER, "Amount", theme::font(16.0), col::TEXT);
        y += 18.0;
        let field = Rect::from_min_size(at(x, y), vec2(w - 120.0, 40.0));
        well(&p, field);
        let pu = &mut self.poker.casino.plinko;
        let resp = ui.put(
            field.shrink2(vec2(12.0, 6.0)),
            egui::TextEdit::singleline(&mut pu.amount).frame(false).font(theme::bold_font(18.0)).text_color(col::GOLD2).vertical_align(egui::Align::Center),
        );
        if resp.changed() {
            let digits: String = pu.amount.chars().filter(|c| c.is_ascii_digit()).collect();
            pu.amount = digits.clone();
            pu.chips = digits.parse::<u64>().unwrap_or(0).min(pk::MAX_BET);
        }
        if resp.lost_focus() {
            pu.chips = pu.chips.clamp(pk::MIN_BET, pk::MAX_BET);
            pu.amount = pu.chips.to_string();
        }
        let small = |ui: &mut egui::Ui, id: &str, rect: Rect, text: &str| -> bool {
            look::dark_button(ui, rect, ("pk", id), text, 16.5).clicked()
        };
        if small(ui, "half", Rect::from_min_size(at(x + w - 112.0, y), vec2(52.0, 40.0)), "½") {
            let pu = &mut self.poker.casino.plinko;
            pu.chips = (pu.chips / 2).max(pk::MIN_BET);
            pu.amount = pu.chips.to_string();
        }
        if small(ui, "double", Rect::from_min_size(at(x + w - 52.0, y), vec2(52.0, 40.0)), "2×") {
            let pu = &mut self.poker.casino.plinko;
            pu.chips = (pu.chips * 2).clamp(pk::MIN_BET, pk::MAX_BET);
            pu.amount = pu.chips.to_string();
        }
        y += 66.0;
        // The difficulty.
        p.text(pos2(x, y), Align2::LEFT_CENTER, "Difficulty", theme::font(16.0), col::TEXT);
        y += 18.0;
        let widths = [58.0, 84.0, 60.0, 72.0];
        let gap = (w - widths.iter().sum::<f32>()) / 3.0;
        let mut bx = x;
        for (risk, bw) in Risk::ALL.into_iter().zip(widths) {
            let on = self.poker.casino.plinko.risk == risk;
            if pill(ui, risk.name(), Rect::from_min_size(at(bx, y), vec2(bw, 40.0)), risk.name(), on, 15.0).clicked() {
                self.poker.casino.plinko.risk = risk;
            }
            bx += bw + gap;
        }
        y += 66.0;
        // The rows.
        p.text(pos2(x, y), Align2::LEFT_CENTER, "Rows", theme::font(16.0), col::TEXT);
        y += 18.0;
        let track = Rect::from_min_size(at(x + 10.0, y), vec2(w - 82.0, 40.0));
        let rows = self.poker.casino.plinko.rows;
        let mut f = (rows - pk::MIN_ROWS) as f32 / (pk::MAX_ROWS - pk::MIN_ROWS) as f32;
        if look::slider(ui, track, "pk-rows", &mut f) {
            self.poker.casino.plinko.rows = pk::MIN_ROWS + (f * (pk::MAX_ROWS - pk::MIN_ROWS) as f32).round() as u8;
        }
        let vb = Rect::from_min_size(at(x + w - 52.0, y), vec2(52.0, 40.0));
        well(&p, vb);
        p.text(vb.center(), Align2::CENTER_CENTER, rows.to_string(), theme::bold_font(18.0), col::GOLD2);
        y += 60.0;
        let top = pk::top_x100(self.poker.casino.plinko.risk, self.poker.casino.plinko.rows);
        p.text(pos2(x, y), Align2::LEFT_CENTER, format!("Up to {} · pays back 99%", label(top)), theme::font(15.0), col::MUTED);
        if self.poker.casino.plinko.auto_tab {
            // Auto play: how many games (0: until stopped), and whether a big win stops it (both
            // dimmed while it runs).
            let running = self.poker.casino.plinko.auto.on();
            y += 32.0;
            p.text(pos2(x, y), Align2::LEFT_CENTER, "Number of games (0: until you stop it)", theme::font(15.0), col::TEXT);
            y += 18.0;
            let field = Rect::from_min_size(at(x, y), vec2(w, 40.0));
            well(&p, field);
            let pu = &mut self.poker.casino.plinko;
            let resp = ui.put(field.shrink2(vec2(12.0, 6.0)), |ui: &mut egui::Ui| ui.add_enabled(!running, egui::TextEdit::singleline(&mut pu.games).frame(false).font(theme::bold_font(18.0)).text_color(col::GOLD2).vertical_align(egui::Align::Center)));
            if resp.changed() {
                pu.games = pu.games.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
            }
            y += 64.0;
            let mut stop = pu.auto.big_stops;
            let row = Rect::from_center_size(pos2(x + w / 2.0, y - 3.0), vec2(w, 22.0));
            let changed = ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| ui.add_enabled(!running, egui::Checkbox::new(&mut stop, egui::RichText::new("Stop on a big win (10× or more)").font(theme::font(15.0)).color(col::TEXT))).changed()).inner;
            if changed {
                self.poker.casino.plinko.auto.big_stops = stop;
            }
        }
        y + 23.0
    }

    /// The panel's big button, in `at`: a ball, or Auto play begun or stopped.
    fn plinko_go(&mut self, ui: &mut egui::Ui, s: &ServerView, at: Rect) {
        let pu = &self.poker.casino.plinko;
        let ok = pu.chips >= pk::MIN_BET && pu.chips <= super::chips_now(s) && !self.poker.casino.busy();
        if pu.auto_tab {
            let running = pu.auto.on();
            let text = if running { format!("Stop autoplay ({} left)", self.poker.casino.plinko.auto.left_text()) } else { "Start autoplay".to_string() };
            // (0.13.28's words on Start autoplay, pointed at; none while it runs.)
            let tip = if running { "" } else { "Wins never stop it, unless you tick the box above" };
            if big_button(ui, at, &text, running || ok, running, tip) {
                if running {
                    self.poker.casino.plinko.auto.stop();
                } else {
                    let n: u32 = self.poker.casino.plinko.games.parse().unwrap_or(0);
                    self.poker.casino.plinko.auto.left = if n == 0 { super::auto::FOREVER } else { n };
                    self.poker.casino.plinko.next_at = None;
                }
            }
        } else {
            let space = super::keys::pressed(ui.ctx(), super::keys::Move::PlinkoDrop);
            // (0.13.28's words on it, with the key it has.)
            let tip = match super::keys::first_key(super::keys::Move::PlinkoDrop) {
                Some(k) => format!("Click as fast as you like: every ball falls at once ({k} too)"),
                None => "Click as fast as you like: every ball falls at once".to_string(),
            };
            if big_button(ui, at, "Drop a ball", ok, false, &tip) || (space && ok) {
                self.plinko_drop(s);
            }
        }
    }
}

/// How tall the panel is with everything in it: dropping them myself, and with Auto play.
const MANUAL_TALL: f32 = 476.0;
const AUTO_TALL: f32 = 590.0;

/// Where something's written: a groove in the lacquer.
fn well(p: &egui::Painter, r: Rect) {
    look::fill(p, r, 9.0, 1, |_, y| super::mix(Color32::from_rgb(10, 6, 7), Color32::from_rgb(32, 21, 19), y));
    look::gold_rim(p, r, 9.0, 1.0, 0.15);
}

/// The panel's big button: gold (red with white words to stop Auto play, `stop`).
fn big_button(ui: &mut egui::Ui, r: Rect, text: &str, enabled: bool, stop: bool, tip: &str) -> bool {
    let resp = ui.interact(r, ui.id().with(("pk-big", stop)), if enabled { Sense::click() } else { Sense::hover() });
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    if stop {
        look::enamel(ui.painter(), &resp, r, 12.0, STOP_RED);
        look::on_enamel(ui.painter(), r.center(), text, 18.0, Color32::WHITE);
    } else {
        look::face_of(ui.painter(), &resp, r, text, true, enabled);
    }
    enabled && resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The buckets read as 0.13.28's did.
    #[test]
    fn multiples_read_as_on_0_13_28s_buckets() {
        let labels: Vec<String> = [11000, 5700, 2600, 1300, 400, 120, 40, 30, 29, 750, 279, 54, 1_000_000, 50].iter().map(|m| label(*m)).collect();
        assert_eq!(labels, ["110×", "57×", "26×", "13×", "4.0×", "1.2×", "0.4×", "0.3×", "0.29×", "7.5×", "2.79×", "0.54×", "10K×", "0.5×"]);
        // A thousand times or more, as 0.13.28's buckets and "Up to" have them.
        assert_eq!([100_000, 150_000, 280_000, 530_000].map(label), ["1K×", "1.5K×", "2.8K×", "5.3K×"]);
        assert_eq!([11000, 400, 1000, 120, 40, 29, 279, 1_000_000].map(short), ["110", "4", "10", "1.2", ".4", ".29", "2.79", "10K"]);
    }
}
