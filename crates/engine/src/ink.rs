//! Drawing on a screen share (0.16.22, Blue: "Allow people to draw on someone's screen in Pyr"):
//! the lines people draw on each share in the call, how long they stay and how they look; the
//! pen in my hand; and painting them into a picture, for the sharer's own screen
//! (`video::ink_overlay`).
//!
//! Lines are kept where they are on the picture (0 to 1 across it, and down it), so they land on
//! the same spot wherever the share is shown, and at whatever size: a line's thickness is a part
//! of the picture's height too. They go by themselves ([`fade`]): while anyone draws on a share
//! everything on it stays; six seconds after the last bit of drawing it all thins away, so
//! nothing piles up over anyone's screen.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use pyr_proto::control::SessionId;
use pyr_proto::draw::{self, DrawPart, MAX_POINTS};
use pyr_proto::media::track;

use crate::Shared;

/// The colours to draw in, and what each is called: bright enough to stand out on a dark game and
/// a white page alike (each line has a thin dark edge round it, [`EDGE_COLOR`]).
pub const COLORS: [([u8; 3], &str); draw::COLORS] =
    [([0xff, 0x2f, 0x4e], "Flare"), ([0xff, 0xd2, 0x1f], "Sunbeam"), ([0x3d, 0xff, 0x5a], "Volt"), ([0x1f, 0xd4, 0xff], "Ice"), ([0xb4, 0x5c, 0xff], "Nova")];
/// The thicknesses: how much of the picture's height each is, and what it's called.
pub const WIDTHS: [(f32, &str); draw::WIDTHS] = [(0.0045, "Thin"), (0.010, "Medium"), (0.020, "Thick")];
/// The dark edge round every line, so it reads on any picture.
pub const EDGE_COLOR: [u8; 3] = [0x14, 0x10, 0x18];

/// How long everything on a share stays after the last bit of drawing on it, by anyone.
pub const STAYS: Duration = Duration::from_secs(6);
/// How long a line takes to thin away, once its time is up.
pub const GOES: Duration = Duration::from_millis(650);
/// The longest a line stays, however much is drawn after it.
pub const LONGEST: Duration = Duration::from_secs(45);
/// A line whose next point doesn't come for this long is done (its drawer left mid-line).
const LOST: Duration = Duration::from_secs(4);
/// The most lines kept on a share, points kept of one line (a longer one goes on as another), and
/// points kept on a share in all (so nobody can make everyone watching slow by drawing a lot).
const MAX_LINES: usize = 300;
const MAX_LINE_POINTS: usize = 2000;
const MAX_SHARE_POINTS: usize = 40_000;
/// How often the pen's new points are sent.
const SEND_EVERY: Duration = Duration::from_millis(25);
/// Points closer together than this (a fraction of the picture) add nothing to a line.
const CLOSE: f32 = 0.0007;

/// A line on a share.
#[derive(Clone, Debug)]
pub struct Line {
    pub from: SessionId,
    pub id: u16,
    pub color: u8,
    pub width: u8,
    pub points: Vec<(f32, f32)>,
    /// The pen went up.
    pub done: bool,
    /// When its last point came.
    pub at: Instant,
}

#[derive(Default)]
struct Share {
    lines: Vec<Line>,
    /// When anyone last drew on it.
    last: Option<Instant>,
}

/// How thick a line is of its full thickness at `now`: all of it while it stays, thinning to
/// nothing as it goes; none once it's gone. `last`: when anyone last drew on its share.
pub fn fade(line: &Line, last: Option<Instant>, now: Instant) -> Option<f32> {
    let since = |t: Instant| now.saturating_duration_since(t);
    if !line.done && since(line.at) < LOST {
        return Some(1.0);
    }
    let quiet = last.map_or(line.at, |l| l.max(line.at));
    let end = (quiet + STAYS).min(line.at + LONGEST);
    if now < end {
        return Some(1.0);
    }
    let k = since(end).as_secs_f32() / GOES.as_secs_f32();
    (k < 1.0).then(|| 1.0 - k * k)
}

/// What's drawn on every share in the call.
#[derive(Default)]
pub struct Board {
    shares: HashMap<SessionId, Share>,
}

impl Board {
    /// A part of a line drawn on `on`'s share by `from`.
    pub fn add(&mut self, on: SessionId, from: SessionId, p: &DrawPart, now: Instant) {
        if !self.shares.contains_key(&on) {
            // (What's left of shares nobody looks at any more, an earlier call's say, goes.)
            self.shares.retain(|_, s| s.lines.iter().any(|l| fade(l, s.last, now).is_some()));
        }
        let share = self.shares.entry(on).or_default();
        share.last = Some(now);
        match share.lines.iter_mut().rev().find(|l| l.from == from && l.id == p.line && !l.done) {
            Some(l) => {
                let room = MAX_LINE_POINTS.saturating_sub(l.points.len());
                l.points.extend(p.points.iter().take(room));
                l.at = now;
                l.done = p.done;
            }
            None if p.points.is_empty() => {}
            None => share.lines.push(Line { from, id: p.line, color: p.color, width: p.width, points: p.points.clone(), done: p.done, at: now }),
        }
        // (Too many: the oldest go, as if they'd had their time.)
        if share.lines.len() > MAX_LINES {
            let over = share.lines.len() - MAX_LINES;
            share.lines.drain(..over);
        }
        while share.lines.len() > 1 && share.lines.iter().map(|l| l.points.len()).sum::<usize>() > MAX_SHARE_POINTS {
            share.lines.remove(0);
        }
    }

