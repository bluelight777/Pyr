//! YouTube's videos, played in Pyr (0.16.26, Blue, once films sent in a conversation did: "same with youtube
//! videos, allow them to play within PYr").
//!
//! Play on a link's card (`youtube`), and YouTube's own player opens in the picture's place, with its own
//! buttons, bar, captions and quality: Pyr puts nothing over it, as YouTube asks. Its full screen button fills
//! the screen. One plays at a time. Scrolled out of sight, or with another conversation open, it goes on in a
//! corner, from where a click goes back to its message.
//!
//! What runs it is the PC's own browser part, with no window (`webview`). Where there's none (Linux, or a
//! Windows without WebView2) the video opens in the browser, as it did before.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::control::{ChannelId, MessageId};

use crate::app::{Act, PyrApp};
use crate::webview::{Do, Mouse, Said, Size, Web};
use crate::youtube::Video;
use crate::{icons, theme};

/// Pyr's page with YouTube's player in it. (`tell` is heard as `Said::Words`: "state 1", "volume 70",
/// "error 150". The rest is how YouTube's player is spoken to: what its own IFrame API sends.)
const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Pyr</title><meta name="referrer" content="strict-origin-when-cross-origin">
<style>html,body{margin:0;height:100%;background:#000;overflow:hidden}iframe{border:0;width:100%;height:100%;display:block}</style></head><body>
<iframe id="p" src="https://www.youtube.com/embed/{id}?autoplay=1&playsinline=1&rel=0&enablejsapi=1&origin={origin}{start}" allow="autoplay; encrypted-media; fullscreen" allowfullscreen referrerpolicy="strict-origin-when-cross-origin"></iframe>
<script>
const tell = {tell}, it = document.getElementById("p"), at = "https://www.youtube.com", now = {};
const say = (o) => it.contentWindow.postMessage(JSON.stringify(Object.assign({ id: "p", channel: "widget" }, o)), at);
const ask = (func, ...args) => say({ event: "command", func, args });
let heard = false, stopped = false;
const calling = setInterval(() => heard ? clearInterval(calling) : say({ event: "listening" }), 200);
addEventListener("message", (e) => {
  if (e.origin !== at || e.source !== it.contentWindow) return;
  let m; try { m = JSON.parse(e.data); } catch { return; }
  if (!heard) { heard = true; ask("setVolume", {volume}); }
  if (m.event === "onError") tell("error " + Number(m.info));
  const i = m.info; if (!i || typeof i !== "object") return;
  const was = { ...now }; Object.assign(now, i);
  if (now.playerState !== was.playerState) tell("state " + Number(now.playerState));
  if (now.volume !== was.volume || now.muted !== was.muted) tell("volume " + (now.muted ? 0 : Number(now.volume)));
  const v = now.videoData || {};
  if (!stopped && String(v.errorCode).includes(".sps")) { stopped = true; tell("stopped " + Math.floor(now.currentTime || 0) + " " + v.video_id); }
});
const key = (k) => {
  const t = now.currentTime || 0, v = now.volume ?? 100;
  if (k === "play") ask(now.playerState === 1 || now.playerState === 3 ? "pauseVideo" : "playVideo");
  if (k === "back") ask("seekTo", Math.max(0, t - 5), true);
  if (k === "on") ask("seekTo", t + 5, true);
  if (k === "up") { ask("unMute"); ask("setVolume", Math.min(100, v + 10)); }
  if (k === "down") ask("setVolume", Math.max(0, v - 10));
  if (k === "mute") ask(now.muted ? "unMute" : "mute");
};
</script></body></html>"#;

/// What the corner player's over.
#[derive(Clone, Copy, PartialEq)]
enum Over {
    /// A conversation, or a call: under its top edge, on the right.
    Chat,
    /// A page that isn't one: its lower right corner.
    Page,
    /// A program in Pyr's window, which makes room for it: its lower right corner.
    Program,
    /// A share or a game that fills the screen: the lower left, since its own buttons are on the right.
    Full,
}

/// Where the mini player is till it's put somewhere: in its corner, as much of it as there's room for.
fn placed(room: Rect, over: Over, window: Rect, size: Vec2) -> Pos2 {
    let own = pos2(
        if over == Over::Full { room.left() + 18.0 } else { room.right() - size.x - 18.0 },
        if over == Over::Chat { room.top() + 12.0 } else { room.bottom() - size.y - 18.0 },
    );
    inside(window, own, size)
}

/// `at`, moved as little as it takes for something `size` big to be all in the window.
fn inside(window: Rect, at: Pos2, size: Vec2) -> Pos2 {
    let first = window.min + vec2(6.0, 6.0);
    at.clamp(first, (window.max - size - vec2(6.0, 6.0)).max(first))
}

/// The least the mini player's video is wide (YouTube's own buttons can still be hit in it), and the most: all of it's in
/// the window.
fn widths(window: Rect) -> (f32, f32) {
    let most = (window.width() - 12.0).min((window.height() - STRIP - 12.0) * 16.0 / 9.0).max(120.0);
    (LEAST.min(most), most)
}

/// The mini player with its video `w` wide.
fn boxed(w: f32) -> Vec2 {
    vec2(w, (w * 9.0 / 16.0).round() + STRIP)
}

/// The video in the slim window, `room` being what's left there for a page: as wide as that is, but never so tall that it
/// takes more than half of what its strip leaves.
fn docked(room: Vec2) -> Vec2 {
    let h = (room.x * 9.0 / 16.0).min((room.y - STRIP) / 2.0).max(60.0).round();
    vec2((h * 16.0 / 9.0).round().min(room.x), h)
}

/// Where it's kept (`Settings::mini_player`), in this window. It stays by the edges it was put by, however big that gets.
fn kept(window: Rect, [w, x, y]: [i32; 3]) -> Rect {
    let (least, most) = widths(window);
    let size = boxed((w as f32).clamp(least, most));
    let from = |v: i32, low: f32, high: f32, long: f32| if v < 0 { high + (v + 1) as f32 - long } else { low + v as f32 };
    let at = pos2(from(x, window.left(), window.right(), size.x), from(y, window.top(), window.bottom(), size.y));
    Rect::from_min_size(inside(window, at, size), size)
}

/// The other way: how `r` is kept.
fn keep(window: Rect, r: Rect) -> [i32; 3] {
    let from = |low: f32, high: f32, a: f32, b: f32| if a + b > low + high { -((high - b).round().max(0.0) as i32) - 1 } else { (a - low).round().max(0.0) as i32 };
    [r.width().round() as i32, from(window.left(), window.right(), r.left(), r.right()), from(window.top(), window.bottom(), r.top(), r.bottom())]
}

const HOLDS: [[i8; 2]; 8] = [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, -1], [-1, 1], [1, 1]];

/// Where it's taken hold of to pull it by `by` (see [`Pull`]).
fn hold(all: Rect, by: [i8; 2]) -> Rect {
    let span = |v: i8, low: f32, high: f32, deep: f32| match v {
        -1 => (low, low + deep),
        1 => (high - deep, high),
        _ => (low + ANGLE, high - ANGLE),
    };
    let deep = if by[0] != 0 && by[1] != 0 { ANGLE } else { EDGE };
    let ((l, r), (t, b)) = (span(by[0], all.left(), all.right(), deep), span(by[1], all.top(), all.bottom(), deep));
    // (Up at the right there's the cross: only what's over it.)
    Rect::from_min_max(pos2(l, t), pos2(r, if by == [1, -1] { all.top() + EDGE } else { b }))
}