    /// Everything drawn on `on`'s share goes (it ended, or drawing on it was switched off).
    pub fn clear(&mut self, on: SessionId) {
        self.shares.remove(&on);
    }

    /// Each line on `on`'s share now, with how thick it is of its full thickness, the first drawn
    /// first. Those that had their time are let go. False when there are none.
    pub fn each(&mut self, on: SessionId, now: Instant, mut f: impl FnMut(&Line, f32)) -> bool {
        let Some(share) = self.shares.get_mut(&on) else { return false };
        let last = share.last;
        share.lines.retain(|l| fade(l, last, now).is_some());
        if share.lines.is_empty() {
            self.shares.remove(&on);
            return false;
        }
        for l in &share.lines {
            f(l, fade(l, last, now).unwrap_or(0.0));
        }
        true
    }

    /// [`Board::each`]'s lines, copied.
    pub fn lines(&mut self, on: SessionId, now: Instant) -> Vec<(Line, f32)> {
        let mut out = Vec::new();
        self.each(on, now, |l, k| out.push((l.clone(), k)));
        out
    }

    /// What `from` drew on `on`'s share goes (they may no longer draw there).
    pub fn forget(&mut self, on: SessionId, from: SessionId) {
        if let Some(s) = self.shares.get_mut(&on) {
            s.lines.retain(|l| l.from != from);
        }
    }

    /// Only what those in `by` drew on `on`'s share stays (who its sharer lets draw now). Whether
    /// anything went.
    pub fn only(&mut self, on: SessionId, by: &[SessionId]) -> bool {
        let Some(s) = self.shares.get_mut(&on) else { return false };
        let had = s.lines.len();
        s.lines.retain(|l| by.contains(&l.from));
        let went = s.lines.len() < had;
        if s.lines.is_empty() {
            self.shares.remove(&on);
        }
        went
    }

    /// Whether there's anything on `on`'s share.
    pub fn any(&self, on: SessionId) -> bool {
        self.shares.contains_key(&on)
    }
}

/// The call's boards, and a bell for the thread that shows mine on my own screen.
#[derive(Default)]
pub struct Ink {
    pub board: Mutex<Board>,
    changed: Condvar,
    /// How many changes there have been: one that comes just before a wait still ends it.
    changes: AtomicU64,
}

impl Ink {
    pub fn add(&self, on: SessionId, from: SessionId, p: &DrawPart, now: Instant) {
        self.board.lock().add(on, from, p, now);
        self.ring();
    }

    pub fn clear(&self, on: SessionId) {
        self.board.lock().clear(on);
        self.ring();
    }

    /// Wakes whoever waits (the overlay, to stop).
    pub fn ring(&self) {
        // (Under the board's lock, so it can't fall between a waiter's look and its wait.)
        let _b = self.board.lock();
        self.changes.fetch_add(1, Ordering::Relaxed);
        self.changed.notify_all();
    }

    /// How many changes so far, for [`Ink::wait`]: look before reading the board.
    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::Relaxed)
    }

    /// Waits until something's drawn (or cleared, or a ring) after `seen` changes, `most` at the
    /// most.
    pub fn wait(&self, seen: u64, most: Duration) {
        let mut b = self.board.lock();
        if self.changes.load(Ordering::Relaxed) == seen {
            self.changed.wait_for(&mut b, most);
        }
    }
}

/// The pen in my hand: the line it's drawing (while it's down), and what's drawn but not sent.
#[derive(Default)]
pub struct Pen {
    line: Option<InHand>,
    out: Vec<(SessionId, DrawPart)>,
    /// `out` is being sent ([`send_loop`]).
    sending: bool,
}

struct InHand {
    on: SessionId,
    id: u16,
    color: u8,
    width: u8,
    last: (f32, f32),
    points: usize,
}

impl InHand {
    fn part(&self, points: Vec<(f32, f32)>, done: bool) -> DrawPart {
        DrawPart { line: self.id, color: self.color, width: self.width, done, points }
    }
}

impl Pen {
    /// To send, with the part before it if they're the same line's and fit in one message.
    fn queue(&mut self, on: SessionId, part: DrawPart) {
        if let Some((o, last)) = self.out.last_mut() {
            if *o == on && last.line == part.line && !last.done && last.points.len() + part.points.len() <= MAX_POINTS {
                last.points.extend(part.points);
                last.done = part.done;
                return;
            }
        }
        self.out.push((on, part));
    }
}

/// The pen down at `at` on `on`'s share, which I'm watching and whose sharer let me draw on it (not
/// otherwise: the server would only refuse it).
pub fn start(shared: &Arc<Shared>, on: SessionId, color: u8, width: u8, at: (f32, f32)) {
    let Some(me) = me(shared) else { return };
    end(shared);
    let let_in = {
        let st = shared.state.read_recursive();
        let s = st.call.as_ref().and_then(|c| st.server(&c.server_key));
        s.and_then(|s| s.voice.get(&on)).is_some_and(|p| p.tracks.iter().any(|t| t.id == track::SCREEN && t.draw && t.draw_by.contains(&me)))
    };
    if !let_in {
        return;
    }
    let id = shared.next_line.fetch_add(1, Ordering::Relaxed) as u16;
    let line = InHand { on, id, color: color.min(draw::COLORS as u8 - 1), width: width.min(draw::WIDTHS as u8 - 1), last: at, points: 1 };
    let part = line.part(vec![at], false);
    let mut pen = shared.pen.lock();
    pen.queue(on, part.clone());
    pen.line = Some(line);
    let sending = std::mem::replace(&mut pen.sending, true);
    drop(pen);
    shared.ink.add(on, me, &part, Instant::now());
    if !sending {
        shared.rt.spawn(send_loop(shared.clone()));
    }
}

/// The pen moved to `at` (while it's down).
pub fn to(shared: &Arc<Shared>, at: (f32, f32)) {
    let Some(me) = me(shared) else { return };
    let mut pen = shared.pen.lock();
    let Some(l) = pen.line.as_mut() else { return };
    if (at.0 - l.last.0).abs() < CLOSE && (at.1 - l.last.1).abs() < CLOSE {
        return;
    }
    // (A very long line goes on as another, from where the pen is.)
    if l.points >= MAX_LINE_POINTS {
        let (on, color, width, last) = (l.on, l.color, l.width, l.last);
        drop(pen);
        start(shared, on, color, width, last);
        return to(shared, at);
    }
    l.last = at;
    l.points += 1;
    let (on, part) = (l.on, l.part(vec![at], false));
    pen.queue(on, part.clone());
    drop(pen);
    shared.ink.add(on, me, &part, Instant::now());
}

/// The pen up.
pub fn end(shared: &Arc<Shared>) {
    let mut pen = shared.pen.lock();
    let Some(l) = pen.line.take() else { return };
    let (on, part) = (l.on, l.part(Vec::new(), true));
    pen.queue(on, part.clone());
    drop(pen);
    if let Some(me) = me(shared) {
        shared.ink.add(on, me, &part, Instant::now());
    }
}

fn me(shared: &Shared) -> Option<SessionId> {
    shared.call.lock().as_ref().map(|c| c.session)
}

/// Who may draw on `on`'s share, as the server says it now (nobody: it ended, or its sharer takes
/// no drawing): what anyone else drew on it goes, for everyone looking and for them, and if that's
/// me the pen's up.
pub fn let_draw(shared: &Shared, on: SessionId, by: &[SessionId]) {
    if me(shared).is_none_or(|me| !by.contains(&me)) {
        let mut pen = shared.pen.lock();
        if pen.line.as_ref().is_some_and(|l| l.on == on) {
            pen.line = None;
        }
        pen.out.retain(|(o, _)| *o != on);
    }
    let went = shared.ink.board.lock().only(on, by);
    if went {
        shared.ink.ring();
        (shared.repaint)();
    }
}

/// Sends what I draw, a part every [`SEND_EVERY`] while there's something to send, until the pen's
/// up and it's all sent (or the call's over).
async fn send_loop(shared: Arc<Shared>) {
    loop {
        tokio::time::sleep(SEND_EVERY).await;
        let call = shared.call.lock();
        let mut pen = shared.pen.lock();
        let Some(c) = call.as_ref() else {
            *pen = Pen::default();
            return;
        };
        let out = std::mem::take(&mut pen.out);
        if out.is_empty() && pen.line.is_none() {
            pen.sending = false;
            return;
        }
        drop(pen);
        for (on, part) in &out {
            c.send_ink(*on, part);
        }
    }
}

/// Someone's drawing came ([`pyr_proto::control::Event::Drawn`]): opened, and put on the board
/// it's for. Not from someone I've blocked, nor from someone its sharer hasn't let draw on it (the
/// server doesn't pass those on either; this is my own Pyr making sure).
pub fn on_drawn(shared: &Arc<Shared>, key: &str, from: SessionId, on: SessionId, epoch: u16, seq: u32, data: &[u8]) {
    let opened = {
        let call = shared.call.lock();
        let Some(c) = call.as_ref().filter(|c| c.server_key == key) else { return };
        if from == c.session {
            return;
        }
        c.open_ink(from, on, epoch, seq, data)
    };
    let Some(part) = opened else {
        tracing::debug!(from, on, "couldn't open what someone drew");
        return;
    };
    {
        let st = shared.state.read_recursive();
        let Some(s) = st.server(key) else { return };
        let uid = s.voice.get(&from).map(|p| p.user_id.clone());
        let let_in = s.voice.get(&on).is_some_and(|p| p.tracks.iter().any(|t| t.id == track::SCREEN && t.draw && t.draw_by.contains(&from)));
        if !let_in || uid.is_some_and(|u| st.blocked.contains(&u)) {
            return;
        }
    }
    shared.ink.add(on, from, &part, Instant::now());
    (shared.repaint)();
}

// ---------------------------------------------------------------------------- how a line looks

/// A line ready to paint: its points and thickness in pixels.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub points: Vec<(f32, f32)>,
    /// Half the line's thickness, and how far its dark edge goes past it.
    pub half: f32,
    pub edge: f32,
    pub color: [u8; 3],
}

/// `line` on a picture `w` by `h` pixels, `k` of its full thickness ([`fade`]).
pub fn stroke(line: &Line, k: f32, w: f32, h: f32) -> Stroke {
    let (half, edge) = thickness(line, k, h);
    Stroke { points: path(line, w, h), half, edge, color: COLORS[(line.color as usize).min(COLORS.len() - 1)].0 }
}