/// Where a video on its card is taken hold of to pull it wider or narrower: the card's own margin beside it and under it, and next to
/// nothing of the video, which is clicked right up to its edges.
fn beside(video: Rect, card: Rect, by: [i8; 2]) -> Rect {
    let corner = card.right_bottom() - vec2(ANGLE + 6.0, ANGLE + 6.0);
    match by {
        [_, 0] => Rect::from_min_max(pos2(video.right() - 1.0, video.top()), pos2(card.right(), corner.y)),
        [0, _] => Rect::from_min_max(pos2(video.left(), video.bottom() - 1.0), pos2(corner.x, card.bottom())),
        _ => Rect::from_min_max(corner, card.right_bottom()),
    }
}

/// Moving it (`by` nothing), or pulling it by an edge or a corner: which (-1 left or top, 1 right or bottom, 0 neither);
/// how it was, and where the pointer took hold.
#[derive(Clone, Copy, Debug)]
pub struct Pull {
    by: [i8; 2],
    was: Rect,
    held: Pos2,
}

impl Pull {
    /// How it is with the pointer at `p`: as wide as takes that edge there, its video's shape kept, and the edges across from
    /// it where they were.
    fn to(&self, p: Pos2, window: Rect) -> Rect {
        if self.by == [0, 0] {
            return Rect::from_min_size(inside(window, self.was.min + (p - self.held), self.was.size()), self.was.size());
        }
        let [h, v] = self.by.map(f32::from);
        let across = self.was.width() + h * (p.x - self.held.x);
        let down = (self.was.height() - STRIP + v * (p.y - self.held.y)) * 16.0 / 9.0;
        let w = match self.by {
            [_, 0] => across,
            [0, _] => down,
            // (By a corner: whichever way it's been taken furthest.)
            _ => across.max(down),
        };
        // (No further than the window goes that way.)
        let room_x = if h < 0.0 { self.was.right() - window.left() } else { window.right() - self.was.left() } - 6.0;
        let room_y = if v < 0.0 { self.was.bottom() - window.top() } else { window.bottom() - self.was.top() } - 6.0;
        let (least, most) = widths(window);
        let most = most.min(room_x).min((room_y - STRIP) * 16.0 / 9.0).max(least);
        let size = boxed(w.clamp(least, most).round());
        let at = pos2(if h < 0.0 { self.was.right() - size.x } else { self.was.left() }, if v < 0.0 { self.was.bottom() - size.y } else { self.was.top() });
        Rect::from_min_size(inside(window, at, size), size)
    }
}

/// The video on its card in the chat, being pulled wider or narrower by its right edge, its foot or the corner between them (0.16.29;
/// Blue: "when it's in it's original spot I also want the ability to resize it, not only when I scroll away then resize").
#[derive(Clone, Copy, Debug)]
pub struct Wider {
    by: [i8; 2],
    was: Vec2,
    held: Pos2,
}

impl Wider {
    /// How wide it is with the pointer at `p`. (By how far that's gone, and nothing else: the chat moves up as a video at its foot
    /// grows, and where the video is by now would have it grow by itself.)
    fn to(&self, p: Pos2, least: f32, most: f32) -> f32 {
        let across = self.was.x + p.x - self.held.x;
        let down = (self.was.y + p.y - self.held.y) * 16.0 / 9.0;
        let w = match self.by {
            [_, 0] => across,
            [0, _] => down,
            // (By the corner: whichever way it's been taken furthest.)
            _ => if (across - self.was.x).abs() >= (down - self.was.x).abs() { across } else { down },
        };
        w.clamp(least, most.max(least)).round()
    }
}

/// How narrow and how wide a video on its card can be, with this much room for it in the chat (`high`: what's seen of the chat).
pub fn wide(room: f32, high: f32) -> (f32, f32) {
    let most = room.min((high * 0.86 - 93.0) * 16.0 / 9.0).max(120.0);
    (LEAST.min(most), most)
}

/// The mini player's video, as it comes, and how narrow it can be made.
const CORNER: Vec2 = vec2(320.0, 180.0);
const LEAST: f32 = 240.0;
/// How far in from its edges it's taken hold of to pull it, and from its corners.
const EDGE: f32 = 6.0;
const ANGLE: f32 = 16.0;
/// Its strip, over that.
const STRIP: f32 = 34.0;
/// As wide as YouTube's player is drawn at its own size; narrower, it's drawn smaller.
const ROOMY: f32 = 576.0;
/// The most pixels its picture has: more isn't seen, and each has to be brought from the graphics card (or, on
/// Linux, drawn by the processor).
const MOST: f32 = if cfg!(windows) { 2560.0 * 1440.0 } else { 1920.0 * 1080.0 };
/// A window that's being dragged wider or narrower: its size once it's been the same for this long.
const SETTLED: Duration = Duration::from_millis(120);

/// Where a video was played: its message. (`private`: in a direct message or a group.)
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    key: String,
    channel: ChannelId,
    message: MessageId,
    private: bool,
}

/// The video that's playing.
pub struct Tube {
    video: Video,
    title: String,
    place: Place,
    web: Web,
    size: Size,
    /// The size it's to have, and since when.
    next: Option<(Size, Instant)>,
    hand: Hand,
    /// YouTube's word for how it's going: 1 playing, 2 paused, 0 over, 3 loading; -1 not begun.
    state: i32,
    /// It's played at all.
    played: bool,
    /// When it was opened, and whether YouTube's player has said anything yet: till it does there's only black.
    opened: Instant,
    heard: bool,
    /// Its full screen button's on, and Pyr's window fills the screen for it.
    full: bool,
    full_on: bool,
    /// The pass its card was last drawn in.
    seen: u64,
    /// Whether it's told that it's watched.
    watched: bool,
    /// The volume it began with has been taken: from then on, what it says is what was turned.
    turned: bool,
}

/// Tells the page what the mouse does over it.
#[derive(Default)]
struct Hand {
    at: Option<(i32, i32)>,
    held: bool,
    /// The last press: when, where, and whether it was the second of two.
    down: Option<(Instant, (i32, i32), bool)>,
}

impl Hand {
    /// The pointer's at `at` (in the page's pixels; `over`: with nothing of Pyr's between them), and the button
    /// was pressed or let go of in this frame.
    fn does(&mut self, at: Option<(i32, i32)>, over: bool, pressed: bool, released: bool, now: Instant) -> Vec<Do> {
        let mut out = Vec::new();
        let on = at.filter(|_| over || self.held);
        if let Some((x, y)) = on {
            if self.at != on {
                out.push(Do::Mouse(Mouse::Move, x, y, self.held));
            }
            if pressed && over && !self.held {
                let twice = self.down.is_some_and(|(t, (a, b), second)| !second && now.duration_since(t) < Duration::from_millis(500) && (a - x).abs() <= 5 && (b - y).abs() <= 5);
                out.push(Do::Mouse(if twice { Mouse::Twice } else { Mouse::Down }, x, y, true));
                (self.down, self.held) = (Some((now, (x, y), twice)), true);
            }
        }
        if released && self.held {
            let (x, y) = on.or(self.at).unwrap_or_default();
            out.push(Do::Mouse(Mouse::Up, x, y, false));
            self.held = false;
        }
        if !over && !self.held && self.at.is_some() {
            out.push(Do::Mouse(Mouse::Leave, 0, 0, false));
            self.at = None;
        } else if on.is_some() {
            self.at = on;
        }
        out
    }
}