/// Where a line goes on a picture `w` by `h` pixels, smoothed: its points in pixels (what takes
/// the time of [`stroke`]: worth keeping while the line and the picture's size stay the same).
pub fn path(line: &Line, w: f32, h: f32) -> Vec<(f32, f32)> {
    let pts: Vec<(f32, f32)> = line.points.iter().map(|&(x, y)| (x * w, y * h)).collect();
    thin_out(&smooth(&pts), 0.25)
}

/// Half a line's thickness on a picture `h` pixels high, `k` of its full thickness, and how far its
/// dark edge goes past it.
pub fn thickness(line: &Line, k: f32, h: f32) -> (f32, f32) {
    let full = (WIDTHS[(line.width as usize).min(WIDTHS.len() - 1)].0 * h / 2.0).max(0.9);
    (full * k, (full * 0.3).clamp(1.0, 3.5) * k)
}

/// Fewer points for the same line: those a straight step past them would miss by less than `off`
/// pixels are let go (a smooth curve's many points become a few long steps: far less to paint).
pub fn thin_out(p: &[(f32, f32)], off: f32) -> Vec<(f32, f32)> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let miss = |a: (f32, f32), b: (f32, f32), q: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 { (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        (q.0 - a.0 - t * dx).hypot(q.1 - a.1 - t * dy)
    };
    let mut out = vec![p[0]];
    let mut from = 0;
    let mut to = 1;
    while to + 1 < p.len() {
        // (As far on as every point passed over stays within `off` of the straight step.)
        let next = to + 1;
        if next - from <= 64 && p[from + 1..next].iter().all(|&q| miss(p[from], p[next], q) <= off) {
            to = next;
        } else {
            out.push(p[to]);
            from = to;
            to = from + 1;
        }
    }
    out.push(p[p.len() - 1]);
    out
}

/// A smooth line through where the pen went: curves between the middles of its steps (each step's
/// end the curve's control point), as drawing programs do. A hand's little jitters go; its shape
/// stays.
pub fn smooth(p: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let mut out = Vec::with_capacity(p.len() * 3);
    out.push(p[0]);
    let mut from = mid(p[0], p[1]);
    out.push(from);
    for i in 1..p.len() - 1 {
        let (c, to) = (p[i], mid(p[i], p[i + 1]));
        // (As many steps as the curve is long: about one every 4 pixels.)
        let len = (c.0 - from.0).hypot(c.1 - from.1) + (to.0 - c.0).hypot(to.1 - c.1);
        let steps = ((len / 4.0).ceil() as usize).clamp(1, 12);
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            out.push((u * u * from.0 + 2.0 * u * t * c.0 + t * t * to.0, u * u * from.1 + 2.0 * u * t * c.1 + t * t * to.1));
        }
        from = to;
    }
    out.push(p[p.len() - 1]);
    out
}

/// The part of a picture the strokes are in (left, top, right, bottom in pixels), a little round
/// them.
pub fn bounds(strokes: &[Stroke]) -> Option<(f32, f32, f32, f32)> {
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for s in strokes {
        let r = s.half + s.edge + 2.0;
        for &(x, y) in &s.points {
            let c = b.get_or_insert((x, y, x, y));
            *c = (c.0.min(x - r), c.1.min(y - r), c.2.max(x + r), c.3.max(y + r));
        }
    }
    b
}

/// Paints strokes into a picture of their own `w` by `h` pixels, whose top left corner is at
/// `(x0, y0)`: BGRA with the colours multiplied by the alpha, as Windows' see-through windows take
/// it. Round ends and corners, smooth edges, each stroke over those before it.
pub fn paint(strokes: &[Stroke], x0: f32, y0: f32, w: usize, h: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(w * h * 4, 0);
    paint_over(strokes, x0, y0, w, h, out);
}

/// [`paint`]'s strokes over what's in the picture already.
pub fn paint_over(strokes: &[Stroke], x0: f32, y0: f32, w: usize, h: usize, out: &mut [u8]) {
    let (mut outer, mut inner): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    for s in strokes {
        let Some((l, t, r, b)) = bounds(std::slice::from_ref(s)) else { continue };
        // This stroke's box in the picture, in whole pixels.
        let bx0 = ((l - x0).floor().max(0.0) as usize).min(w);
        let by0 = ((t - y0).floor().max(0.0) as usize).min(h);
        let bx1 = ((r - x0).ceil().max(0.0) as usize).min(w);
        let by1 = ((b - y0).ceil().max(0.0) as usize).min(h);
        let (bw, bh) = (bx1.saturating_sub(bx0), by1.saturating_sub(by0));
        if bw == 0 || bh == 0 {
            continue;
        }
        outer.clear();
        outer.resize(bw * bh, 0);
        inner.clear();
        inner.resize(bw * bh, 0);
        let (ri, ro) = (s.half, s.half + s.edge);
        let pts = &s.points;
        // (A dot: one step of no length.)
        let steps = pts.len().saturating_sub(1).max(1);
        for i in 0..steps {
            let a = pts[i];
            let c = pts.get(i + 1).copied().unwrap_or(a);
            let (ax, ay) = (a.0 - x0 - bx0 as f32, a.1 - y0 - by0 as f32);
            let (cx, cy) = (c.0 - x0 - bx0 as f32, c.1 - y0 - by0 as f32);
            let (dx, dy) = (cx - ax, cy - ay);
            let len2 = dx * dx + dy * dy;
            let reach = ro + 1.0;
            let px0 = ((ax.min(cx) - reach).floor().max(0.0) as usize).min(bw);
            let px1 = ((ax.max(cx) + reach).ceil().max(0.0) as usize).min(bw);
            let py0 = ((ay.min(cy) - reach).floor().max(0.0) as usize).min(bh);
            let py1 = ((ay.max(cy) + reach).ceil().max(0.0) as usize).min(bh);
            for y in py0..py1 {
                let fy = y as f32 + 0.5 - ay;
                let row = y * bw;
                for x in px0..px1 {
                    let fx = x as f32 + 0.5 - ax;
                    let t = if len2 > 0.0 { ((fx * dx + fy * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let (ex, ey) = (fx - t * dx, fy - t * dy);
                    let d2 = ex * ex + ey * ey;
                    if d2 >= reach * reach {
                        continue;
                    }
                    let d = d2.sqrt();
                    let o = ((ro + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                    let n = ((ri + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                    let at = row + x;
                    outer[at] = outer[at].max(o);
                    inner[at] = inner[at].max(n);
                }
            }
        }
        for y in 0..bh {
            for x in 0..bw {
                let (o, n) = (outer[y * bw + x] as u32, inner[y * bw + x] as u32);
                if o == 0 {
                    continue;
                }
                let px = &mut out[((by0 + y) * w + bx0 + x) * 4..][..4];
                over(px, EDGE_COLOR, o);
                over(px, s.color, n);
            }
        }
    }
}

/// Part of a picture, in whole pixels: left, top, right, bottom.
pub type Part = (i32, i32, i32, i32);

/// The least part both are in (an empty one's in any).
pub fn both(a: Part, b: Part) -> Part {
    let empty = |p: Part| p.2 <= p.0 || p.3 <= p.1;
    match (empty(a), empty(b)) {
        (true, true) => (0, 0, 0, 0),
        (true, false) => b,
        (false, true) => a,
        _ => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
    }
}

/// What's drawn on my share as pictures for my own screen, one after another (0.16.23, on Linux:
/// `video::ink_overlay_linux`): each as big as what's drawn, the lines everyone's done with painted
/// once and kept while they stay as they are, so a busy screen only paints the ones on the move.
#[derive(Default)]
pub struct Painter {
    /// The settled lines: which they are, where, and their picture.
    settled: (u64, Part, Vec<u8>),
    /// The last picture: of what, where it goes, and its pixels.
    last: u64,
    pub at: Part,
    /// (BGRA, the colours multiplied by the alpha.)
    pub px: Vec<u8>,
}

/// What a [`Painter`] sees when it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Nothing's drawn.
    Nothing,
    /// The same as last time.
    Same,
    /// Another picture ([`Painter::at`], [`Painter::px`]).
    New,
}

impl Painter {
    /// Looks at what's drawn on `share` now, on a picture `w` by `h` pixels; and whether any of it's
    /// thinning away (each moment another picture).
    pub fn look(&mut self, board: &Mutex<Board>, share: SessionId, now: Instant, w: i32, h: i32) -> (Look, bool) {
        let (mut done, mut live): (Vec<Stroke>, Vec<Stroke>) = (Vec::new(), Vec::new());
        let (mut done_key, mut live_key) = (vec![(w as u64, h as u64, 0, false, 0)], Vec::new());
        let mut fading = false;
        // (The board's held only while its lines are read, not while they're painted.)
        let any = board.lock().each(share, now, |l, k| {
            let s = stroke(l, k, w as f32, h as f32);
            let id = (l.from as u64, l.id as u64, l.points.len(), l.done, k.to_bits());
            if l.done && k == 1.0 {
                done.push(s);
                done_key.push(id);
            } else {
                fading |= k < 1.0;
                live.push(s);
                live_key.push(id);
            }
        });
        if !any {
            let was = std::mem::take(&mut self.last) != 0;
            self.at = (0, 0, 0, 0);
            self.px.clear();
            return (if was { Look::New } else { Look::Nothing }, false);
        }
        let done_key = hash(&done_key);
        let key = hash(&(done_key, live_key)) | 1;
        if key == self.last {
            return (Look::Same, fading);
        }
        self.last = key;
        let part = |s: &[Stroke]| bounds(s).map_or((0, 0, 0, 0), |b| whole(b, w, h));
        if self.settled.0 != done_key {
            let at = part(&done);
            paint(&done, at.0 as f32, at.1 as f32, (at.2 - at.0) as usize, (at.3 - at.1) as usize, &mut self.settled.2);
            (self.settled.0, self.settled.1) = (done_key, at);
        }
        let (sat, spx) = (self.settled.1, &self.settled.2);
        self.at = both(sat, part(&live));
        let (l, t) = (self.at.0, self.at.1);
        let (pw, ph) = ((self.at.2 - l) as usize, (self.at.3 - t) as usize);
        self.px.clear();
        self.px.resize(pw * ph * 4, 0);
        put(spx, sat, &mut self.px, self.at, pw * 4);
        paint_over(&live, l as f32, t as f32, pw, ph, &mut self.px);
        (Look::New, fading)
    }
}

/// `b` in whole pixels, kept on a picture `w` by `h`.
fn whole(b: (f32, f32, f32, f32), w: i32, h: i32) -> Part {
    let (l, t) = ((b.0.floor() as i32).clamp(0, w), (b.1.floor() as i32).clamp(0, h));
    (l, t, (b.2.ceil() as i32).clamp(l, w), (b.3.ceil() as i32).clamp(t, h))
}

/// Copies a picture of the part `from` (its rows one after another) into `to`, a picture whose top
/// left corner is `to_at`'s, `stride` bytes a row; where it's in it.
pub fn put(px: &[u8], from: Part, to: &mut [u8], to_at: Part, stride: usize) {
    let w = (from.2 - from.0).max(0) as usize * 4;
    if w == 0 {
        return;
    }
    let x = (from.0 - to_at.0) as usize * 4;
    for (y, line) in px.chunks_exact(w).enumerate() {
        let at = ((from.1 - to_at.1) as usize + y) * stride + x;
        to[at..at + w].copy_from_slice(line);
    }
}

fn hash(x: &impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

/// `color` at alpha `a` (0 to 255) over a premultiplied BGRA pixel.
fn over(px: &mut [u8], color: [u8; 3], a: u32) {
    let keep = 255 - a;
    for (i, c) in [color[2], color[1], color[0]].into_iter().enumerate() {
        px[i] = ((c as u32 * a + px[i] as u32 * keep + 127) / 255) as u8;
    }
    px[3] = ((255 * a + px[3] as u32 * keep + 127) / 255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(line: u16, points: &[(f32, f32)], done: bool) -> DrawPart {
        DrawPart { line, color: 1, width: 1, done, points: points.to_vec() }
    }

    /// Everything drawn on a share stays while anyone draws on it, then goes by itself six seconds
    /// after the last bit of drawing, thinning away; no line stays past 45 seconds.
    #[test]
    fn drawings_go_by_themselves_once_everyone_stops() {
        let t = Instant::now();
        let at = |s: f32| t + Duration::from_secs_f32(s);
        let mut b = Board::default();
        b.add(1, 7, &part(1, &[(0.1, 0.1), (0.2, 0.2)], true), at(0.0));
        assert_eq!(b.lines(1, at(5.9)).len(), 1, "it stays six seconds");
        // (someone else draws: the first stays with it)
        b.add(1, 8, &part(1, &[(0.5, 0.5)], false), at(5.0));
        b.add(1, 8, &part(1, &[(0.6, 0.5)], true), at(7.0));
        let l = b.lines(1, at(12.9));
        assert_eq!(l.len(), 2, "while there's drawing, everything stays");
        assert!(l.iter().all(|(_, k)| *k == 1.0));
        assert_eq!(l[1].0.points, [(0.5, 0.5), (0.6, 0.5)], "a line's parts make one line");
        // (six seconds after the last bit: both thin away together, and are gone)
        let l = b.lines(1, at(13.3));
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|(_, k)| *k > 0.0 && *k < 1.0), "{:?}", l.iter().map(|x| x.1).collect::<Vec<_>>());
        assert!(b.lines(1, at(13.7)).is_empty());
        assert!(!b.any(1), "nothing kept of it");
        // (someone draws on and on: the first line still goes after 45 seconds)
        b.add(1, 7, &part(2, &[(0.1, 0.1), (0.2, 0.2)], true), at(20.0));
        for s in 0..60 {
            b.add(1, 8, &part(3, &[(0.5, 0.5)], false), at(20.0 + s as f32));
        }
        assert_eq!(b.lines(1, at(64.9)).len(), 2);
        assert_eq!(b.lines(1, at(66.0)).len(), 1, "the first line had its 45 seconds");
        // (a line its drawer never finished, left mid-line: done, and gone with the rest)
        assert!(b.lines(1, at(20.0 + 59.0 + 4.0 + 6.0 + 1.0)).is_empty());
        // (another share's drawings are its own; a share that ends takes its drawings along)
        b.add(2, 7, &part(9, &[(0.3, 0.3)], false), at(100.0));
        assert!(b.lines(1, at(100.0)).is_empty() && b.any(2));
        b.clear(2);
        assert!(!b.any(2));
        // (one nobody looked at again isn't kept for good)
        b.add(5, 7, &part(1, &[(0.3, 0.3)], true), at(200.0));
        b.add(6, 7, &part(1, &[(0.3, 0.3)], true), at(300.0));
        assert!(!b.any(5) && b.any(6));
    }

    /// Someone no longer let draw: what they drew goes, the others' stays.
    #[test]
    fn only_those_let_draw_stay_on_a_share() {
        let t = Instant::now();
        let mut b = Board::default();
        b.add(1, 7, &part(1, &[(0.1, 0.1)], true), t);
        b.add(1, 8, &part(1, &[(0.2, 0.2)], false), t);
        b.add(2, 7, &part(2, &[(0.3, 0.3)], true), t);
        assert!(!b.only(1, &[7, 8]), "both may: nothing goes");
        assert!(b.only(1, &[8]));
        assert_eq!(b.lines(1, t).iter().map(|(l, _)| l.from).collect::<Vec<_>>(), [8]);
        assert_eq!(b.lines(2, t).len(), 1, "another share's are its own");
        assert!(b.only(1, &[]) && !b.any(1), "nobody may: nothing's left");
        assert!(!b.only(1, &[]), "and nothing more to go");
    }

    #[test]
    fn a_board_keeps_no_more_than_it_should() {
        let t = Instant::now();
        let mut b = Board::default();
        for i in 0..400u16 {
            b.add(1, 7, &part(i, &[(0.1, 0.1)], true), t);
        }
        let l = b.lines(1, t);
        assert_eq!((l.len(), l[0].0.id), (MAX_LINES, 100), "the oldest go");
        for _ in 0..200 {
            b.add(1, 7, &part(900, &[(0.5, 0.5); MAX_POINTS], false), t);
        }
        let long = b.lines(1, t).into_iter().find(|(l, _)| l.id == 900).unwrap().0;
        assert_eq!(long.points.len(), MAX_LINE_POINTS);
        // (and no more points than everyone's Pyr can paint at once: the oldest lines go)
        let mut b = Board::default();
        for i in 0..100u16 {
            b.add(4, 7, &part(i, &[(0.5, 0.5); MAX_POINTS], false), t);
            for _ in 0..20 {
                b.add(4, 7, &part(i, &[(0.5, 0.5); MAX_POINTS], false), t);
            }
        }
        let l = b.lines(4, t);
        assert!(l.iter().map(|(l, _)| l.points.len()).sum::<usize>() <= MAX_SHARE_POINTS && l.len() > 20, "{}", l.len());
        assert_eq!(l.last().unwrap().0.id, 99, "the newest stays");
        // (an empty part starts no line)
        b.add(3, 7, &part(1, &[], true), t);
        assert!(b.lines(3, t).is_empty());
    }

    /// The picture of a line: its colour where the pen went, a dark edge round it, nothing anywhere
    /// else; at half thickness half as wide; round at its ends.
    #[test]
    fn a_line_is_painted_where_it_was_drawn() {
        let line = Line { from: 7, id: 1, color: 1, width: 2, points: vec![(0.25, 0.5), (0.75, 0.5)], done: true, at: Instant::now() };
        let (w, h) = (400usize, 400usize);
        let px = |buf: &[u8], x: usize, y: usize| { let p = &buf[(y * w + x) * 4..][..4]; [p[2], p[1], p[0], p[3]] };
        let mut buf = Vec::new();
        let s = stroke(&line, 1.0, w as f32, h as f32);
        // (20 thousandths of 400: 8 pixels wide, 4 either side)
        assert_eq!(s.half, 4.0);
        paint(std::slice::from_ref(&s), 0.0, 0.0, w, h, &mut buf);
        let yellow = COLORS[1].0;
        assert_eq!(px(&buf, 200, 200), [yellow[0], yellow[1], yellow[2], 255], "its colour in the middle");
        assert_eq!(px(&buf, 200, 204)[..3], EDGE_COLOR, "a dark edge");
        assert_eq!(px(&buf, 200, 215), [0; 4], "nothing away from it");
        assert_eq!(px(&buf, 92, 200), [0; 4], "nor past its end");
        assert_eq!(px(&buf, 97, 200)[..3], yellow, "round at its end");
        let mut thin = Vec::new();
        paint(std::slice::from_ref(&stroke(&line, 0.5, w as f32, h as f32)), 0.0, 0.0, w, h, &mut thin);
        assert_eq!(px(&thin, 200, 203), [0; 4], "half as thick as it goes");
        assert_eq!(px(&thin, 200, 200)[..3], yellow);
        // (the same picture, only the part of it the line's in)
        let b = bounds(std::slice::from_ref(&s)).unwrap();
        let (x0, y0) = (b.0.floor(), b.1.floor());
        let (bw, bh) = ((b.2.ceil() - x0) as usize, (b.3.ceil() - y0) as usize);
        assert!(bw < 220 && bh < 24, "{bw}x{bh}");
        let mut part = Vec::new();
        paint(std::slice::from_ref(&s), x0, y0, bw, bh, &mut part);
        for y in 0..bh {
            for x in 0..bw {
                let whole = px(&buf, x + x0 as usize, y + y0 as usize);
                let p = &part[(y * bw + x) * 4..][..4];
                assert_eq!([p[2], p[1], p[0], p[3]], whole, "{x},{y}");
            }
        }
    }

    /// The pictures for my own screen are what painting everything at once gives, whichever lines
    /// are settled; one that's the same isn't painted again; and the last one's empty.
    #[test]
    fn the_pictures_for_my_screen_are_what_is_drawn() {
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        let (w, h) = (320i32, 200i32);
        let b = Mutex::new(Board::default());
        let mut p = Painter::default();
        assert_eq!(p.look(&b, 1, t, w, h), (Look::Nothing, false));
        let whole = |p: &Painter| {
            let mut out = vec![0u8; (w * h * 4) as usize];
            put(&p.px, p.at, &mut out, (0, 0, w, h), w as usize * 4);
            out
        };
        let all = |b: &Mutex<Board>, now: Instant| {
            let s: Vec<Stroke> = b.lock().lines(1, now).iter().map(|(l, k)| stroke(l, *k, w as f32, h as f32)).collect();
            let mut out = Vec::new();
            paint(&s, 0.0, 0.0, w as usize, h as usize, &mut out);
            out
        };
        // One line done, another over it on the move, one that runs off the picture's edge.
        b.lock().add(1, 7, &part(1, &[(0.2, 0.2), (0.6, 0.7)], true), at(0));
        for (i, x) in [0.3f32, 0.4, 0.5, 0.65].into_iter().enumerate() {
            b.lock().add(1, 8, &DrawPart { line: 1, color: 3, width: 2, done: false, points: vec![(x, 0.4)] }, at(100 + i as u64 * 20));
            assert_eq!(p.look(&b, 1, at(100 + i as u64 * 20), w, h), (Look::New, false));
            assert_eq!(whole(&p), all(&b, at(100 + i as u64 * 20)), "point {i}");
        }
        assert_eq!(p.look(&b, 1, at(170), w, h), (Look::Same, false), "nobody drew: the same");
        b.lock().add(1, 8, &DrawPart { line: 1, color: 3, width: 2, done: true, points: vec![] }, at(200));
        b.lock().add(1, 9, &DrawPart { line: 4, color: 0, width: 1, done: true, points: vec![(0.9, 0.95), (1.0, 1.0)] }, at(220));
        assert_eq!(p.look(&b, 1, at(220), w, h).0, Look::New);
        assert_eq!(whole(&p), all(&b, at(220)));
        assert_eq!((p.at.2, p.at.3), (w, h), "kept on the picture");
        // Another size (the monitor's changed): painted again.
        assert_eq!(p.look(&b, 1, at(230), w * 2, h * 2).0, Look::New);
        assert_eq!(p.look(&b, 1, at(240), w, h).0, Look::New);
        // Thinning away: another picture each moment, then an empty one, then nothing.
        let end = 220 + STAYS.as_millis() as u64;
        for ms in [100, 300, 500] {
            assert_eq!(p.look(&b, 1, at(end + ms), w, h), (Look::New, true));
            assert_eq!(whole(&p), all(&b, at(end + ms)));
        }
        assert_eq!(p.look(&b, 1, at(end + 700), w, h), (Look::New, false));
        assert!(p.px.is_empty() && p.at == (0, 0, 0, 0));
        assert_eq!(p.look(&b, 1, at(end + 800), w, h), (Look::Nothing, false));
        assert_eq!(both((0, 0, 0, 0), (3, 4, 5, 6)), (3, 4, 5, 6));
        assert_eq!(both((1, 5, 9, 9), (3, 4, 10, 6)), (1, 4, 10, 9));
    }

    /// A smoothed line starts and ends where the pen did and goes near every point it went
    /// through, without the corners of a jittery hand.
    #[test]
    fn smoothing_keeps_the_shape_and_loses_the_jitter() {
        let hand: Vec<(f32, f32)> = (0..50).map(|i| (i as f32 * 10.0, if i % 2 == 0 { 100.0 } else { 103.0 })).collect();
        let s = smooth(&hand);
        assert_eq!((s[0], *s.last().unwrap()), (hand[0], hand[49]));
        assert!(s.iter().all(|p| p.1 > 99.9 && p.1 < 103.1));
        // (how far it wobbles about its middle, between its ends: half as far as the hand did)
        let wobble = |p: &[(f32, f32)]| p.iter().filter(|p| p.0 > 10.0 && p.0 < 480.0).map(|p| (p.1 - 101.5).abs()).fold(0.0f32, f32::max);
        assert!(wobble(&s) < wobble(&hand) * 0.6, "{} against {}", wobble(&s), wobble(&hand));
        // (as few steps as its shape needs, none further from it than a quarter of a pixel)
        let arc: Vec<(f32, f32)> = (0..400).map(|i| { let a = i as f32 * 0.01; (300.0 + 200.0 * a.cos(), 300.0 + 200.0 * a.sin()) }).collect();
        let few = thin_out(&arc, 0.25);
        assert!(few.len() < 60, "{} of 400 points", few.len());
        assert_eq!((few[0], *few.last().unwrap()), (arc[0], arc[399]));
        for q in &arc {
            let d = few.windows(2).map(|w| {
                let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                let t = (((q.0 - w[0].0) * dx + (q.1 - w[0].1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (q.0 - w[0].0 - t * dx).hypot(q.1 - w[0].1 - t * dy)
            }).fold(f32::MAX, f32::min);
            assert!(d <= 0.26, "{d}");
        }
        assert_eq!(smooth(&[(1.0, 2.0)]), [(1.0, 2.0)], "a dot stays a dot");
    }

    /// How long a busy screen's drawings take to paint (printed: a check of the cost, not a pass
    /// mark).
    #[test]
    fn painting_a_busy_board_is_quick() {
        let lines: Vec<Line> = (0..20)
            .map(|n| Line {
                from: 7,
                id: n,
                color: (n % 5) as u8,
                width: (n % 3) as u8,
                points: (0..300).map(|i| { let a = i as f32 / 300.0 * 9.0; (0.5 + a.cos() * 0.04 * n as f32 / 2.0, 0.5 + a.sin() * 0.04 * n as f32 / 2.0) }).collect(),
                done: true,
                at: Instant::now(),
            })
            .collect();
        let (w, h) = (1920usize, 1080usize);
        let strokes: Vec<Stroke> = lines.iter().map(|l| stroke(l, 1.0, w as f32, h as f32)).collect();
        let mut buf = Vec::new();
        paint(&strokes, 0.0, 0.0, w, h, &mut buf);
        let t = Instant::now();
        for _ in 0..5 {
            paint(&strokes, 0.0, 0.0, w, h, &mut buf);
        }
        let ms = t.elapsed().as_secs_f32() * 200.0;
        eprintln!("20 lines of 300 points on 1920x1080: {ms:.1} ms");
        assert!(ms < 250.0, "{ms} ms");
    }
}