/// How big the page is in a picture `r` big, where a point is `scale` pixels. (In a small one everything of its
/// is drawn a little smaller: its buttons would cover most of the video.)
fn sized(r: Vec2, scale: f32) -> Size {
    let (w, h) = ((r.x * scale).round().max(2.0), (r.y * scale).round().max(2.0));
    let k = (MOST / (w * h)).sqrt().min(1.0);
    let smaller = (r.x / ROOMY).clamp(0.7, 1.0);
    Size { w: (w * k).round() as u32, h: (h * k).round() as u32, scale: scale * k * smaller }
}

/// How far into its video a link starts, in seconds ("t=90", "t=1m30s", "start=90", an old one's "#t=90").
pub fn start_of(url: &str) -> Option<u32> {
    let tail = url.split_once(['?', '#']).map_or("", |(_, q)| q).split('#');
    let said = tail.flat_map(|p| p.split('&')).find_map(|kv| kv.strip_prefix("t=").or_else(|| kv.strip_prefix("start=")))?;
    let (mut all, mut n) = (0u32, 0u32);
    let mut any = false;
    for c in said.chars() {
        match c.to_ascii_lowercase() {
            d @ '0'..='9' => (n, any) = (n.checked_mul(10)?.checked_add(u32::from(d) - 48)?, true),
            u @ ('h' | 'm' | 's') if any => {
                let each = match u {
                    'h' => 3600,
                    'm' => 60,
                    _ => 1,
                };
                (all, n) = (all.checked_add(n.checked_mul(each)?)?, 0);
            }
            _ => return None,
        }
    }
    let all = all.checked_add(n)?;
    (any && all > 0 && all < 360_000).then_some(all)
}

/// The page for a video: `v`'s ID has been looked at already (eleven letters, digits, `-` and `_`).
pub(crate) fn page(v: &Video, volume: f32) -> String {
    PAGE.replace("{id}", &v.id)
        .replace("{start}", &start_of(&v.url).map_or(String::new(), |s| format!("&start={s}")))
        .replace("{volume}", &((volume.clamp(0.0, 1.0) * 100.0).round() as i32).to_string())
}

/// Where a video that YouTube stopped goes on, by what the page says of it: how many seconds in, and its ID.
fn goes_on(said: &str) -> Option<String> {
    let (at, id) = said.split_once(' ')?;
    let at: u32 = at.parse().ok()?;
    crate::youtube::is_id(id).then(|| format!("https://www.youtube.com/watch?v={id}&t={at}s"))
}

/// What's done with the strip over the video, once it's out of its card's sight.
#[derive(Default)]
struct Strip {
    /// Close.
    stop: bool,
    /// Its name: to its message.
    back: bool,
    /// Where it's been taken hold of, to move it by.
    held: Option<Pos2>,
}

/// Where something's taken hold of, as that begins.
fn took(ui: &egui::Ui, d: &egui::Response) -> Option<Pos2> {
    ui.input(|i| i.pointer.press_origin().or(i.pointer.interact_pos())).filter(|_| d.drag_started())
}

/// The strip over the video: its name, which goes to its message, and Close. (`moves`: it's moved by it, too.)
fn strip(ui: &mut egui::Ui, strip: Rect, title: &str, moves: bool) -> Strip {
    let p = ui.painter().clone();
    let mut does = Strip::default();
    let r = Rect::from_center_size(pos2(strip.right() - 18.0, strip.center().y), vec2(26.0, 26.0));
    let close = ui.interact(r, ui.id().with("Close"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Close");
    if close.hovered() {
        p.rect_filled(r, theme::r(6), theme::HOVER());
    }
    close.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Close"));
    icons::close(&p, r.shrink(7.0), if close.hovered() { theme::TEXT() } else { theme::MUTED() });
    does.stop = close.clicked();
    let mut left = strip.left() + 12.0;
    if moves {
        // (All of it but the cross.)
        let bar = Rect::from_min_max(strip.min, pos2(strip.right() - 34.0, strip.bottom()));
        let grab = ui.interact(bar, ui.id().with("move"), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Drag to move it. Its edges and corners make it bigger or smaller.");
        let ink = if grab.hovered() || grab.dragged() { theme::MUTED() } else { theme::DIM() };
        for i in 0..6 {
            p.circle_filled(pos2(strip.left() + 11.0 + 5.0 * (i % 2) as f32, strip.center().y + 5.0 * ((i / 2) as f32 - 1.0)), 1.3, ink);
        }
        does.held = took(ui, &grab);
        left = strip.left() + 25.0;
    }
    let words = Rect::from_min_max(pos2(left, strip.top()), pos2(strip.right() - 38.0, strip.bottom()));
    let at = pos2(words.left(), words.center().y);
    let named = crate::emoji::paint_text(&p, at, Align2::LEFT_CENTER, title, theme::font(13.0), Color32::TRANSPARENT, Some(words.width()));
    let b = ui.interact(named.expand2(vec2(4.0, 6.0)).intersect(words), ui.id().with("back"), if moves { Sense::click_and_drag() } else { Sense::click() });
    b.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Go to the video's message"));
    if moves {
        does.held = does.held.or(took(ui, &b));
    }
    let b = b.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if moves { "Go to its message. Drag to move it." } else { "Go to its message" });
    does.back = b.clicked();
    crate::emoji::paint_text(&p, at, Align2::LEFT_CENTER, title, theme::font(13.0), if b.hovered() { theme::LINK() } else { theme::TEXT() }, Some(words.width()));
    does
}

impl Tube {
    fn name(&self) -> String {
        if self.title.is_empty() { "YouTube".to_string() } else { self.title.clone() }
    }

    /// Whether it's this message's video.
    pub fn is(&self, v: &Video, key: &str, message: MessageId) -> bool {
        self.video.id == v.id && self.place.key == key && self.place.message == message
    }

    /// Whether it fills the screen.
    pub fn covering(&self) -> bool {
        self.full
    }

    /// Out of the full screen at once, whatever its page makes of it: it may have stopped answering.
    pub fn leave(&mut self) {
        if std::mem::take(&mut self.full) {
            self.web.does(Do::Run("document.exitFullscreen()".into()));
        }
    }

    /// The graphics card was opened again: its picture has to go to it once more.
    pub fn again(&self) {
        self.web.again();
    }
}

impl PyrApp {
    /// Play, on a video's card. It opens where the card's picture is, `r` big.
    pub(crate) fn tube_play(&mut self, ctx: &egui::Context, st: &AppState, v: &Video, title: &str, key: &str, channel: ChannelId, message: MessageId, r: Vec2) {
        if self.ui.tube_refused || !crate::webview::can() {
            ctx.open_url(egui::OpenUrl::new_tab(&v.url));
            return;
        }
        // (One at a time, films and all.)
        self.tube = None;
        self.films.quiet(&self.engine, None);
        let size = sized(r, ctx.pixels_per_point());
        let web = Web::open(ctx, page(v, st.settings.film_volume), size);
        let place = Place { key: key.to_string(), channel, message, private: st.server(key).is_some_and(|s| s.is_private(channel)) };
        let seen = ctx.cumulative_pass_nr();
        self.tube = Some(Tube { video: v.clone(), title: title.to_string(), place, web, size, next: None, hand: Hand::default(), state: -1, played: false, opened: Instant::now(), heard: false, full: false, full_on: false, seen, watched: true, turned: false });
    }

    /// The video's picture in `r`, on its card (the card's own picture, `still`, till there's one). It's pulled wider or narrower by
    /// the card's edges round it (`card`), between `least` and `most`.
    pub(crate) fn tube_here(&mut self, ui: &mut egui::Ui, r: Rect, card: Rect, (least, most): (f32, f32), round: CornerRadius, still: Option<(egui::TextureId, Rect)>) {
        let pass = ui.ctx().cumulative_pass_nr();
        if let Some(t) = &mut self.tube {
            t.seen = pass;
        }
        let (pointer, down) = ui.input(|i| (i.pointer.interact_pos().or(i.pointer.latest_pos()), i.pointer.primary_down()));
        if !down {
            self.ui.tube_wider = None;
        }
        let holds = [[1, 0], [0, 1], [1, 1]].map(|by| (by, beside(r, card, by)));
        let taken = self.ui.tube_wider.is_some() || pointer.is_some_and(|p| holds.iter().any(|(_, h)| h.contains(p)));
        self.tube_picture(ui, r, round, still, "card", taken);
        let mut hot = self.ui.tube_wider.map(|w| w.by);
        for (by, h) in holds {
            let g = ui.interact(h.intersect(ui.clip_rect()), ui.id().with(("wider", by)), Sense::click_and_drag());
            if let Some(held) = took(ui, &g) {
                self.ui.tube_wider = Some(Wider { by, was: r.size(), held });
            }
            // (Pressed twice: as it comes.)
            if g.double_clicked() {
                self.ui.tube_wide = Some(0);
            }
            if g.hovered() || g.dragged() {
                hot = hot.or(Some(by));
            }
            g.on_hover_text("Drag to make the video bigger or smaller. Double-click for its usual size.");
        }
        if let (Some(w), Some(p)) = (self.ui.tube_wider, pointer) {
            self.ui.tube_wide = Some(w.to(p, least, most) as i32);
            ui.ctx().request_repaint();
        }
        // (Its corner says that it can be pulled: more plainly as the pointer comes to it.)
        let p = ui.painter();
        let ink = if hot.is_some() { theme::EMBER() } else { theme::MUTED() };
        let c = card.right_bottom() - vec2(4.0, 4.0);
        for i in 0..3 {
            let d = 4.0 + 4.0 * i as f32;
            p.line_segment([c - vec2(d, 0.0), c - vec2(0.0, d)], Stroke::new(1.5f32, ink));
        }
        if let Some(by) = hot {
            ui.ctx().set_cursor_icon(match by {
                [_, 0] => egui::CursorIcon::ResizeHorizontal,
                [0, _] => egui::CursorIcon::ResizeVertical,
                _ => egui::CursorIcon::ResizeNwSe,
            });
            p.rect_stroke(r, round, Stroke::new(1.5f32, theme::EMBER()), egui::StrokeKind::Outside);
        }
    }

    /// How wide the video that plays on its card is, with this much room for it in the chat: as I've made it, or as its card comes.
    pub(crate) fn tube_width(&self, st: &AppState, usual: f32, (least, most): (f32, f32)) -> f32 {
        match self.ui.tube_wide.or(st.settings.video_width) {
            Some(w) if w > 0 => (w as f32).clamp(least, most.max(least)),
            _ => usual,
        }
    }

    /// Let go of (or its card's gone from the page meanwhile): how wide it was made is kept.
    fn tube_keep_wide(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        if ctx.input(|i| i.pointer.primary_down()) && self.ui.tube_wider.is_some() {
            return;
        }
        self.ui.tube_wider = None;
        if let Some(w) = self.ui.tube_wide {
            let to = Some(w).filter(|w| *w > 0);
            if st.settings.video_width == to {
                self.ui.tube_wide = None;
            } else {
                acts.push(Act::Settings(pyr_engine::config::Settings { video_width: to, ..st.settings.clone() }));
            }
        }
    }

    /// (`taken`: the pointer's on something over it, or holding on to that: it hears nothing of it.)
    fn tube_picture(&mut self, ui: &mut egui::Ui, r: Rect, round: CornerRadius, still: Option<(egui::TextureId, Rect)>, wher: &'static str, taken: bool) {
        let Some(t) = &mut self.tube else { return };
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, round, Color32::BLACK);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        // (If it says nothing for long, what it shows may say why.)
        let there = t.heard || t.opened.elapsed() > Duration::from_secs(4);
        match (t.web.picture().filter(|_| there), still) {
            (Some((tex, _)), _) => {
                p.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(tex, whole));
            }
            (None, still) => {
                if let Some((tex, uv)) = still {
                    p.add(egui::epaint::RectShape::filled(r, round, Color32::from_gray(150)).with_texture(tex, uv));
                }
                crate::films::spinner(ui, r.center(), 20.0);
            }
        }
        // The size it's to have. (While a window's being dragged, that's another each frame.)
        let want = sized(r.size(), ctx.pixels_per_point());
        if want == t.size {
            t.next = None;
        } else {
            let since = t.next.filter(|n| n.0 == want).map_or_else(Instant::now, |n| n.1);
            t.next = Some((want, since));
            if since.elapsed() >= SETTLED {
                (t.size, t.next) = (want, None);
                t.web.does(Do::Size(want));
            } else {
                ctx.request_repaint_after(SETTLED - since.elapsed().min(SETTLED));
            }
        }
        // The mouse on it is its own.
        let resp = ui.interact(r, ui.id().with(("tube", wher)), Sense::click_and_drag());
        let over = !taken && (resp.contains_pointer() || resp.is_pointer_button_down_on());
        let k = vec2(t.size.w as f32 / r.width().max(1.0), t.size.h as f32 / r.height().max(1.0));
        let within = |q: Pos2| (((q.x - r.left()) * k.x).round() as i32, ((q.y - r.top()) * k.y).round() as i32);
        let (at, pressed, released) = ctx.input(|i| {
            let (down, up) = (i.pointer.primary_pressed(), i.pointer.primary_released());
            // (A tap is over within a frame, and the pointer's gone with it: where it was, then.)
            (if down || up { i.pointer.interact_pos() } else { i.pointer.latest_pos() }.map(within), down, up)
        });
        for what in t.hand.does(at, over, pressed, released, Instant::now()) {
            t.web.does(what);
        }
        if over {
            ctx.set_cursor_icon(t.web.cursor());
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("YouTube: {}", t.title)));
    }

    /// Hears what it says. Once a frame, before anything's drawn.
    pub(crate) fn tube_hear(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let Some(t) = &mut self.tube else { return };
        let mut close = false;
        for said in t.web.said() {
            match said {
                Said::Words(w) => {
                    t.heard = true;
                    let (what, n) = w.split_once(' ').unwrap_or((&w, ""));
                    match (what, n.parse::<f32>()) {
                        ("state", Ok(n)) => {
                            t.state = n as i32;
                            t.played |= t.state == 1;
                        }
                        // (It plays three quarters of a minute for a browser it has its doubts about, and then no more:
                        // it's to be watched in the one that's known to it, then, and so are the next ones.)
                        ("stopped", _) => {
                            tracing::info!("YouTube won't play on here");
                            ctx.open_url(egui::OpenUrl::new_tab(goes_on(n).unwrap_or_else(|| t.video.url.clone())));
                            acts.push(Act::Toast("YouTube stopped that video here, so it's open in your browser, from where it was.".into(), false));
                            (self.ui.tube_refused, close) = (true, true);
                        }
                        ("volume", Ok(n)) => {
                            let v = (n / 100.0).clamp(0.0, 1.0);
                            let mine = st.settings.film_volume;
                            // (It says how loud it is by itself first, before Pyr's word reaches it.)
                            if !t.turned {
                                t.turned = (v - mine).abs() < 0.011;
                            } else if (v - mine).abs() > 0.011 && v > 0.0 {
                                acts.push(Act::Settings(pyr_engine::config::Settings { film_volume: v, ..st.settings.clone() }));
                            }
                        }
                        ("error", Ok(n)) => tracing::info!("a YouTube video can't be played here: {n}"),
                        ("watch", _) => ctx.open_url(egui::OpenUrl::new_tab(if n.starts_with("https://www.youtube.com/") { n } else { &t.video.url })),
                        _ => {}
                    }
                }
                Said::Full(on) => t.full = on,
                Said::Link(u) => {
                    // (It's to be watched there, then: not here as well.)
                    t.web.does(Do::Run("ask(\"pauseVideo\")".into()));
                    if u.starts_with("https://") || u.starts_with("http://") {
                        ctx.open_url(egui::OpenUrl::new_tab(u));
                    } else if u.is_empty() {
                        // (Which one isn't known. They mostly go to the video itself, from where it is.)
                        t.web.does(Do::Run("tell(\"watch \" + (now.videoUrl || \"\") + \"&t=\" + Math.floor(now.currentTime || 0) + \"s\")".into()));
                    }
                }
                Said::Over(why) => {
                    tracing::warn!("YouTube's player ended: {why}");
                    if !t.played {
                        // (It was to be watched: in the browser, then.)
                        ctx.open_url(egui::OpenUrl::new_tab(&t.video.url));
                        acts.push(Act::Toast("Pyr couldn't play that video here, so it's open in your browser.".into(), false));
                    }
                    close = true;
                }
            }
        }
        if close {
            self.tube_stop(ctx);
        }
    }

    pub(crate) fn tube_stop(&mut self, ctx: &egui::Context) {
        if self.tube.take().is_some_and(|t| t.full_on) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
    }

    /// Whether anyone can see Pyr's window: it plays on without, but its pictures aren't taken.
    pub(crate) fn tube_watched(&mut self, on: bool) {
        if let Some(t) = self.tube.as_mut().filter(|t| t.watched != on) {
            t.watched = on;
            t.web.does(Do::Watched(on));
        }
    }

    /// Filling the screen, once its own button for that is pressed. False (and out of it) otherwise.
    pub(crate) fn tube_full_ui(&mut self, ctx: &egui::Context) -> bool {
        let Some(t) = &mut self.tube else { return false };
        if !t.full {
            if std::mem::take(&mut t.full_on) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            return false;
        }
        if !std::mem::replace(&mut t.full_on, true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        t.seen = ctx.cumulative_pass_nr();
        let keys = [(Key::Space, "play"), (Key::K, "play"), (Key::ArrowLeft, "back"), (Key::ArrowRight, "on"), (Key::ArrowUp, "up"), (Key::ArrowDown, "down"), (Key::M, "mute")];
        if crate::films::leaves(ctx) {
            t.leave();
        }
        let pressed: Vec<&str> = ctx.input_mut(|i| keys.iter().filter(|(k, _)| i.consume_key(Modifiers::NONE, *k)).map(|(_, does)| *does).collect());
        for does in pressed {
            t.web.does(Do::Run(format!("key(\"{does}\")")));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let r = ui.max_rect();
            self.tube_picture(ui, r, CornerRadius::ZERO, None, "full", false);
        });
        true
    }

    /// In the slim window (0.16.28; compact.rs) it has a place of its own at the bottom of the page, over the call's buttons
    /// and as wide as the window: there's no corner there that nothing is in. It goes before the page does, so whether its
    /// card's in sight is known from the frame before.
    pub(crate) fn tube_docked(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        self.tube_keep_wide(ctx, st, acts);
        self.ui.tube_pull = None;
        let Some(t) = &self.tube else { return };
        if t.seen + 1 >= ctx.cumulative_pass_nr() {
            return;
        }
        if t.state == 0 && t.played {
            self.tube = None;
            return;
        }
        let title = t.name();
        let size = docked(ctx.available_rect().size());
        let mut does = Strip::default();
        egui::TopBottomPanel::bottom("compact-tube")
            .exact_height(STRIP + size.y)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)))
            .show(ctx, |ui| {
                let all = ui.max_rect();
                ui.painter().hline(all.x_range(), all.top(), Stroke::new(1.0f32, theme::LINE()));
                does = strip(ui, Rect::from_min_size(all.min, vec2(all.width(), STRIP)), &title, false);
                let screen = Rect::from_min_max(pos2(all.left(), all.top() + STRIP), all.max);
                ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
                let r = Rect::from_min_size(pos2((screen.center().x - size.x / 2.0).round(), screen.top()), size);
                self.tube_picture(ui, r, CornerRadius::ZERO, None, "docked", false);
            });
        if does.stop {
            self.tube_stop(ctx);
        } else if does.back {
            self.tube_back();
        }
    }

    /// After the slim window's page: its card went out of sight in this frame, so its own place is to come at once.
    pub(crate) fn tube_after(&mut self, ctx: &egui::Context) {
        if self.tube.as_ref().is_some_and(|t| t.seen + 1 == ctx.cumulative_pass_nr()) {
            ctx.request_repaint();
        }
    }

    /// Out of its card's sight: the mini player, in a corner of the window, with its name, the way back to its message,
    /// and Close over it. It's moved by its strip and pulled bigger or smaller by its edges and corners, and it's as it was
    /// left the next time (0.16.28; Blue: "it's a cool feature but allow me to resize it as well as be able to move it").
    pub(crate) fn tube_corner(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>, full: bool) {
        self.tube_keep_wide(ctx, st, acts);
        let pass = ctx.cumulative_pass_nr();
        // (Off the window's edge the pointer may be nowhere for a while: it's still held.)
        let (pointer, down) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        // (Let go of. Or it's over, or back on its card, in the middle of that: it isn't held the next time it's here.)
        if !down || self.tube.as_ref().is_none_or(|t| t.seen == pass) {
            self.ui.tube_pull = None;
        }
        let Some(t) = &self.tube else { return };
        if t.seen == pass {
            return;
        }
        // (Over when nobody could see its card: done with.)
        if t.state == 0 && t.played {
            (self.tube, self.ui.tube_pull) = (None, None);
            return;
        }
        let title = t.name();
        // (Under the window's own bar, which full screen has none of.)
        let mut screen = ctx.content_rect();
        if !full {
            screen.min.y += crate::titlebar::HEIGHT;
        }
        // (A call's page has its buttons along the bottom: it's under the top there, as in a conversation.)
        let call = self.ui.call_view && !self.ui.home && !self.ui.plugins_open;
        let under_top = Rect::from_min_max(screen.min + vec2(0.0, 48.0), screen.max);
        let chat = self.ui.chat_area.filter(|a| a.0 == pass).map(|a| a.1).or(call.then_some(under_top)).filter(|_| !full);
        let over = if full {
            Over::Full
        } else if self.ui.program_area.is_some() {
            Over::Program
        } else if chat.is_some() {
            Over::Chat
        } else {
            Over::Page
        };
        let room = chat.unwrap_or(screen);
        // Where it's been put. Over what fills the screen, and over a program, that's
        // another place than the one that's kept, till Pyr's closed: made big and low in a conversation, it'd be over the
        // way out of the one and leave next to nothing of the other.
        let put = match over {
            Over::Full => self.ui.tube_else[0],
            Over::Program => self.ui.tube_else[1],
            _ => self.ui.tube_box.or(st.settings.mini_player),
        };
        let mut there = match put {
            Some(k) => kept(screen, k),
            None => {
                let k = ((room.width() - 40.0) / CORNER.x).min((room.height() - STRIP - 40.0) / CORNER.y).clamp(0.55, 1.0);
                let size = boxed((CORNER.x * k).round());
                Rect::from_min_size(placed(room, over, screen, size), size)
            }
        };
        // Being pulled: it's where the pointer takes it, this frame.
        if let (Some(pull), Some(p)) = (self.ui.tube_pull, pointer) {
            there = pull.to(p, screen);
            let to = Some(keep(screen, there));
            match over {
                Over::Full => self.ui.tube_else[0] = to,
                Over::Program => self.ui.tube_else[1] = to,
                _ => self.ui.tube_box = to,
            }
        }
        let size = there.size() - vec2(0.0, STRIP);
        let mut pull = self.ui.tube_pull;
        let mut does = Strip::default();
        // (It's all in the window as it is: egui would keep it there by how big it was the frame before.)
        let shown = egui::Area::new(egui::Id::new("tube-corner")).order(egui::Order::Middle).constrain(false).fixed_pos(there.min).show(ctx, |ui| {
            let (all, _) = ui.allocate_exact_size(size + vec2(0.0, STRIP), Sense::hover());
            let p = ui.painter().clone();
            p.add(egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(130) }.as_shape(all, theme::r(10)));
            p.rect(all, theme::r(10), theme::SIDE(), Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Outside);
            let bar = Rect::from_min_size(all.min, vec2(all.width(), STRIP));
            does = strip(ui, bar, &title, true);
            if let Some(held) = does.held {
                pull = Some(Pull { by: [0, 0], was: all, held });
            }
            let low = CornerRadius { nw: 0, ne: 0, ..theme::r(10) };
            // Its edges and corners, to pull it by. The video's own page is under them, and hears nothing of that: a corner let
            // go of was a click on it, and paused it. (What it has hold of itself it keeps, its bar dragged out to there.)
            let at = ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()));
            let taken = pull.is_some() || at.is_some_and(|p| HOLDS.iter().any(|by| hold(all, *by).contains(p)));
            self.tube_picture(ui, Rect::from_min_max(bar.left_bottom(), all.max), low, None, "corner", taken);
            let mut hot = pull.map(|p| p.by);
            for by in HOLDS {
                let h = ui.interact(hold(all, by), ui.id().with(("pull", by)), Sense::click_and_drag());
                if let Some(held) = took(ui, &h) {
                    pull = Some(Pull { by, was: all, held });
                }
                if h.hovered() || h.dragged() {
                    hot = hot.or(Some(by));
                }
            }
            if let Some(by) = hot {
                ui.ctx().set_cursor_icon(match by {
                    [0, 0] => egui::CursorIcon::Grabbing,
                    [_, 0] => egui::CursorIcon::ResizeHorizontal,
                    [0, _] => egui::CursorIcon::ResizeVertical,
                    [h, v] if h == v => egui::CursorIcon::ResizeNwSe,
                    _ => egui::CursorIcon::ResizeNeSw,
                });
                p.rect_stroke(all, theme::r(10), Stroke::new(1.5f32, theme::EMBER()), egui::StrokeKind::Outside);
            } else if ui.rect_contains_pointer(all) {
                // (Pointed at: a corner that says it can be pulled.)
                for i in 0..3 {
                    let d = 5.0 + 4.0 * i as f32;
                    p.line_segment([all.right_bottom() - vec2(d, 3.0), all.right_bottom() - vec2(3.0, d)], Stroke::new(1.4f32, Color32::from_white_alpha(150)));
                }
            }
        });
        // (Over a program that's open in Pyr's window too.)
        self.ui.over_program.push(crate::plugins::programs::Card { rect: shown.response.rect.expand(1.0), round: theme::rf(10.0) + 1.0 });
        self.ui.tube_pull = pull;
        // Let go of: it's kept.
        if pull.is_none() && let Some(b) = self.ui.tube_box {
            if st.settings.mini_player == Some(b) {
                self.ui.tube_box = None;
            } else {
                acts.push(Act::Settings(pyr_engine::config::Settings { mini_player: Some(b), ..st.settings.clone() }));
            }
        }
        if does.stop {
            self.tube_stop(ctx);
        } else if does.back {
            self.tube_back();
        }
    }

    /// To the message the video was played from.
    fn tube_back(&mut self) {
        if let Some(at) = self.tube.as_ref().map(|t| t.place.clone()) {
            self.go_to_message(&at.key, at.channel, Some(at.message), at.private);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.16.29) Blue: "when it's in it's original spot I also want the ability to resize it". Pulled by its right edge it's as wide as
    /// the pointer goes, by its foot as high; by the corner, whichever's gone furthest; by how far the pointer's gone from where it took
    /// hold, wherever the video's got to by then (the chat moves up as one at its foot grows); never past what there's room for.
    #[test]
    fn a_video_on_its_card_is_pulled_wider() {
        let pull = |by: [i8; 2], to: Vec2| Wider { by, was: vec2(480.0, 270.0), held: pos2(900.0, 500.0) }.to(pos2(900.0, 500.0) + to, LEAST, 1000.0);
        assert_eq!((pull([1, 0], vec2(100.0, 0.0)), pull([1, 0], vec2(-100.0, 300.0))), (580.0, 380.0));
        assert_eq!((pull([0, 1], vec2(500.0, 90.0)), pull([0, 1], vec2(0.0, -45.0))), (640.0, 400.0));
        assert_eq!((pull([1, 1], vec2(200.0, 10.0)), pull([1, 1], vec2(10.0, 180.0)), pull([1, 1], vec2(-160.0, -20.0))), (680.0, 800.0, 320.0));
        // Held still, it stays as it is; and it stops at its least and its most.
        for by in [[1, 0], [0, 1], [1, 1]] {
            assert_eq!(pull(by, Vec2::ZERO), 480.0);
            assert_eq!((pull(by, vec2(-900.0, -900.0)), pull(by, vec2(9e5, 9e5))), (LEAST, 1000.0));
        }
        // What there's room for: the chat's width, and never so high that its card doesn't fit; in a sliver of a chat, that sliver.
        for (room, high) in [(900.0, 800.0), (2400.0, 1200.0), (420.0, 700.0), (200.0, 700.0), (900.0, 260.0), (60.0, 60.0)] {
            let (least, most) = wide(room, high);
            assert!(least <= most && most >= 120.0, "{room} by {high}: {least} to {most}");
            assert!(most <= room.max(120.0) && (most <= 120.0 || most * 9.0 / 16.0 + 93.0 <= high * 0.86 + 0.01), "{room} by {high}: {most}");
        }
        // Where it's taken hold of: just off the video, by the card's edges, never on the video itself (that's YouTube's).
        let (video, card) = (Rect::from_min_size(pos2(300.0, 200.0), vec2(480.0, 270.0)), Rect::from_min_size(pos2(290.0, 150.0), vec2(500.0, 350.0)));
        for by in [[1, 0], [0, 1], [1, 1]] {
            let h = beside(video, card, by);
            assert!(h.is_positive() && h.width() >= 6.0 && h.height() >= 6.0, "{by:?}: {h:?}");
            assert!(!video.shrink(ANGLE + 1.0).intersects(h), "{by:?} is over the video");
        }
    }

    #[test]
    fn a_links_time_is_where_it_starts() {
        for (url, at) in [
            ("https://youtu.be/dkvFcYBznPI?t=42", Some(42)),
            ("https://www.youtube.com/watch?v=dkvFcYBznPI&t=1m30s", Some(90)),
            ("https://www.youtube.com/watch?v=dkvFcYBznPI&t=1h2m3s&list=x", Some(3723)),
            ("https://www.youtube.com/embed/dkvFcYBznPI?start=7", Some(7)),
            ("https://www.youtube.com/watch?v=dkvFcYBznPI#t=15", Some(15)),
            ("https://youtu.be/dkvFcYBznPI#t=1m", Some(60)),
            ("https://www.youtube.com/watch?v=dkvFcYBznPI", None),
            ("https://youtu.be/dkvFcYBznPI?t=0", None),
            ("https://youtu.be/dkvFcYBznPI?t=1%22onload", None),
            ("https://youtu.be/dkvFcYBznPI?t=99999999999", None),
            ("https://youtu.be/dkvFcYBznPI?t=s", None),
        ] {
            assert_eq!(start_of(url), at, "{url}");
        }
    }

    /// Nothing of what somebody wrote gets into the page but an ID that's been looked at and a number.
    #[test]
    fn the_page_has_only_the_video_and_when() {
        let v = Video { id: "dkvFcYBznPI".into(), url: "https://youtu.be/dkvFcYBznPI?t=90&x=\"><script>alert(1)</script>".into() };
        let p = page(&v, 0.7);
        assert!(p.contains("/embed/dkvFcYBznPI?autoplay=1&") && p.contains("&start=90\"") && p.contains("ask(\"setVolume\", 70)"));
        assert!(!p.contains("alert(1)") && p.matches("<script>").count() == 1);
        for left in ["{id}", "{start}", "{volume}"] {
            assert!(!p.contains(left), "{left}");
        }
        assert!(page(&v, 7.0).contains("setVolume\", 100)") && page(&v, f32::NAN).contains("setVolume\", 0)"));
    }

    /// A video that YouTube stops goes on from there, and what's said of it goes nowhere else.
    #[test]
    fn a_stopped_video_goes_on_from_where_it_was() {
        assert_eq!(goes_on("45 aqz-KE-bpKQ").as_deref(), Some("https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=45s"));
        for wrong in ["45", "", "x aqz-KE-bpKQ", "-1 aqz-KE-bpKQ", "45 aqz-KE-bpK", "45 aqz-KE-bpKQ&x=1", "45 undefined", "45 https://evil"] {
            assert_eq!(goes_on(wrong), None, "{wrong}");
        }
        let v = Video { id: "dkvFcYBznPI".into(), url: String::new() };
        assert!(page(&v, 0.5).contains(r#"tell("stopped " + "#));
    }

    #[test]
    fn the_mouse_on_it_is_its_own() {
        let t = Instant::now();
        let mut h = Hand::default();
        let said = |h: &mut Hand, at, over, down, up, ms| h.does(at, over, down, up, t + Duration::from_millis(ms)).iter().map(|d| if let Do::Mouse(m, x, y, held) = d { format!("{m:?} {x},{y}{}", if *held { " held" } else { "" }) } else { unreachable!() }).collect::<Vec<_>>();
        // Nothing while it's elsewhere; once it's over it, where it goes, once each.
        assert!(said(&mut h, Some((5, 5)), false, false, false, 0).is_empty());
        assert_eq!(said(&mut h, Some((10, 10)), true, false, false, 10), ["Move 10,10"]);
        assert!(said(&mut h, Some((10, 10)), true, false, false, 20).is_empty());
        // A click, all in one frame.
        assert_eq!(said(&mut h, Some((10, 11)), true, true, true, 30), ["Move 10,11", "Down 10,11 held", "Up 10,11"]);
        // Another soon after is the second of two; the one after that isn't.
        assert_eq!(said(&mut h, Some((11, 11)), true, true, true, 230), ["Move 11,11", "Twice 11,11 held", "Up 11,11"]);
        assert_eq!(said(&mut h, Some((11, 11)), true, true, true, 330), ["Down 11,11 held", "Up 11,11"]);
        // Dragged off its edge, it's still held; let go of out there, it's left.
        assert_eq!(said(&mut h, Some((20, 11)), true, true, false, 1330), ["Move 20,11", "Down 20,11 held"]);
        assert_eq!(said(&mut h, Some((-30, 11)), false, false, false, 1340), ["Move -30,11 held"]);
        assert_eq!(said(&mut h, Some((-31, 11)), false, false, true, 1350), ["Move -31,11 held", "Up -31,11", "Leave 0,0"]);
        assert!(said(&mut h, Some((-40, 11)), false, false, false, 1360).is_empty());
        // The pointer gone from the window altogether.
        assert_eq!(said(&mut h, Some((3, 3)), true, false, false, 1370), ["Move 3,3"]);
        assert_eq!(said(&mut h, None, false, false, false, 1380), ["Leave 0,0"]);
        // A press that began elsewhere isn't its.
        assert!(said(&mut h, Some((3, 3)), false, true, false, 1390).is_empty());
    }

    #[test]
    fn the_corner_keeps_out_of_the_way_and_in_the_window() {
        let (window, size) = (Rect::from_min_max(pos2(0.0, 24.0), pos2(1200.0, 820.0)), vec2(320.0, 214.0));
        let chat = Rect::from_min_max(pos2(312.0, 72.0), pos2(890.0, 660.0));
        assert_eq!(placed(chat, Over::Chat, window, size), pos2(890.0 - 338.0, 84.0));
        assert_eq!(placed(window, Over::Page, window, size), pos2(862.0, 820.0 - 232.0));
        // (Full screen, a share's own buttons are on the right.)
        assert_eq!(placed(window, Over::Full, window, size), pos2(18.0, 820.0 - 232.0));
        // Put somewhere, it's never out of the window; nor in one with hardly any room.
        assert_eq!(inside(window, pos2(400.0, 300.0), size), pos2(400.0, 300.0));
        assert_eq!(inside(window, pos2(-90.0, 5000.0), size), pos2(6.0, 820.0 - 220.0));
        assert_eq!(inside(Rect::from_min_max(pos2(0.0, 24.0), pos2(200.0, 100.0)), pos2(50.0, 50.0), size), pos2(6.0, 30.0));
    }

    /// Kept as it was left, by the edges it was put by: the window made bigger, one at the right goes along with it.
    #[test]
    fn it_stays_where_its_put() {
        let window = Rect::from_min_max(pos2(0.0, 24.0), pos2(1200.0, 820.0));
        let wider = Rect::from_min_max(pos2(0.0, 24.0), pos2(1900.0, 1040.0));
        let right = Rect::from_min_size(pos2(1200.0 - 30.0 - 480.0, 60.0), boxed(480.0));
        let k = keep(window, right);
        assert_eq!((k, kept(window, k)), ([480, -31, 36], right));
        assert_eq!(kept(wider, k).right_top(), pos2(1900.0 - 30.0, 60.0));
        let left = Rect::from_min_size(pos2(6.0, 820.0 - 6.0 - boxed(300.0).y), boxed(300.0));
        let k = keep(window, left);
        assert_eq!((kept(window, k), kept(wider, k).left_bottom()), (left, pos2(6.0, 1040.0 - 6.0)));
        // Whatever's in the file, and in compact mode's window: all of it's in there, and it's a player's shape.
        let slim = Rect::from_min_max(pos2(0.0, 24.0), pos2(300.0, 380.0));
        for (w, k) in [(slim, k), (slim, [5000, -1, -1]), (window, [i32::MAX, i32::MIN, i32::MAX]), (window, [-4, 0, 0])] {
            let r = kept(w, k);
            assert!(w.contains_rect(r) && (r.width() / (r.height() - STRIP) - 16.0 / 9.0).abs() < 0.02, "{k:?}: {r:?}");
        }
    }

    /// Moved, however slowly: it's as far as the pointer is from where it took hold, and never out of the window.
    #[test]
    fn its_moved_as_the_pointer_goes() {
        let window = Rect::from_min_max(pos2(0.0, 24.0), pos2(1200.0, 820.0));
        let was = Rect::from_min_size(pos2(500.0, 300.0), boxed(320.0));
        let pull = Pull { by: [0, 0], was, held: pos2(520.0, 310.0) };
        for by in [vec2(0.4, 0.0), vec2(-420.0, -110.0)] {
            let r = pull.to(pos2(520.0, 310.0) + by, window);
            assert!((r.min - was.min - by).length() < 0.01 && r.size() == was.size(), "{by:?}: {r:?}");
        }
        assert_eq!(pull.to(pos2(-900.0, 9000.0), window), Rect::from_min_size(pos2(6.0, 814.0 - was.height()), was.size()));
    }

    /// In compact mode's window the video's as wide as that, and leaves the page at least half of what its strip does.
    #[test]
    fn it_has_a_place_of_its_own_in_the_slim_window() {
        use crate::compact::{SLIM, SLIM_LEAST};
        // (What's left for a page: under the window's strip, over the call's buttons and who's in it.)
        let room = |w: Vec2| vec2(w.x, w.y - crate::titlebar::HEIGHT - 68.0 - 38.0);
        assert_eq!(docked(room(SLIM)), vec2(340.0, 191.0));
        for w in [SLIM_LEAST, vec2(300.0, 500.0), vec2(700.0, 420.0)] {
            let (size, room) = (docked(room(w)), room(w));
            assert!(size.x <= room.x && size.y <= (room.y - STRIP) / 2.0 + 0.5, "{w:?}: {size:?}");
            assert!((size.x / size.y - 16.0 / 9.0).abs() < 0.03 && size.y >= 60.0, "{w:?}: {size:?}");
        }
    }

    /// Pulled by an edge or a corner, the ones across from it stay where they are, its video keeps its shape, and it stops at
    /// its least and at the window's edge.
    #[test]
    fn its_pulled_by_its_edges() {
        let window = Rect::from_min_max(pos2(0.0, 24.0), pos2(1200.0, 820.0));
        let was = Rect::from_min_size(pos2(500.0, 300.0), boxed(320.0));
        for by in HOLDS {
            let held = was.center() + vec2(by[0] as f32 * was.width(), by[1] as f32 * was.height()) / 2.0;
            let pull = Pull { by, was, held };
            assert!(hold(was, by).contains(held - vec2(by[0] as f32, by[1] as f32)), "{by:?}: it's taken hold of there");
            assert_eq!(pull.to(held, window), was, "{by:?}: not till it's moved");
            for far in [-2000.0, -60.0, 40.0, 160.0, 3000.0] {
                let r = pull.to(held + vec2(by[0] as f32, by[1] as f32) * far, window);
                assert!(window.contains_rect(r), "{by:?} {far}: {r:?}");
                assert!((r.width() / (r.height() - STRIP) - 16.0 / 9.0).abs() < 0.02 && r.width() >= LEAST, "{by:?} {far}: {r:?}");
                assert!((r.width() > was.width()) == (far > 0.0), "{by:?} {far}: {r:?}");
                let same = |a: f32, b: f32| (a - b).abs() < 0.6;
                assert!(if by[0] < 0 { same(r.right(), was.right()) } else { same(r.left(), was.left()) }, "{by:?} {far}: {r:?}");
                assert!(if by[1] < 0 { same(r.bottom(), was.bottom()) } else { same(r.top(), was.top()) }, "{by:?} {far}: {r:?}");
            }
        }
    }

    #[test]
    fn its_as_big_as_its_seen_and_no_bigger_than_it_need_be() {
        let card = sized(vec2(404.0, 227.0), 1.5);
        assert_eq!((card.w, card.h), (606, 341));
        assert!((card.scale - 1.5 * 404.0 / 576.0).abs() < 0.001 && (sized(vec2(320.0, 180.0), 1.0).scale - 0.7).abs() < 0.001);
        assert_eq!(sized(vec2(900.0, 506.0), 1.25).scale, 1.25);
        let big = sized(vec2(2560.0, 1440.0), 1.5);
        assert_eq!((big.w, big.h), if cfg!(windows) { (2560, 1440) } else { (1920, 1080) });
        assert!((big.scale - if cfg!(windows) { 1.0 } else { 0.75 }).abs() < 0.001);
        assert!(sized(vec2(0.0, 0.0), 1.0).w >= 2);
    }
}
