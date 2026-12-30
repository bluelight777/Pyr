//! Compact mode (0.16.28, Blue, with a picture of the voice channels' list by itself: "Create a brilliant compact
//! mode. Make it look amazing. I want the regular mode/current ui to be default. I want Pyr to have a compact mode
//! that is highly functional."): Pyr's window folded to a slim one, to keep beside a game or a film.
//!
//! One page of it is the call I'm in, on a card of its own lit by its fire (which flares up as people talk), with
//! who's in it, their screens watched right there, and under it the server's channels, voice first. Conversations
//! slide in over it and back out. The call's buttons are along the bottom, wherever I am.
//!
//! It's the same window and the same Pyr ([`PyrApp::pages`] draws this instead): what's open stays open from one to
//! the other. What has no room in it (Settings, a server's settings...) opens the window out for as long as it's
//! there. The full window is how Pyr comes; the button at its top folds it, and the same button opens it out again,
//! each going back to where it was.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2, ViewportCommand, pos2, vec2};
use pyr_engine::config::Settings;
use pyr_engine::desk_window::{Desk, Want, Win};
use pyr_engine::state::{AppState, CallView, RingState, ServerView, VideoKey};
use pyr_proto::control::{ChannelId, ChannelKind, RelationKind, VoiceParticipant, perm};
use pyr_proto::media::track;

use crate::app::{Act, Dialog, PyrApp, VoiceMark, avatar, icon_button, status_dot, voice_marks};
use crate::meter::Style;
use crate::popped::There;
use crate::trail::For;
use crate::{icons, menu, theme};

/// The full window as it opens, and the least it can be.
pub const FULL: Vec2 = vec2(1280.0, 800.0);
pub const FULL_LEAST: Vec2 = vec2(960.0, 600.0);
/// The slim one's, the first time, and the least.
pub const SLIM: Vec2 = vec2(340.0, 660.0);
pub const SLIM_LEAST: Vec2 = vec2(300.0, 380.0);

/// How tall the bar at the top is, and the call's buttons along the bottom.
const HEAD: f32 = 50.0;
const DOCK: f32 = 68.0;
/// Both that and the window's own strip over it: what's at the top of any of its pages.
pub(crate) const TOP: f32 = crate::titlebar::HEIGHT + HEAD;
/// And as much more while my visualizer shows over the call's buttons.
const VOICE: f32 = 22.0;
/// And the strip over those on any page but the call's own: who's in it.
const STRIP: f32 = 38.0;
/// How long a page takes to slide in, in seconds.
const SLIDE: f64 = 0.2;
/// How long the window has to have stayed where it is for that to be kept.
const SETTLED: Duration = Duration::from_millis(900);

/// What the slim window shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Page {
    /// The call I'm in, and the server's channels.
    #[default]
    Channels,
    /// Direct messages and groups, and friends.
    Messages,
    /// A conversation, or a channel's chat.
    Chat,
    /// Who's in it.
    People,
}

impl Page {
    /// How far in it is: deeper ones slide in over the others.
    fn depth(self) -> u8 {
        match self {
            Page::Channels => 0,
            Page::Messages => 1,
            Page::Chat => 2,
            Page::People => 3,
        }
    }
}

/// Where a window was: its size (inside its frame, in points), its corner in the screens' own pixels (a point's as big as
/// the screen it's on has it, and that may be another by the time it's put back), and whether it was maximized.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    size: Vec2,
    at: Option<Pos2>,
    maximized: bool,
}

/// What a page has open on it.
#[derive(Clone, PartialEq, Debug, Default)]
struct Open {
    home: bool,
    dm: Option<(String, ChannelId)>,
    server: Option<String>,
    channel: Option<ChannelId>,
}

/// How big the window's been told to be, and where: told again till it is.
#[derive(Clone, Copy, Debug)]
struct Due {
    /// Its size, and the least it may be (points); its corner, in the screens' pixels (none: wherever it is).
    size: Vec2,
    least: Vec2,
    at: Option<Pos2>,
    /// Whether it's to be maximized, there.
    maximized: bool,
    /// When it was told, when last, and for how long it's waited for.
    since: f64,
    told: f64,
    wait: f64,
    /// How many pixels a point was then: what it's told is made pixels by the screen it's on as it hears it, and the place
    /// or the size is the wrong one where that's another.
    ppp: f32,
    /// How often it was told its place again.
    tries: u8,
    /// It's as big as it was told: there's something to draw it for.
    sized: bool,
}

impl Due {
    /// What the window's told. (`grows`: moved first, then made bigger. The other way round, most of it might be on the next
    /// screen for a moment, which may have another scale. Made smaller, it's the size first, for the same reason.)
    fn tell(&self, grows: bool) -> Vec<ViewportCommand> {
        let place = self.at.map(|at| ViewportCommand::OuterPosition(at / self.ppp));
        let size = [ViewportCommand::MinInnerSize(self.least), ViewportCommand::InnerSize(self.size)];
        if grows { place.into_iter().chain(size).collect() } else { size.into_iter().chain(place).collect() }
    }

    /// What it's told again: `ppp` is what a point is on the screen it's on by now, `at` its corner where its place is to be
    /// made sure of (pixels).
    fn again(&mut self, now: f64, ppp: f32, maximized: bool, at: Option<Pos2>) -> Vec<ViewportCommand> {
        // (Maximized, it takes no size and no place, and whatever it's told of them has it less than the whole screen. Not
        // that it is on Wayland till the desktop's said so, and no more till it's said it isn't: it's told then.)
        if maximized {
            return Vec::new();
        }
        let other = self.other(ppp);
        self.ppp = ppp;
        // (On its way to being that: told a size or a place now, it wouldn't be.)
        if self.maximized {
            return if other { vec![ViewportCommand::MinInnerSize(self.least)] } else { Vec::new() };
        }
        if other {
            self.told = now;
            return self.tell(false);
        }
        if !self.sized && now - self.told > 0.1 {
            self.told = now;
            return vec![ViewportCommand::InnerSize(self.size)];
        }
        if self.off(at) && self.tries < 4 {
            self.tries += 1;
            return self.at.map(|at| ViewportCommand::OuterPosition(at / ppp)).into_iter().collect();
        }
        Vec::new()
    }

    /// The screen it's on by now has another scale than the one it was told on.
    fn other(&self, ppp: f32) -> bool {
        (ppp - self.ppp).abs() > 0.001
    }

    /// It isn't where it was told to be.
    fn off(&self, at: Option<Pos2>) -> bool {
        self.at.zip(at).is_some_and(|(told, at)| (told - at).abs().max_elem() > 2.0)
    }

    /// A frame on the way: what it's told again, and whether it's there (or has been waited for for long enough). `width`
    /// is how wide it is by now, in points; the rest as `again` has it.
    fn step(&mut self, now: f64, slim: bool, width: f32, ppp: f32, maximized: bool, at: Option<Pos2>) -> (Vec<ViewportCommand>, bool) {
        // (The frame it's told in: it's as it was yet, and what's told now comes after all that. Told its place once more
        // there, one that was just maximized wasn't.)
        if now <= self.since {
            return (Vec::new(), false);
        }
        // (Not before it's been told by the scale of the screen it's on: a slow first frame can be longer than the wait.)
        let over = now - self.since > self.wait && (maximized || !self.other(ppp));
        // (Maximized still, it's wide enough for the full one, and not that yet.)
        self.sized |= over || maximized == self.maximized && there(slim, self.size.x, width);
        let again = if over { Vec::new() } else { self.again(now, ppp, maximized, at) };
        let done = over || self.sized && again.is_empty() && (!self.off(at) || self.tries >= 4);
        (again, done)
    }
}

/// How high the line is that stands for a share that's out in a window of its own.
const OUT: f32 = 46.0;
/// How long the button in the middle of a share stays once the pointer's come to rest on that (seconds).
const POINTED: f32 = 1.6;

/// What Hyprland's asked for: the slim window this big (in its own points), or that; when next, and how often it was.
#[derive(Clone, Copy, Debug)]
struct Asked {
    slim: Option<Vec2>,
    want: Want,
    next: f64,
    tries: u8,
}

#[derive(Default)]
pub(crate) struct Compact {
    /// The slim window's up. (`Settings::compact`, but not while something that needs room is open.)
    on: bool,
    /// Looked at the settings yet.
    begun: bool,
    /// It's the slim one's turn, but it's opened out for something that needs the room (Settings...): it folds after, and to
    /// the page it was on if it was the slim one before.
    aside: bool,
    kept: bool,
    /// The full window as it was when it was folded, and what was open in it that the slim one doesn't show.
    full: Option<Spot>,
    apps: bool,
    casino: bool,
    /// The call's stage was what it showed (over the casino, if that was open too).
    stage: bool,
    /// A channel's chat is open over the channels; who's in it, over that; and the friends' half of the messages.
    reading: bool,
    people: bool,
    friends: bool,
    /// The page, the server and the call it was on as of the last frame (none: just folded).
    doing: Option<(Page, Option<String>, Option<ChannelId>)>,
    /// The page last shown, the one a conversation was opened from, and the one it's sliding from (since when).
    page: Page,
    back: Page,
    turn: Option<(Page, f64)>,
    /// What the page has open, and what the one it's sliding from had: that one's drawn as it was, till it's gone.
    shows: Open,
    left: Open,
    /// The channel open on the server I'm at, as last seen: changed by something else (a message gone to), it's shown.
    channel: Option<(String, ChannelId)>,
    /// Where the slim window is, and since when.
    seen: Option<(Spot, Instant)>,
    /// It's been told to stay over the others.
    on_top: bool,
    /// When it last folded or opened out: it comes up out of the dark then.
    changed: Option<f64>,
    /// The size and the place the window's on its way to: till it's as big, nothing's drawn in it.
    due: Option<Due>,
    /// The least it may be, that it couldn't be told while it was maximized on a screen of another scale.
    owed: Option<Vec2>,
    /// What a point was on the screen it was last on, as Windows has it (not zoomed); and how far Pyr's zoomed.
    scale: Option<f32>,
    zoom: f32,
    /// On Hyprland, which gives windows their size and place itself: what asks it for them, what it's asked for now, and
    /// the full window as it had it.
    desk: Option<Desk>,
    asked: Option<Asked>,
    tile: Option<Win>,
    /// It's on its way out of full screen, to be folded, since when.
    leaving: Option<f64>,
}

impl Compact {
    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// The window's not the full one, or it's on its way to being that or not, or it's only that for a while.
    pub(crate) fn busy(&self) -> bool {
        self.on || self.aside || self.due.is_some() || self.leaving.is_some()
    }

    /// The window's opened out only for as long as something needs the room: what's behind that isn't being read.
    pub(crate) fn aside(&self) -> bool {
        self.aside
    }

    /// It's the slim one's turn, and the window's where it goes and as big as it's to be: not on its way from one to the other.
    pub(crate) fn settled(&self) -> bool {
        (self.on || self.aside) && self.due.is_none() && self.leaving.is_none() && self.asked.is_none()
    }

    /// Folded out of the full window, it's the channels first: who's in voice is what it's for.
    fn start(&mut self) {
        (self.reading, self.people, self.channel) = (false, false, None);
        (self.page, self.turn) = (Page::Channels, None);
    }

    /// The channel that's open by now, which something else may have seen to: a message gone to, a notice (it's shown); or
    /// it's gone, or hidden from me, and there's another in its place (nobody asked for that: it's the channels then).
    fn follow(&mut self, now: Option<(String, ChannelId)>, still: impl Fn(&(String, ChannelId)) -> bool) {
        if let (Some(was), Some(now)) = (&self.channel, &now)
            && was != now
        {
            let still = still(was);
            if !still || was.0 == now.0 {
                (self.reading, self.people) = (still, false);
            }
        }
        self.channel = now;
    }

    /// Something opened a conversation: it's what's shown.
    pub(crate) fn show_chat(&mut self) {
        self.reading = true;
        self.people = false;
    }

    /// Somebody's screen is to be watched: that's on the call's card, on the first page.
    pub(crate) fn show_call(&mut self) {
        self.reading = false;
        self.people = false;
    }

    /// A direct message was opened: not who's in the channel it was opened from.
    pub(crate) fn show_dm(&mut self) {
        self.people = false;
    }

    /// The casino's to be seen, though it was put away as the window was folded: it opens out for that.
    pub(crate) fn show_casino(&mut self) {
        self.casino = false;
    }
}

/// Whether a window can ask to stay over the others here, and be put somewhere (not on Wayland).
pub fn can_place() -> bool {
    #[cfg(target_os = "linux")]
    let wayland = pyr_engine::hotkey::wayland::is_wayland();
    #[cfg(not(target_os = "linux"))]
    let wayland = false;
    !wayland
}

/// Whether it can be kept over the others: where it says so itself, and on Hyprland, which is asked.
pub fn can_stay_on_top() -> bool {
    can_place() || on_hyprland()
}

fn on_hyprland() -> bool {
    static IS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IS.get_or_init(|| Desk::here().is_some())
}

/// The slim window on Hyprland, `size` big, out of `w`: where it was `left`, if there's a monitor there still, or by that
/// one's top right corner; all of it on the monitor (`rooms`: what of each windows have).
fn on_desk(rooms: &[(i64, [i32; 4])], w: &Win, size: Vec2, left: Option<[i32; 2]>, pinned: bool) -> Want {
    let point = |(x, y): (i32, i32)| pos2(x as f32, y as f32);
    let room = |r: &[i32; 4]| Rect::from_min_max(point((r[0], r[1])), point((r[2], r[3])));
    let was = left.map(|[x, y]| point((x, y))).and_then(|at| {
        let on = rooms.iter().map(|r| room(&r.1)).find(|r| r.contains(under_top(Rect::from_min_size(at, size), 1.0)))?;
        Some(kept_in(on, at, size))
    });
    let at = was.unwrap_or_else(|| {
        let at = by_the_corner(Rect::from_min_size(point(w.at), point(w.size).to_vec2()), size);
        rooms.iter().find(|r| r.0 == w.monitor).map_or(at, |r| kept_in(room(&r.1), at, size))
    });
    let whole = |x: f32, y: f32| (x.round() as i32, y.round() as i32);
    Want::Floating { at: whole(at.x, at.y), size: whole(size.x, size.y), pinned, filling: false }
}

/// The window Pyr opens with: the slim one where that's how it was left.
pub fn window(set: &Settings) -> egui::ViewportBuilder {
    let v = egui::ViewportBuilder::default();
    if !set.compact {
        return v.with_inner_size(FULL).with_min_inner_size(FULL_LEAST);
    }
    let v = v.with_inner_size(size_kept(set)).with_min_inner_size(SLIM_LEAST);
    if set.compact_on_top && can_place() { v.with_always_on_top() } else { v }
}

/// The slim window's size, as it was left.
fn size_kept(set: &Settings) -> Vec2 {
    set.compact_size.map_or(SLIM, |[w, h]| vec2(w as f32, h as f32)).max(SLIM_LEAST).min(vec2(1200.0, 2400.0))
}

/// Where a window `size` big goes, its top right corner where `was` has its own: the button that did it stays
/// under the pointer. (Both in pixels, or both in points.)
fn by_the_corner(was: Rect, size: Vec2) -> Pos2 {
    pos2(was.right() - size.x, was.top())
}

/// Whether a window told to be `told` wide, slim or full, is by now, at `now`.
fn there(slim: bool, told: f32, now: f32) -> bool {
    if slim { now < told + 2.0 } else { now > FULL_LEAST.x.min(told) - 2.0 }
}

/// `at` moved as little as it takes for a window `size` big to be in `room` (its top left, when it's bigger).
fn kept_in(room: Rect, at: Pos2, size: Vec2) -> Pos2 {
    pos2(at.x.min(room.right() - size.x).max(room.left()), at.y.min(room.bottom() - size.y).max(room.top()))
}

/// The part of the screen at `at` that windows have (not the taskbar), and how many pixels an unzoomed point is there (none:
/// as many as here). In the screens' own pixels. None: there's no screen there, or it can't be told.
#[cfg(windows)]
fn screen_at(at: Pos2) -> Option<(Rect, Option<f32>)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (0, 0);
    // SAFETY: plain questions of Windows; `info` says how big it is.
    unsafe {
        let screen = MonitorFromPoint(POINT { x: at.x as i32, y: at.y as i32 }, MONITOR_DEFAULTTONULL);
        if screen.is_invalid() || !GetMonitorInfoW(screen, &mut info).as_bool() {
            return None;
        }
        let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    let r = info.rcWork;
    let room = Rect::from_min_max(pos2(r.left as f32, r.top as f32), pos2(r.right as f32, r.bottom as f32));
    Some((room, (dpi > 0).then_some(dpi as f32 / 96.0)))
}

/// Whether a window `size` big at `at` has the middle of its top on a screen.
#[cfg(not(windows))]
pub(crate) fn on_a_screen(at: Pos2, size: Vec2) -> bool {
    // (With no saying what there is, it's believed.)
    x_screen().is_none_or(|all| all.contains(at + vec2(size.x / 2.0, 16.0)))
}

/// All of X11's screen.
#[cfg(not(windows))]
fn x_screen() -> Option<Rect> {
    let s = pyr_engine::video::list_screens().into_iter().find(|s| s.id == "x11:root")?;
    Some(Rect::from_min_size(Pos2::ZERO, vec2(s.width as f32, s.height as f32)))
}

/// (X11's: all its monitors are one screen, as big as they are together. A window left on one that's gone isn't on it.)
#[cfg(not(windows))]
fn screen_at(at: Pos2) -> Option<(Rect, Option<f32>)> {
    x_screen().filter(|all| all.contains(at)).map(|all| (all, None))
}

/// Where a maximized window was before that, and how big (pixels): Windows keeps it, and it's there again when it's no longer
/// maximized. (Nobody else can say.)
#[cfg(windows)]
pub fn before_maximized() -> Option<Rect> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, WINDOWPLACEMENT};
    let window = crate::tray::main_window()?;
    let mut was = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: plain questions of Windows; each says how big its answer may be.
    unsafe {
        GetWindowPlacement(window, &mut was).ok()?;
        if !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return None;
        }
    }
    // (Counted from the corner of the part of the screen windows have, which isn't the screen's with a taskbar at its top.)
    let by = vec2((info.rcWork.left - info.rcMonitor.left) as f32, (info.rcWork.top - info.rcMonitor.top) as f32);
    let r = was.rcNormalPosition;
    Some(Rect::from_min_max(pos2(r.left as f32, r.top as f32), pos2(r.right as f32, r.bottom as f32)).translate(by)).filter(|r| r.is_positive())
}

#[cfg(not(windows))]
pub fn before_maximized() -> Option<Rect> {
    None
}

/// Where a window `size` big (in points, `zoom`ed) goes to be all on the screen that has the middle of its top, put at `at`
/// (pixels); or, with none there, on the one that has `or`. It's as big as that screen makes it, not the one it comes from,
/// whose points are `ppp` pixels.
fn on_screen(at: Pos2, size: Vec2, ppp: f32, zoom: f32, or: Option<Pos2>, screen_at: impl Fn(Pos2) -> Option<(Rect, Option<f32>)>) -> Option<Pos2> {
    let pixels = |scale: Option<f32>| scale.map_or(ppp, |s| s * zoom);
    let as_big = |k: f32| screen_at(under_top(Rect::from_min_size(at, size * k), k));
    // How big it is there, and so where its middle is, is up to the screen that has it: whichever scale has it on a screen
    // of that very scale. This one's first, then the one its corner is on, and those Windows offers. (By this one's alone,
    // one by the right edge of a screen of half the scale had its middle on none.)
    let corner = screen_at(at + Vec2::splat(16.0)).map(|(_, s)| pixels(s));
    let offered = [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5, 4.0, 5.0].map(|s| s * zoom);
    let there = std::iter::once(ppp).chain(corner).chain(offered).find_map(|k| as_big(k).filter(|(_, s)| (pixels(*s) - k).abs() < 0.01));
    let (room, scale) = there.or_else(|| as_big(ppp)).or_else(|| screen_at(or?))?;
    Some(kept_in(room, at, size * pixels(scale)))
}

/// The middle of a window's top (pixels), which says what screen it's on. (Maximized, its corner is a little off that, by
/// the frame it has then: well under its edge.)
fn under_top(w: Rect, ppp: f32) -> Pos2 {
    pos2(w.center().x, w.top() + 16.0 * ppp)
}

/// How much bigger all of a window is than what's in it, in points. (Maximized, it has a frame off the screen's edges that
/// it hasn't otherwise.)
fn frame(now: &Spot, outer: Rect, ppp: f32) -> Vec2 {
    if now.maximized { Vec2::ZERO } else { outer.size() / ppp - now.size }
}

/// Whether what a dialog says fits the slim window.
fn fits(d: &Dialog) -> bool {
    matches!(
        d,
        Dialog::LeaveServer { .. }
            | Dialog::DeleteMessage { .. }
            | Dialog::RemoveSound { .. }
            | Dialog::LeaveGroup { .. }
            | Dialog::RenameGroup { .. }
            | Dialog::ServerPings { .. }
            | Dialog::CustomStatus { .. }
            | Dialog::Forward { .. }
            | Dialog::AddPeople { .. }
            | Dialog::AddServer { .. }
            | Dialog::ConfirmJoin { .. }
            | Dialog::ScreenPicker { .. }
    )
}

/// `w` wide, or as wide as fits the window with a dialog's own margins (22 a side) and a little round it.
pub(crate) fn dialog_width(ui: &mut egui::Ui, w: f32) {
    let most = ui.ctx().content_rect().width() - 44.0 - 20.0;
    ui.set_width(w.min(most));
}

/// How wide something that opens over the window may be, `w` at most (its margins, `pad` a side, aside).
pub(crate) fn popup_width(ctx: &egui::Context, w: f32, pad: f32) -> f32 {
    w.min(ctx.content_rect().width() - 2.0 * pad - 12.0)
}

/// How tall the list in something that opens over the window may be: `most`, or what a small window has left of it with
/// `rest` for the rest of that thing and round it (two rows of it at the least).
pub(crate) fn popup_height(ctx: &egui::Context, most: f32, rest: f32) -> f32 {
    most.min((ctx.content_rect().height() - rest).max(84.0))
}

/// Direct messages and groups with something unread: on which server, which, who it's with (none: a group), and how
/// many. (A muted server still lets direct messages through; a muted conversation doesn't.)
pub(crate) fn waiting(st: &AppState) -> Vec<(&ServerView, ChannelId, Option<String>, u32)> {
    let mut all = Vec::new();
    for s in &st.servers {
        let muted = |id: ChannelId| st.muted_channels.contains(&(s.key.clone(), id));
        for d in &s.dms {
            let n = s.mentions.get(&d.id).copied().unwrap_or(0);
            if n > 0 && !muted(d.id) && !st.blocked.contains(&d.with) {
                all.push((s, d.id, Some(d.with.clone()), n));
            }
        }
        for g in &s.groups {
            let n = s.mentions.get(&g.id).copied().unwrap_or(0);
            if n > 0 && !muted(g.id) {
                all.push((s, g.id, None, n));
            }
        }
    }
    all
}

/// How many direct messages, groups' and friend requests are waiting, all told. (0.17.2: those of [`waiting`], or a muted conversation was a number with nobody's picture under it.)
pub(crate) fn waiting_count(st: &AppState) -> u32 {
    waiting(st).iter().map(|w| w.3).sum::<u32>() + st.relations().iter().filter(|r| r.1 == RelationKind::Incoming).count() as u32
}

/// What's new on another server than the one I'm at, to be told of: whose, and how many. (Of a muted one, only what's to me.)
fn news_there(st: &AppState, s: &ServerView) -> Option<(For, u32)> {
    crate::trail::whole(s).filter(|(whose, _)| *whose == For::Me || !st.muted_servers.contains(&s.key))
}

/// How the call's buttons are spread along `width`: the round ones' size, the red one's width, and the gap.
fn dock_sizes(width: f32, round: usize) -> (f32, f32, f32) {
    let (size, hang) = if width < 330.0 { (38.0, 48.0) } else { (42.0, 56.0) };
    let gap = (width - 24.0 - round as f32 * size - hang) / round as f32;
    (size, hang, gap.clamp(5.0, 14.0))
}

/// Where my visualizer goes in the call's bar: over its buttons, as wide as they are.
fn voice_at(bar: Rect) -> Rect {
    Rect::from_min_max(pos2(bar.left() + 14.0, bar.top() + 6.0), pos2(bar.right() - 14.0, bar.bottom() - DOCK + 6.0))
}

/// Whether my visualizer shows over the call's buttons.
pub(crate) fn my_voice_shows(set: &Settings) -> bool {
    set.compact_visualizer && set.voice_meters_on()
}

/// The settings with it on, or off. (Off: only there; the small ones by everyone's names stay, and the full window's.
/// On, with them all turned off: they're all back.)
fn my_voice_set(set: &Settings, on: bool) -> Settings {
    let all = if on && !set.voice_meters_on() { Style::look_of(&set.voice_meter).setting().to_string() } else { set.voice_meter.clone() };
    Settings { compact_visualizer: on, voice_meter: all, ..set.clone() }
}

/// How one of the call's buttons looks.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    /// It's on (my camera, my screen, the soundboard's open).
    On,
    /// It's off, and that's worth seeing (my microphone).
    Off,
    /// Nothing to press here (the AFK channel).
    Faint,
}

fn round_button(ui: &mut egui::Ui, at: Pos2, size: f32, id: &str, look: Look, tip: &str, icon: impl FnOnce(&egui::Painter, Rect, Color32)) -> egui::Response {
    let r = Rect::from_center_size(at, Vec2::splat(size));
    let resp = ui.interact(r, ui.id().with(("dock", id)), Sense::click());
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.1);
    let (fill, ink) = match look {
        Look::Plain => (theme::mix(theme::ELEV(), theme::ELEV2(), hot), theme::TEXT()),
        Look::On => (theme::mix(theme::EMBER(), theme::EMBER2(), hot), theme::on_ember()),
        Look::Off => (theme::mix(theme::mix(theme::SIDE_DARK(), theme::LIVE(), 0.26), theme::mix(theme::SIDE_DARK(), theme::LIVE(), 0.36), hot), theme::LIVE()),
        Look::Faint => (theme::ELEV().gamma_multiply(0.6), theme::DIM().gamma_multiply(0.7)),
    };
    let p = ui.painter();
    p.rect_filled(r.expand(hot), theme::r((size / 2.0 + hot) as u8), fill);
    icon(p, Rect::from_center_size(at, Vec2::splat((size * 0.46).round())), ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip.lines().next().unwrap_or_default()));
    crate::tips::over(resp.on_hover_cursor(egui::CursorIcon::PointingHand), tip)
}

/// Pyr's window drawn small, on a `desk`: all of it, or the slim one beside a game.
fn little_window(p: &egui::Painter, desk: Rect, slim: bool) {
    let line = |p: &egui::Painter, x: f32, y: f32, w: f32, c: Color32| p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 3.0)), 1.5, c);
    if !slim {
        let w = Rect::from_center_size(desk.center(), vec2(136.0, 68.0));
        p.rect_filled(w, 4.0, theme::MAIN());
        p.rect_filled(Rect::from_min_size(w.min, vec2(13.0, w.height())), egui::CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, theme::RAIL());
        p.rect_filled(Rect::from_min_size(w.min + vec2(13.0, 0.0), vec2(35.0, w.height())), 0.0, theme::SIDE());
        for i in 0..4 {
            p.circle_filled(w.min + vec2(6.5, 9.0 + 11.0 * i as f32), 3.4, if i == 1 { theme::EMBER() } else { theme::ELEV2() });
        }
        for i in 0..6 {
            line(p, w.left() + 18.0, w.top() + 8.0 + 9.0 * i as f32, [20.0, 24.0, 16.0, 22.0, 18.0, 24.0][i], if i == 1 { theme::MUTED() } else { theme::LINE() });
        }
        for i in 0..5 {
            p.circle_filled(pos2(w.left() + 56.0, w.top() + 11.0 + 11.0 * i as f32), 2.8, theme::mix(theme::EMBER2(), theme::MAIN(), 0.25 + 0.12 * i as f32));
            line(p, w.left() + 63.0, w.top() + 9.5 + 11.0 * i as f32, [48.0, 60.0, 36.0, 54.0, 42.0][i], theme::ELEV2());
        }
        return;
    }
    // (The game it's beside.)
    let game = Rect::from_min_max(desk.min + vec2(12.0, 10.0), pos2(desk.right() - 62.0, desk.bottom() - 10.0));
    p.rect_filled(game, 4.0, theme::ELEV());
    icons::play(p, Rect::from_center_size(game.center(), vec2(20.0, 20.0)), theme::ELEV2());
    let w = Rect::from_min_max(pos2(desk.right() - 50.0, desk.top() + 6.0), pos2(desk.right() - 12.0, desk.bottom() - 6.0));
    p.rect_filled(w, 4.0, theme::SIDE());
    line(p, w.left() + 5.0, w.top() + 5.0, 16.0, theme::MUTED());
    let card = Rect::from_min_size(w.min + vec2(3.0, 12.0), vec2(w.width() - 6.0, 29.0));
    p.rect_filled(card, 4.0, theme::mix(theme::ELEV2(), theme::EMBER(), 0.18));
    for i in 0..3 {
        let y = card.top() + 5.5 + 9.0 * i as f32;
        p.circle_filled(pos2(card.left() + 6.0, y), 2.8, [theme::EMBER2(), theme::GLOW(), theme::MUTED()][i]);
        line(p, card.left() + 11.0, y - 1.5, [14.0, 10.0, 16.0][i], theme::MUTED());
    }
    for i in 0..2 {
        line(p, w.left() + 6.0, card.bottom() + 5.0 + 7.0 * i as f32, [18.0, 13.0][i], theme::LINE());
    }
    for i in 0..4 {
        p.circle_filled(pos2(w.left() + 6.5 + 8.3 * i as f32, w.bottom() - 6.5), 2.9, if i == 3 { theme::LIVE() } else { theme::ELEV2() });
    }
}

/// "Mara, Theo and 2 more".
fn names(all: &[String], most: usize) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        _ if all.len() <= most => format!("{} and {}", all[..all.len() - 1].join(", "), all[all.len() - 1]),
        _ => format!("{} and {} more", all[..most - 1].join(", "), all.len() - (most - 1)),
    }
}

impl PyrApp {
    /// Folds Pyr's window, or opens it out, as the settings and what's open have it; and keeps where the slim one's
    /// put. First thing each frame, before anything's drawn.
    pub(crate) fn compact_step(&mut self, ctx: &egui::Context) {
        // (A tip's no wider than the window it's in: in the slim one they ran off its edge.)
        let as_ever = egui::style::Spacing::default().tooltip_width;
        let wide = if self.compact.on { as_ever.min((ctx.content_rect().width() - 28.0).max(120.0)) } else { as_ever };
        if (ctx.style().spacing.tooltip_width - wide).abs() > 0.5 {
            ctx.style_mut(|s| s.spacing.tooltip_width = wide);
        }
        // Development builds only: `PYR_DEV_COMPACT_AFTER=<seconds>` goes from one to the other then, whatever's open, as the
        // tray's menu does.
        #[cfg(debug_assertions)]
        if let Some(after) = pyr_proto::env_var("DEV_COMPACT_AFTER").and_then(|v| v.parse::<f64>().ok()) {
            static DONE: std::sync::Once = std::sync::Once::new();
            if ctx.input(|i| i.time) > after {
                DONE.call_once(|| {
                    let set = self.engine.state().settings.clone();
                    self.engine.update_settings(Settings { compact: !set.compact, ..set });
                });
            }
        }
        let (set, nobody) = {
            let st = self.engine.state();
            (st.settings.clone(), st.servers.is_empty())
        };
        if !std::mem::replace(&mut self.compact.begun, true) {
            // (As `window` opened it; where it goes is up to here.)
            self.compact.on = set.compact;
            self.compact.on_top = set.compact && set.compact_on_top && can_stay_on_top();
            self.compact.desk = Desk::here();
            if set.compact {
                self.compact.changed = Some(ctx.input(|i| i.time));
                let size = size_kept(&set);
                self.ask_desk(ctx, Some(size), Want::Tiled { filling: false });
                if let Some(at) = self.slim_place(ctx, &set, size) {
                    self.resize(ctx, size, SLIM_LEAST, Some(at), false, false, 0.35);
                }
            }
        }
        // (The full window was chosen while it was only opened out for a while: what was put away comes back.)
        if self.compact.aside && !set.compact {
            (self.compact.aside, self.compact.kept) = (false, false);
            self.ui.plugins_open |= std::mem::take(&mut self.compact.apps);
        }
        // An app opened, or the casino (a game or a table joined): they're the full window's. (From Settings too, which had
        // opened it out: it stays.)
        self.compact.casino &= self.poker.open.is_some();
        if (self.compact.on || self.compact.aside) && (self.ui.plugins_open || self.poker.open.is_some() && !self.compact.casino) {
            self.compact.apps = false;
            self.engine.update_settings(Settings { compact: false, ..set.clone() });
            if self.compact.on {
                self.unfold(ctx, false);
            }
            (self.compact.aside, self.compact.kept) = (false, false);
            return;
        }
        // (Once it's opened out for one dialog, it stays till there's none: one that asks about what another shows, say.)
        let needs = nobody || self.ui.dialog.as_ref().is_some_and(|d| self.compact.aside || !fits(d)) || self.ui.avatar_crop.is_some() || self.ui.new_prop.is_some();
        // (Compact's chosen in Settings: the window's only opened out for that from here on, as it is when they're opened from
        // the slim one, so an app or the casino opened from there is as one opened from that. What's open already is put away.)
        if set.compact && needs && !self.compact.on && !self.compact.aside {
            (self.compact.aside, self.compact.kept) = (true, false);
            self.compact.apps |= std::mem::take(&mut self.ui.plugins_open);
            self.compact.casino = self.poker.open.is_some();
        }
        match (set.compact && !needs, self.compact.on) {
            (true, false) if self.leaving_full_screen(ctx) => {}
            (true, false) => self.fold(ctx, &set),
            (false, true) => self.unfold(ctx, set.compact),
            _ => self.compact.leaving = None,
        }
        // Over the other windows, while it's the slim one and wanted there.
        let top = self.compact.on && set.compact_on_top && can_stay_on_top();
        if top != std::mem::replace(&mut self.compact.on_top, top) {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
            // (Hyprland's asked. Just folded or opened out, it's in what it's asked for then.)
            if self.compact.asked.is_none() {
                self.ask_desk(ctx, None, Want::Pinned(top));
            }
        }
        self.compact.zoom = ctx.zoom_factor();
        if self.compact.owed.is_some() && ctx.input(|i| i.viewport().maximized == Some(false) && i.viewport().minimized != Some(true)) {
            self.compact.owed.take().into_iter().for_each(|least| ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(least)));
        }
        self.desk_step(ctx, &set);
        if self.compact.on {
            self.other_screen(ctx);
            self.keep_place(ctx, &set);
        }
    }

    /// Has Hyprland asked for the window as it's to be, once it's heard how small it may be: the slim one, `slim` big, or
    /// `want`. (Anywhere else there's nobody to ask.)
    fn ask_desk(&mut self, ctx: &egui::Context, slim: Option<Vec2>, want: Want) {
        if self.compact.desk.is_some() {
            let slim = slim.map(|size| size * ctx.zoom_factor());
            self.compact.asked = Some(Asked { slim, want, next: ctx.input(|i| i.time) + 0.02, tries: 0 });
            ctx.request_repaint();
        }
    }

    /// Asks it, and again till it's so.
    fn desk_step(&mut self, ctx: &egui::Context, set: &Settings) {
        let (Some(desk), Some(asked)) = (&self.compact.desk, &mut self.compact.asked) else { return };
        let now = ctx.input(|i| i.time);
        if now >= asked.next {
            (asked.next, asked.tries) = (now + 0.05, asked.tries + 1);
            // (Just started, the window isn't there yet.)
            if let Some(size) = asked.slim && let Some(w) = desk.window() {
                (asked.slim, asked.want) = (None, on_desk(&desk.rooms(), &w, size, set.compact_at, set.compact_on_top));
                self.compact.tile = Some(w);
            }
            if asked.slim.is_none() && desk.ask(asked.want) != Some(false) || asked.tries > 14 {
                self.compact.asked = None;
                return;
            }
        }
        ctx.request_repaint();
    }

    /// Where the slim window is on Hyprland and how big, for the next time: nobody tells a program where on Wayland, so it's
    /// asked as the window opens out, and as Pyr's closed (or makes way for a newer one).
    pub(crate) fn keep_desk_place(&mut self) {
        let desk = self.compact.desk.as_ref().filter(|_| self.compact.on);
        let Some(w) = desk.and_then(Desk::window).filter(|w| w.floating && !w.filling) else { return };
        let set = self.engine.state().settings.clone();
        let at = Some([w.at.0, w.at.1]);
        // (As big as it floats. A tile it was put in by hand is as big as that is, not as it's to be: `Win::floating`.)
        let zoom = if self.compact.zoom > 0.0 { self.compact.zoom } else { 1.0 };
        let size = [w.size.0, w.size.1].map(|v| (v as f32 / zoom).round() as u32);
        let size = if (size[0] as f32) < FULL_LEAST.x { Some(size) } else { set.compact_size };
        if (set.compact_at, set.compact_size) != (at, size) {
            self.engine.update_settings(Settings { compact_at: at, compact_size: size, ..set });
        }
    }

    /// The slim window's been dragged to a screen of another scale. The least it may be is told in pixels, so it's told by
    /// this one's: made for a bigger scale, it had the window wider there than it was.
    fn other_screen(&mut self, ctx: &egui::Context) {
        let scale = ctx.native_pixels_per_point();
        // (Maximized there: when it isn't any more.)
        if self.compact.scale.is_some() && self.compact.scale != scale && ctx.input(|i| i.viewport().maximized == Some(true)) {
            return;
        }
        let other = std::mem::replace(&mut self.compact.scale, scale).is_some_and(|s| Some(s) != scale);
        if !other || self.compact.due.is_some() {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(SLIM_LEAST));
        let was = self.compact.seen.map(|(was, _)| was).filter(|was| !was.maximized);
        if let (Some(was), Some((now, _))) = (was, Self::spot(ctx))
            && !now.maximized
            && (was.size - now.size).abs().max_elem() > 2.0
        {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(was.size));
        }
    }

    /// The window as it is now, and all of it with its frame, in pixels.
    fn spot(ctx: &egui::Context) -> Option<(Spot, Rect)> {
        let ppp = ctx.pixels_per_point();
        ctx.input(|i| {
            let v = i.viewport();
            if v.minimized == Some(true) {
                return None;
            }
            let inner = v.inner_rect.map(|r| r.size()).unwrap_or(i.viewport_rect().size());
            // (Its frame and all, where that can be told.)
            let outer = v.outer_rect.unwrap_or(Rect::from_min_size(Pos2::ZERO, inner)) * ppp;
            Some((Spot { size: inner, at: v.outer_rect.map(|_| outer.min), maximized: v.maximized == Some(true) || v.fullscreen == Some(true) }, outer))
        })
    }

    /// Something of Pyr's (or the desktop's own doing) has the window over the whole screen: out of that first. True while
    /// it's still so, for a second at the most, since a desktop may keep it that way.
    fn leaving_full_screen(&mut self, ctx: &egui::Context) -> bool {
        let (now, full) = ctx.input(|i| (i.time, i.viewport().fullscreen == Some(true)));
        let since = self.compact.leaving.unwrap_or(now);
        if !full && !self.covered() || now - since > 1.0 {
            self.compact.leaving = None;
            return false;
        }
        if self.compact.leaving.replace(since).is_none() {
            self.films.leave();
            if let Some(t) = &mut self.tube {
                t.leave();
            }
            self.ui.fullscreen = None;
            self.poker.casino.fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        ctx.request_repaint();
        true
    }

    /// Where the slim window was last left (pixels), if there's still a screen there.
    fn slim_place(&self, ctx: &egui::Context, set: &Settings, size: Vec2) -> Option<Pos2> {
        let [x, y] = set.compact_at.filter(|_| can_place())?;
        on_screen(pos2(x as f32, y as f32), size, ctx.pixels_per_point(), ctx.zoom_factor(), None, screen_at)
    }

    fn fold(&mut self, ctx: &egui::Context, set: &Settings) {
        let Some((now, outer)) = Self::spot(ctx) else { return };
        let size = size_kept(set);
        self.compact.on = true;
        self.compact.apps |= std::mem::take(&mut self.ui.plugins_open);
        self.compact.casino = self.poker.open.is_some();
        self.compact.stage = self.ui.call_view;
        self.compact.changed = Some(ctx.input(|i| i.time));
        self.ui.server_menu = None;
        egui::Popup::close_all(ctx);
        // (Back from a window that needed room: that one's place is the full one's from now on, if it was moved, and what was
        // open is as it was.)
        // (Maximized, the size and the place it has aren't its own: those are what it goes back to after.)
        let (ppp, zoom) = (ctx.pixels_per_point(), ctx.zoom_factor());
        self.compact.full = Some(match now.maximized.then(before_maximized).flatten() {
            Some(own) => Spot { size: own.size() / ppp, at: Some(own.min), ..now },
            None if now.maximized => Spot { size: FULL, ..now },
            None => now,
        });
        self.compact.aside = false;
        self.compact.doing = None;
        if !std::mem::take(&mut self.compact.kept) {
            self.compact.start();
            self.ui.home = false;
        }
        if now.maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        let whole = size + frame(&now, outer, ppp);
        let at = self.slim_place(ctx, set, whole).or_else(|| {
            let at = by_the_corner(outer, whole * ppp);
            now.at.map(|_| on_screen(at, whole, ppp, zoom, Some(under_top(outer, ppp)), screen_at).unwrap_or(at))
        });
        self.resize(ctx, size, SLIM_LEAST, at, false, false, if now.maximized { 0.8 } else { 0.35 });
        self.ask_desk(ctx, Some(size), Want::Tiled { filling: false });
    }

    /// (`aside`: only for something that needs the room.)
    fn unfold(&mut self, ctx: &egui::Context, aside: bool) {
        let Some((now, outer)) = Self::spot(ctx) else { return };
        self.keep_desk_place();
        self.compact.on = false;
        (self.compact.aside, self.compact.kept) = (aside, aside);
        self.compact.changed = Some(ctx.input(|i| i.time));
        self.compact.seen = None;
        self.compact.turn = None;
        if !aside {
            self.ui.plugins_open |= std::mem::take(&mut self.compact.apps);
        }
        egui::Popup::close_all(ctx);
        // (Pyr was opened slim: as the full one was the last time there was one, 0.16.29.)
        let left = || self.place.kept().map(|p| Spot { size: vec2(p.size[0] as f32, p.size[1] as f32) / (p.scale * ctx.zoom_factor()), at: p.at.map(|[x, y]| pos2(x as f32, y as f32)), maximized: p.maximized });
        let was = self.compact.full.or_else(left).unwrap_or(Spot { size: FULL, at: None, maximized: false });
        // (A tile's, it's whatever that is.)
        let tile = self.compact.tile.take();
        let tiled = tile.as_ref().is_some_and(|w| !w.floating);
        let size = if tiled && !was.maximized { was.size } else { was.size.max(FULL_LEAST) };
        self.compact.asked = None;
        if let (Some(w), Some(desk)) = (tile, &self.compact.desk) {
            let filling = was.maximized;
            let want = match (w.floating, self.compact.full.is_some()) {
                (false, _) => Want::Tiled { filling },
                (true, true) => Want::Floating { at: w.at, size: w.size, pinned: w.pinned, filling },
                // (Pyr opened slim, and something there has it float: it hasn't been the full one yet.)
                (true, false) => on_desk(&desk.rooms(), &desk.window().unwrap_or(w), FULL * ctx.zoom_factor(), None, false),
            };
            self.ask_desk(ctx, None, want);
        }
        // (The slim one was maximized, by the desktop's keys: it takes no other size till it isn't.)
        if now.maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        let (ppp, zoom) = (ctx.pixels_per_point(), ctx.zoom_factor());
        let whole = size + frame(&now, outer, ppp);
        let at = now.at.filter(|_| can_place()).map(|_| {
            // (Where it was, if there's a screen there; or by the slim one's corner, on the screen that's on.)
            let here = by_the_corner(outer, whole * ppp);
            let was = was.at.and_then(|at| on_screen(at, whole, ppp, zoom, None, screen_at));
            was.or_else(|| on_screen(here, whole, ppp, zoom, Some(under_top(outer, ppp)), screen_at)).unwrap_or(here)
        });
        self.resize(ctx, size, FULL_LEAST, at, true, was.maximized, if now.maximized { 0.8 } else { 0.35 });
        // (Hyprland's asked for that too, once it's in its tile.)
        if was.maximized && self.compact.asked.is_none() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
    }

    /// Tells the window to be `size` big, and where to go (pixels); `grows`, to be bigger than it is, and `maximized`, to be
    /// that after. It's waited for for `wait` seconds (longer when it was maximized, which takes a while to be over).
    #[allow(clippy::too_many_arguments)]
    fn resize(&mut self, ctx: &egui::Context, size: Vec2, least: Vec2, at: Option<Pos2>, grows: bool, maximized: bool, wait: f64) {
        let now = ctx.input(|i| i.time);
        // (Hyprland's asked for it a moment after.)
        let wait = if self.compact.desk.is_some() { wait.max(0.7) } else { wait };
        let due = Due { size, least, at, maximized, since: now, told: now, wait, ppp: ctx.pixels_per_point(), tries: 0, sized: false };
        due.tell(grows).into_iter().for_each(|c| ctx.send_viewport_cmd(c));
        (self.compact.due, self.compact.owed) = (Some(due), None);
        ctx.request_repaint();
    }

    /// Whether the window's still on its way to the size it was told, a few frames: it's dark till it's there. (One in a
    /// place the desktop gives it, tiled, never gets there: it's drawn after a moment all the same.)
    pub(crate) fn compact_settling(&mut self, ctx: &egui::Context) -> bool {
        let slim = self.compact.on;
        // (Hyprland has nothing more to be asked: it's as big as it's going to be, a narrow tile's width or whatever it is.)
        let asked = self.compact.desk.is_some() && self.compact.asked.is_none();
        let Some(due) = &mut self.compact.due else { return false };
        let ppp = ctx.pixels_per_point();
        let (now, maximized, at) = ctx.input(|i| (i.time, i.viewport().maximized.unwrap_or(due.maximized), i.viewport().outer_rect.map(|r| r.min * ppp)));
        // (Its place is made sure of on Windows alone, where each screen may have a scale of its own.)
        let at = at.filter(|_| cfg!(windows) && !maximized);
        let was = due.sized;
        due.sized |= asked && now > due.since;
        let (again, done) = due.step(now, slim, ctx.content_rect().width(), ppp, maximized, at);
        let sized = due.sized;
        if sized && !was {
            self.compact.changed = Some(now);
        }
        again.into_iter().for_each(|c| ctx.send_viewport_cmd(c));
        if done {
            self.compact.owed = due.other(ppp).then_some(due.least);
            self.compact.due = None;
        } else {
            ctx.request_repaint();
        }
        if !sized {
            ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.viewport_rect(), 0.0, theme::RAIL());
        }
        !sized
    }

    /// Keeps where the slim window is and how big, once it's been let go of there. (On Hyprland: `keep_desk_place`.)
    fn keep_place(&mut self, ctx: &egui::Context, set: &Settings) {
        if self.compact.desk.is_some() {
            return;
        }
        let Some((now, _)) = Self::spot(ctx) else { return };
        // (Just folded: it's on its way there.)
        let moving = self.compact.changed.is_some_and(|t| ctx.input(|i| i.time) - t < 1.0);
        let since = match self.compact.seen {
            Some((was, since)) if was == now && !moving => since,
            _ => {
                self.compact.seen = Some((now, Instant::now()));
                ctx.request_repaint_after(SETTLED + Duration::from_millis(100));
                return;
            }
        };
        // (As wide as the full one: a tiling desktop's doing, or one that never took the size it was told. That's not kept.)
        if since.elapsed() < SETTLED || now.maximized || now.size.x >= FULL_LEAST.x || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let size = Some([now.size.x.round() as u32, now.size.y.round() as u32]);
        let at = now.at.map(|p| [p.x.round() as i32, p.y.round() as i32]).or(set.compact_at);
        // (As it comes, it isn't somewhere it's been put.)
        if (size, at) != (set.compact_size, set.compact_at) {
            self.engine.update_settings(Settings { compact_size: size, compact_at: at, ..set.clone() });
        }
    }

    /// The light the window comes up out of when it's just folded or opened out: the change of its size isn't seen.
    pub(crate) fn compact_light(&mut self, ctx: &egui::Context) {
        let Some(since) = self.compact.changed else { return };
        let t = ((ctx.input(|i| i.time) - since) / 0.24) as f32;
        if t >= 1.0 {
            if t > 5.0 {
                self.compact.changed = None;
            }
            return;
        }
        let k = (1.0 - t.clamp(0.0, 1.0)).powi(2);
        ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("compact-light"))).rect_filled(ctx.viewport_rect(), 0.0, theme::RAIL().gamma_multiply(k));
        ctx.request_repaint();
    }

    /// The page that's to be shown: what's open says (the same as the full window has it, so it's all still there from
    /// one to the other).
    fn compact_page(&mut self, st: &AppState) -> Page {
        // (A conversation that's gone, or a server that is.)
        if self.ui.dm.as_ref().is_some_and(|(k, id)| st.server(k).is_none_or(|s| !s.is_private(*id))) {
            self.ui.dm = None;
        }
        // (Another conversation, or none: it isn't to be who's in the last one.)
        if self.ui.home && self.ui.dm != self.compact.shows.dm {
            self.compact.people = false;
        }
        let here = self.ui.server.clone().and_then(|k| st.server(&k)).and_then(|s| {
            let c = self.current_channel(s)?;
            Some((s.key.clone(), c))
        });
        self.compact.follow(here, |(k, id)| st.server(k).is_some_and(|s| s.channel(*id).is_some()));
        match (self.ui.home, self.ui.dm.is_some(), self.compact.reading && self.compact.channel.is_some(), self.compact.people) {
            (true, false, ..) => Page::Messages,
            (true, true, _, true) | (false, _, true, true) => Page::People,
            (true, true, _, false) | (false, _, true, false) => Page::Chat,
            (false, _, false, _) => Page::Channels,
        }
    }

    /// Opens channel `id`'s chat.
    pub(crate) fn compact_read(&mut self, key: &str, id: ChannelId) {
        self.ui.channel.insert(key.to_string(), id);
        self.compact.channel = Some((key.to_string(), id));
        self.compact.reading = true;
        self.compact.people = false;
        self.ui.home = false;
        self.ui.call_view = false;
    }

    /// What's open now, for a page to be drawn from.
    fn compact_shows(&self) -> Open {
        let server = self.ui.server.clone();
        let channel = server.as_ref().and_then(|k| self.ui.channel.get(k).copied());
        Open { home: self.ui.home, dm: self.ui.dm.clone(), server, channel }
    }

    /// Has `what` open, for a moment; what was, back.
    fn compact_put(&mut self, what: Open) -> Open {
        let was = self.compact_shows();
        if let Some(k) = &what.server {
            match what.channel {
                Some(c) => self.ui.channel.insert(k.clone(), c),
                None => self.ui.channel.remove(k),
            };
        }
        (self.ui.home, self.ui.dm, self.ui.server) = (what.home, what.dm, what.server);
        was
    }

    /// The page that's leaving, `dx` across, as it was: what was open on it, not what's been opened since. It hears neither
    /// the pointer nor the keyboard (a message being written stays in its box, sent by nobody), and nobody's reading it.
    fn compact_leaving(&mut self, ui: &mut egui::Ui, area: Rect, dx: f32, page: Page, st: &AppState, acts: &mut Vec<Act>) {
        let now = self.compact_put(self.compact.left.clone());
        let (active, reads) = (self.ui.active_view.clone(), self.ui.reads);
        let heard = ui.input_mut(|i| std::mem::take(&mut i.events));
        let typing = ui.memory(|m| m.focused());
        let mut asks = Vec::new();
        self.compact_show(ui, area, dx, page, st, &mut asks);
        ui.input_mut(|i| i.events = heard);
        // (Its box takes the keyboard back whenever nothing has it.)
        if typing.is_none() {
            ui.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
        }
        (self.ui.active_view, self.ui.reads) = (active, reads);
        self.compact_put(now);
        // (What it's noted as asked for is asked: what was said before, say.)
        acts.extend(asks.into_iter().filter(|a| !matches!(a, Act::SetActive { .. } | Act::ClearActive)));
        ui.interact(area.translate(vec2(dx, 0.0)), ui.id().with("leaving"), Sense::click_and_drag());
    }

    /// What the full window shows if it's opened out from `page`: the same, the call or the channel. (The casino, if that was
    /// what it showed: it's what comes back. A private call has a page of its own, not the server's.)
    fn compact_view(&mut self, page: Page, st: &AppState) {
        let call = || st.call.as_ref().filter(|c| Some(&c.server_key) == self.ui.server.as_ref()).is_some_and(|c| st.server(&c.server_key).is_some_and(|s| !s.is_private(c.channel_id)));
        match page {
            Page::Channels => self.ui.call_view = (self.poker.open.is_none() || self.compact.stage) && call(),
            Page::Chat | Page::People => self.ui.call_view = false,
            Page::Messages => {}
        }
    }

    /// Back from a page to the one it was opened from.
    fn compact_back(&mut self) {
        match self.compact.page {
            Page::People => self.compact.people = false,
            Page::Chat if self.compact.back == Page::Messages => {
                self.compact.reading = false;
                self.ui.home = true;
                self.ui.dm = None;
            }
            _ => {
                self.compact.reading = false;
                self.ui.home = false;
            }
        }
    }

    /// The slim window.
    pub(crate) fn compact_ui(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let now = ctx.input(|i| i.time);
        let page = self.compact_page(st);
        let shows = self.compact_shows();
        if page != self.compact.page {
            let was = std::mem::replace(&mut self.compact.page, page);
            if page == Page::Chat && was.depth() < Page::Chat.depth() {
                self.compact.back = was;
            }
            self.compact.turn = Some((was, now));
            self.compact.left = self.compact.shows.clone();
            self.ui.profile_card = None;
        }
        // (Only once something's been done here: folded and opened out again, it's all as it was, the channel that was being
        // read in a call too.)
        let doing = Some((page, self.ui.server.clone(), st.call.as_ref().map(|c| c.channel_id)));
        if doing != self.compact.doing && std::mem::replace(&mut self.compact.doing, doing).is_some() {
            self.compact_view(page, st);
        }
        self.compact.shows = shows;
        // (What a plugin's button by the message box opens, or its line in a message's menu.)
        self.plugins_at_work(ctx, st);
        // (No chat on screen: what comes in meanwhile is unread, wherever it is.)
        if page != Page::Chat && self.ui.active_view.is_some() {
            acts.push(Act::ClearActive);
        }

        let voice = ctx.animate_bool_with_time(egui::Id::new("compact-my-voice"), my_voice_shows(&st.settings), 0.16);
        let dock = if st.call.is_some() { DOCK + VOICE * voice } else if page == Page::Chat { 0.0 } else { 56.0 };
        if st.call.is_none() && st.voice_rejoin.is_some() {
            egui::TopBottomPanel::bottom("compact-rejoin")
                .exact_height(56.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)).inner_margin(egui::Margin::symmetric(12, 8)))
                .show(ctx, |ui| self.rejoin_panel(ui, st, acts));
        }
        if dock > 0.0 {
            egui::TopBottomPanel::bottom("compact-dock")
                .exact_height(dock)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)).inner_margin(egui::Margin::symmetric(if st.call.is_some() { 0 } else { 10 }, 0)))
                .show(ctx, |ui| match &st.call {
                    Some(call) => self.dock(ui, st, call, acts),
                    None => self.user_panel(ui, st, acts),
                });
        }
        if let Some(call) = st.call.as_ref().filter(|_| page != Page::Channels) {
            egui::TopBottomPanel::bottom("compact-strip")
                .exact_height(STRIP)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::panel(theme::SIDE_DARK(), false)))
                .show(ctx, |ui| self.call_strip(ui, st, call));
        }
        self.tube_docked(ctx, st, acts);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let area = ui.max_rect();
            let turn = self.compact.turn.map(|(was, at)| (was, ((now - at) / SLIDE) as f32)).filter(|(_, t)| *t < 1.0);
            let Some((was, t)) = turn else {
                self.compact.turn = None;
                self.compact_show(ui, area, 0.0, page, st, acts);
                return;
            };
            // The one further in comes in over the other, or goes off it; the one under it follows a little way.
            let t = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
            let w = area.width();
            let inward = page.depth() > was.depth();
            let (under, over, k) = if inward { (was, page, 1.0 - t) } else { (page, was, t) };
            if inward { self.compact_leaving(ui, area, -0.24 * (1.0 - k) * w, under, st, acts) } else { self.compact_show(ui, area, -0.24 * (1.0 - k) * w, under, st, acts) }
            ui.painter().rect_filled(area, 0.0, Color32::from_black_alpha((90.0 * (1.0 - k)) as u8));
            if inward { self.compact_show(ui, area, k * w, over, st, acts) } else { self.compact_leaving(ui, area, k * w, over, st, acts) }
            ctx.request_repaint();
        });
        // (Somebody dragged, and let go of where there's no channel.)
        if self.ui.member_drag.is_some() && !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.ui.member_drag = None;
        }

        self.tube_after(ctx);
        self.soundboard_popup(ctx, st, acts);
        self.profile_card(ctx, st, acts);
        self.server_menu(ctx, st, acts);
        self.addon_panels(ctx, st);
        // (Just opened, and there's no room for it here: it's drawn once the window's opened out.)
        if self.ui.dialog.as_ref().is_none_or(fits) {
            self.dialogs(ctx, st, acts);
        }
        self.viewer(ctx, st, acts);
        self.avatar_editor(ctx, acts);
        if page == Page::Chat {
            self.drop_files(ctx, st, acts);
        }
        self.incoming_call_card(ctx, st, acts);
        self.invite_cards(ctx, st, acts);
        self.noise_card(ctx, st, acts);
        self.handshake_cards(ctx, st, acts);
        self.toasts(ctx, st, acts);
    }

    /// `page`, `dx` across from where it goes.
    fn compact_show(&mut self, ui: &mut egui::Ui, area: Rect, dx: f32, page: Page, st: &AppState, acts: &mut Vec<Act>) {
        let at = area.translate(vec2(dx, 0.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(("compact", page.depth())).layout(Layout::top_down(Align::Min)));
        ui.set_clip_rect(at.intersect(ui.clip_rect()));
        let chat = page == Page::Chat;
        if dx > 0.0 {
            // (Its edge, over the one it's leaving.)
            let edge = Rect::from_min_max(pos2(at.left() - 1.0, at.top()), at.left_bottom());
            ui.painter().rect_filled(edge, 0.0, theme::SHADOW_LINE());
        }
        ui.painter().rect_filled(at, 0.0, if chat { theme::panel(theme::MAIN(), true) } else { theme::panel(theme::SIDE(), false) });
        match page {
            Page::Channels => self.compact_channels(&mut ui, st, acts),
            Page::Messages => self.compact_messages(&mut ui, st, acts),
            Page::Chat => self.compact_chat(&mut ui, st, acts),
            Page::People => self.compact_people(&mut ui, st, acts),
        }
    }

    /// Settings, Appearance: the full window or the slim one, each drawn small, and whether the slim one stays on top.
    pub(crate) fn window_choice(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let set = &st.settings;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for (slim, name, about) in [(false, "Full window", "Servers, channels and chat together"), (true, "Compact", "Slim, to keep beside a game")] {
                let (r, resp) = ui.allocate_exact_size(vec2(236.0, 148.0), Sense::click());
                let on = set.compact == slim;
                let p = ui.painter();
                p.rect_filled(r, theme::r(12), if resp.hovered() { theme::ELEV2() } else { theme::ELEV() });
                p.rect_stroke(r, theme::r(12), if on { Stroke::new(2.0f32, theme::EMBER()) } else { Stroke::new(1.0f32, theme::LINE()) }, egui::StrokeKind::Inside);
                let desk = Rect::from_min_size(r.min + vec2(10.0, 10.0), vec2(r.width() - 20.0, 84.0));
                p.rect_filled(desk, theme::r(8), theme::STAGE());
                little_window(&p.with_clip_rect(desk), desk, slim);
                p.text(pos2(r.left() + 12.0, r.bottom() - 33.0), Align2::LEFT_CENTER, name, theme::bold_font(14.0), theme::TEXT());
                p.text(pos2(r.left() + 12.0, r.bottom() - 15.0), Align2::LEFT_CENTER, about, theme::font(11.5), theme::MUTED());
                if on {
                    icons::done(p, Rect::from_center_size(pos2(r.right() - 20.0, r.bottom() - 32.0), vec2(16.0, 16.0)), theme::EMBER());
                }
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                    acts.push(Act::Compact(slim));
                }
            }
        });
        ui.add_space(4.0);
        crate::settings::note(
            ui,
            if set.compact { "The window folds as you close Settings. The button at its top opens it out again." } else { "The button at the top of Pyr's window, left of the others, goes from one to the other too." },
        );
        if can_stay_on_top() {
            let mut top = set.compact_on_top;
            let over = if on_hyprland() { "Over your other windows, on every workspace. The pin at its top does the same." } else { "Over your other windows, a game in a window or borderless too. The pin at its top does the same." };
            if crate::settings::toggle_row(ui, &mut top, "Keep the compact window on top", over) {
                acts.push(Act::CompactOnTop(top));
            }
        }
        let mut voice = my_voice_shows(set);
        if crate::settings::toggle_row(ui, &mut voice, "Show my audio visualizer in the compact window", "Over the call's buttons, as in the full window. Right-click it there to turn it off, or the bar round the buttons to turn it back on.") {
            acts.push(Act::Settings(my_voice_set(set, voice)));
        }
    }

    // ------------------------------------------------------------ the channels

    fn compact_channels(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let s = self.ui.server.clone().and_then(|k| st.server(&k).cloned());
        egui::TopBottomPanel::top(ui.id().with("head"))
            .exact_height(HEAD)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::inner(theme::SIDE(), false)).inner_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| self.compact_head(ui, st, s.as_ref(), acts));
        let list = self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("compact-list").auto_shrink([false, false])).show(ui, |ui| {
            ui.add_space(8.0);
            self.waiting_rows(ui, st);
            match &st.call {
                Some(call) => self.call_card(ui, st, call, acts),
                None => {
                    if let Some(s) = &s {
                        self.join_card(ui, st, s, acts);
                    }
                }
            }
            let Some(s) = &s else {
                self.ui.glide.here(ui, "compact-list");
                return;
            };
            if let Some((text, failed)) = crate::app::short_status(&s.status) {
                egui::Frame::new().fill(if failed { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { theme::ELEV() }).inner_margin(10).corner_radius(theme::r(10)).outer_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(text).color(theme::TEXT()).size(12.5));
                    if ui.small_button("Retry now").clicked() {
                        acts.push(Act::Retry(s.key.clone()));
                    }
                });
            }
            self.channel_list(ui, st, s, true, acts);
            self.ui.glide.here(ui, "compact-list");
        });
        self.ui.news_rows.says(ui, list.inner_rect);
    }

    /// The server I'm at (click it for the others), its menu, my messages and my settings.
    fn compact_head(&mut self, ui: &mut egui::Ui, st: &AppState, s: Option<&ServerView>, acts: &mut Vec<Act>) {
        let whole = ui.max_rect().expand2(vec2(8.0, 0.0));
        ui.painter().line_segment([whole.left_bottom(), whole.right_bottom()], Stroke::new(1.0f32, theme::SHADOW_LINE()));
        self.ui.server_name_at = Some(whole);
        ui.horizontal_centered(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, 32.0, "User settings", false, |p, r, c| icons::gear(p, r, c)).clicked() {
                    self.ui.dialog = Some(Dialog::Settings { tab: 1 });
                    acts.push(Act::RefreshDevices);
                }
                // (With something in them, the sign's the button.)
                let b = match waiting_count(st) {
                    0 => icon_button(ui, 32.0, "Direct messages", false, |p, r, c| icons::chat(p, r, c)),
                    n => crate::trail::button(ui, 26.0, For::Me, n, false, "Direct messages"),
                };
                if b.clicked() {
                    self.ui.home = true;
                    self.ui.dm = None;
                }
                if let Some(s) = s {
                    let open = self.ui.server_menu.as_deref() == Some(s.key.as_str());
                    if icon_button(ui, 32.0, "Invite people, and the rest of its menu", open, |p, r, c| icons::more(p, r, c)).clicked() {
                        self.ui.server_menu = if open { None } else { Some(s.key.clone()) };
                    }
                }
                ui.add_space(4.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.server_switch(ui, st, s, acts));
            });
        });
    }

    /// The server's picture and name; clicked, all of them to choose from.
    fn server_switch(&mut self, ui: &mut egui::Ui, st: &AppState, s: Option<&ServerView>, acts: &mut Vec<Act>) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        if resp.hovered() || open {
            ui.painter().rect_filled(r, theme::r(10), theme::HOVER());
        }
        let x = r.left() + 6.0;
        let icon = Rect::from_center_size(pos2(x + 14.0, r.center().y), vec2(28.0, 28.0));
        let name = s.map_or("Choose a server", |s| s.name.as_str());
        if let Some(s) = s {
            self.server_picture(ui, s, icon, resp.hovered(), theme::SIDE());
        }
        let left = if s.is_some() { icon.right() + 9.0 } else { x };
        let named = crate::emoji::paint_text(ui.painter(), pos2(left, r.center().y), Align2::LEFT_CENTER, name, theme::bold_font(15.0), theme::TEXT(), Some((r.right() - left - 22.0).max(30.0)));
        let turn = ui.ctx().animate_bool_with_time(resp.id.with("turn"), open, 0.14);
        icons::chevron(ui.painter(), Rect::from_center_size(pos2(named.right() + 12.0, r.center().y), vec2(10.0, 10.0)), if resp.hovered() || open { theme::TEXT() } else { theme::MUTED() }, std::f32::consts::PI * turn);
        // (Something new on another one: a little sign on its picture, red if any of it's to me.)
        let others: Vec<For> = st.servers.iter().filter(|o| s.is_none_or(|s| s.key != o.key)).filter_map(|o| news_there(st, o)).map(|x| x.0).collect();
        if !others.is_empty() && !open {
            crate::trail::dot(ui.painter(), icon.right_top() + vec2(-1.0, 2.0), if others.contains(&For::Me) { For::Me } else { For::All }, theme::SIDE());
        }
        let w = popup_width(ui.ctx(), 290.0, 6.0);
        egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_START).gap(6.0).width(w).show(|ui| {
            menu::style(ui);
            ui.set_width(w);
            let most = (ui.ctx().content_rect().height() - 210.0).max(120.0);
            egui::ScrollArea::vertical().max_height(most).show(ui, |ui| {
                for o in &st.servers {
                    let mine = s.is_some_and(|s| s.key == o.key);
                    if self.server_row(ui, st, o, mine).clicked() {
                        self.ui.server = Some(o.key.clone());
                        self.ui.home = false;
                        self.compact.reading = false;
                        ui.close();
                    }
                }
            });
            ui.separator();
            if menu::item(ui, |p, r, c| icons::plus(p, r, c, 2.2), "Add a server").clicked() {
                self.ui.dialog = Some(Dialog::AddChoice);
                ui.close();
            }
            if menu::item(ui, icons::puzzle, "Apps and skins").on_hover_text("They open in the full window").clicked() {
                self.compact.apps = true;
                acts.push(Act::Compact(false));
                ui.close();
            }
        });
    }

    /// A server's picture (its initials, without one), in `r`.
    fn server_picture(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, moving: bool, bg: Color32) {
        let round = theme::r((r.width() * 0.32) as u8);
        match self.server_icon_moving(ui.ctx(), s, moving) {
            Some(t) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(t, uv));
            }
            None => {
                ui.painter().rect_filled(r, round, theme::ELEV2());
                let initials: String = s.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
                ui.painter().text(r.center(), Align2::CENTER_CENTER, initials, theme::bold_font(r.width() * 0.4), theme::TEXT());
            }
        }
        if !s.status.is_connected() {
            let c = r.right_bottom() - vec2(3.0, 3.0);
            ui.painter().circle_filled(c, 5.5, bg);
            ui.painter().circle_filled(c, 3.8, if matches!(s.status, pyr_engine::state::ConnStatus::Failed(_)) { theme::LIVE() } else { theme::DIM() });
        }
    }

    fn server_row(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, mine: bool) -> egui::Response {
        let (r, resp) = menu::own(ui, ("server", &s.key), |ui| ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click()));
        let bg = ui.visuals().window_fill;
        if resp.hovered() {
            ui.painter().rect_filled(r, theme::r(8), theme::HOVER());
        } else if mine {
            theme::selected(ui.painter(), r, 8, theme::ELEV2());
        }
        self.server_picture(ui, s, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(30.0, 30.0)), resp.hovered(), bg);
        let x = r.left() + 48.0;
        let sign = news_there(st, s).map(|(whose, n)| crate::trail::pill(ui.painter(), r.right_center() - vec2(8.0, 0.0), whose, n, resp.hovered()));
        let room = sign.map_or(r.right() - 14.0, |r| r.left() - 8.0) - x;
        crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y - 8.0), Align2::LEFT_CENTER, &s.name, theme::bold_font(14.0), theme::TEXT(), Some(room));
        // Who's in voice there is the first thing to know of one (not who's AFK in it); else who's about.
        let talking = crate::sections::in_calls(s, |c| s.info.afk_channel != Some(c.id));
        let here = s.members.values().filter(|m| m.online && m.user_id != st.my_uid).count();
        let (says, ink) = match (s.status.is_connected(), talking, here) {
            (false, ..) => ("Not connected".to_string(), theme::MUTED()),
            (_, 0, 0) => ("Nobody else is on".to_string(), theme::DIM()),
            (_, 0, n) => (format!("{n} online"), theme::MUTED()),
            (_, n, _) => (format!("{n} in voice"), theme::ONLINE()),
        };
        ui.painter().text(pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, says, theme::font(12.0), ink);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// Who's written to me and I haven't read: a row each, over everything else.
    fn waiting_rows(&mut self, ui: &mut egui::Ui, st: &AppState) {
        let all = waiting(st);
        let n = all.len();
        for (s, id, with, unread) in all.into_iter().take(3) {
            let (r, resp) = menu::own(ui, ("waiting", &s.key, id), |ui| ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click()));
            let r = r.shrink2(vec2(8.0, 2.0));
            let bg = if resp.hovered() { theme::ELEV2() } else { theme::ELEV() };
            ui.painter().rect_filled(r, theme::r(12), theme::row(bg));
            let c = pos2(r.left() + 22.0, r.center().y);
            let name = match (&with, s.group(id)) {
                (Some(w), _) => {
                    let name = s.member_name(w);
                    let face = self.face_moving(ui.ctx(), s, w, resp.hovered());
                    avatar(ui.painter(), c, 14.0, w, &name, false, bg, face);
                    status_dot(ui.painter(), c + vec2(10.5, 10.5), crate::app::Presence::in_server(s, w), bg);
                    name
                }
                (None, Some(g)) => {
                    let p = ui.painter().clone();
                    crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, c, 14.0, bg);
                    s.group_name(g, &st.my_uid)
                }
                (None, None) => continue,
            };
            let x = r.left() + 46.0;
            let sign = crate::trail::pill(ui.painter(), r.right_center() - vec2(8.0, 0.0), For::Me, unread, resp.hovered());
            let room = sign.left() - 8.0 - x;
            crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y - 7.5), Align2::LEFT_CENTER, &name, theme::bold_font(13.5), theme::TEXT(), Some(room));
            // What they said, when it's here to show.
            let last = s.logs.get(&id).filter(|_| !self.streamer_mode()).and_then(|l| l.messages.last()).filter(|m| m.author != st.my_uid && !m.content.is_empty()).map(|m| m.content.replace('\n', " "));
            let says = last.unwrap_or_else(|| if unread == 1 { "A new message".into() } else { format!("{unread} new messages") });
            crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y + 8.5), Align2::LEFT_CENTER, &says, theme::font(12.0), theme::MUTED(), Some(room));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.ui.home = true;
                self.ui.dm = Some((s.key.clone(), id));
            }
        }
        if n > 3 {
            let more = ui.vertical_centered(|ui| ui.add(egui::Button::new(RichText::new(format!("{} more", n - 3)).size(12.0).color(theme::LINK())).frame(false))).inner;
            if more.clicked() {
                self.ui.home = true;
                self.ui.dm = None;
            }
        }
        if n > 0 {
            ui.add_space(6.0);
        }
    }

    // ------------------------------------------------------------ the call

    /// The call I'm in: where it is, who's in it, and what they're showing.
    fn call_card(&mut self, ui: &mut egui::Ui, st: &AppState, call: &CallView, acts: &mut Vec<Act>) {
        let Some(s) = st.server(&call.server_key).cloned() else { return };
        let s = &s;
        let ctx = ui.ctx().clone();
        let mut there: Vec<VoiceParticipant> = s.voice_in(call.channel_id).into_iter().cloned().collect();
        there.sort_by_key(|p| p.session);
        let style = Style::now(&st.settings);
        let shape = egui::Frame::new()
            .fill(theme::panel(theme::ELEV(), false))
            .stroke(Stroke::new(1.0f32, theme::mix(theme::LINE(), theme::EMBER(), 0.22)))
            .corner_radius(theme::r(16))
            .outer_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 10 })
            .inner_margin(egui::Margin { left: 6, right: 6, top: 6, bottom: 6 });
        shape.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            self.call_head(ui, st, s, call, &there, acts);
            for p in &there {
                self.call_person(ui, st, s, call, p, there.len(), acts);
                // Their screen, watched right here.
                let key = VideoKey { session: p.session, track: track::SCREEN };
                if p.session != call.session && call.watching.contains(&key) && p.tracks.iter().any(|t| t.id == track::SCREEN) {
                    let w = ui.available_width();
                    let h = (w * 9.0 / 16.0).round() + 6.0;
                    // Or in a window of its own: there's a line for it here then, and its room folds up into that, and unfolds again for it to
                    // come back to.
                    let there = self.popped.there(key, st.settings.compact_popped);
                    let room = match there {
                        There::Picture => 1.0,
                        There::Line { left, .. } => left,
                        There::Place(a) => a,
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(w, OUT + (h - OUT) * room), Sense::hover());
                    let r = r.shrink2(vec2(0.0, 3.0));
                    // (Where it's lifted off, and where it comes back to, if there's most of that to be seen here.)
                    let whole = Rect::from_min_size(r.min, vec2(w, h - 6.0));
                    if !matches!(there, There::Line { .. }) && ui.clip_rect().intersect(whole).area() > whole.area() * 0.6 {
                        self.popped.note(&ctx, key, whole);
                    }
                    match there {
                        There::Picture => {
                            let tile = self.call_tile(&ctx, st, s, call, p, true);
                            self.tile(ui, &ctx, st, &tile, r, false, Style::Off, acts);
                            self.pop_out_button(ui, key, r, acts);
                        }
                        There::Line { left, open } => self.call_out(ui, key, r, 1.0 - left, open, acts),
                        // (What the line said goes first.)
                        There::Place(a) => self.call_out(ui, key, r, 1.0 - (a * 2.5).min(1.0), true, acts),
                    }
                }
            }
            // The cameras that are on, together under everyone.
            let seen: Vec<&VoiceParticipant> = there.iter().filter(|p| p.tracks.iter().any(|t| t.id == track::CAMERA)).collect();
            if !seen.is_empty() {
                let across = if seen.len() == 1 { 1 } else { 2 };
                let gap = 6.0;
                let w = (ui.available_width() - gap * (across - 1) as f32) / across as f32;
                let h = (w * 9.0 / 16.0).round();
                for row in seen.chunks(across) {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + gap), Sense::hover());
                    for (i, p) in row.iter().enumerate() {
                        let at = Rect::from_min_size(pos2(r.left() + i as f32 * (w + gap), r.top() + gap), vec2(w, h));
                        let tile = self.call_tile(&ctx, st, s, call, p, false);
                        self.tile(ui, &ctx, st, &tile, at, false, style, acts);
                    }
                }
            }
            self.call_foot(ui, st, s, call, &there, acts);
        });
    }

    /// In the middle of someone's screen, while the pointer goes about on it: out into a window of its own.
    fn pop_out_button(&mut self, ui: &mut egui::Ui, key: VideoKey, on: Rect, acts: &mut Vec<Act>) {
        // (Not over what a drag's for, the pen or the part it's gone in on; and out of the way again once the pointer rests.)
        let free = self.textures.contains_key(&key) && self.ui.pens.pen != Some(key) && !self.ui.zooms.get(&key).is_some_and(|z| z.on());
        // (Nor where it's only just been put back in here, till the pointer's gone somewhere since.)
        let came = self.popped.came(key);
        let id = ui.id().with(("pop-out", key.session));
        let words = ui.painter().layout_no_wrap("Pop out".into(), theme::bold_font(13.5), Color32::WHITE);
        let r = Rect::from_center_size(on.center(), vec2(words.size().x + 52.0, 34.0));
        let (rested, down) = ui.input(|i| (i.pointer.time_since_last_movement(), i.pointer.any_down()));
        let at_it = ui.rect_contains_pointer(r);
        let shows = free && came.is_none_or(|t| rested < t) && ui.rect_contains_pointer(on) && (at_it || rested < POINTED && !down);
        if shows && !at_it {
            ui.ctx().request_repaint_after(Duration::from_secs_f32((POINTED - rested).max(0.0) + 0.02));
        }
        let a = ui.ctx().animate_bool_with_time(id.with("shows"), shows, 0.13);
        // (The moment it's back it's as it was when it went out, pressed: none of that's to be seen.)
        if a <= 0.0 || !free || !shows && came.is_some_and(|t| t < 0.25) {
            return;
        }
        let resp = ui.interact(r, id, if a > 0.5 { Sense::click() } else { Sense::hover() }).on_hover_cursor(egui::CursorIcon::PointingHand);
        let lit = ui.ctx().animate_bool_with_time(id.with("lit"), resp.hovered(), 0.1);
        let p = ui.painter();
        let ink = theme::mix(Color32::WHITE, theme::on_ember(), lit);
        let shade = egui::Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha((110.0 * a) as u8) };
        p.add(shade.as_shape(r, theme::r(17)));
        p.rect_filled(r, theme::r(17), theme::mix(Color32::from_rgb(0x12, 0x10, 0x10), theme::EMBER(), lit).gamma_multiply((0.84 + 0.16 * lit) * a));
        p.rect_stroke(r, theme::r(17), Stroke::new(1.0f32, theme::mix(Color32::from_white_alpha(46), theme::EMBER2(), lit).gamma_multiply(a)), egui::StrokeKind::Inside);
        icons::pop_out(p, Rect::from_center_size(pos2(r.left() + 22.0, r.center().y), vec2(15.0, 15.0)), ink.gamma_multiply(a));
        p.galley_with_override_text_color(pos2(r.left() + 36.0, r.center().y - words.size().y / 2.0), words, ink.gamma_multiply(a));
        if resp.on_hover_text("In a window of its own: put it anywhere, as big as you like").clicked() {
            acts.push(Act::Popped { key, on: true });
        }
    }

    /// Someone's screen is in a window of its own (`open`: that's there): a line that says so, `a` of the way there (its room folds up into
    /// it). A click shows where it is, and its button brings it back in here.
    fn call_out(&mut self, ui: &mut egui::Ui, key: VideoKey, r: Rect, a: f32, open: bool, acts: &mut Vec<Act>) {
        let id = ui.id().with(("call-out", key.session));
        let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
        let ground = theme::mix(theme::ELEV(), Color32::BLACK, if resp.hovered() { 0.18 } else { 0.30 });
        p.rect_filled(r, theme::r(10), ground);
        p.rect_stroke(r, theme::r(10), Stroke::new(1.0f32, theme::mix(ground, theme::EMBER2(), 0.30)), egui::StrokeKind::Inside);
        if a <= 0.0 {
            // (An empty place, for it to come back to.)
            return;
        }
        let line = Rect::from_center_size(r.center(), vec2(r.width(), OUT - 6.0));
        // Back in here: in words where there's room, and by its picture.
        let back = p.layout_no_wrap("Bring back".into(), theme::bold_font(12.5), theme::TEXT());
        let words = line.width() >= 262.0;
        let w = if words { back.size().x + 40.0 } else { 32.0 };
        let b = Rect::from_min_max(pos2(line.right() - 6.0 - w, line.center().y - 14.0), pos2(line.right() - 6.0, line.center().y + 14.0));
        let bresp = ui.interact(b, id.with("back"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect_filled(b, theme::r(8), if bresp.hovered() { theme::HOVER() } else { theme::ELEV2() }.gamma_multiply(a));
        icons::pop_in(&p, Rect::from_center_size(pos2(b.left() + if words { 17.0 } else { 16.0 }, b.center().y), vec2(14.0, 14.0)), theme::EMBER2().gamma_multiply(a));
        if words {
            p.galley_with_override_text_color(pos2(b.left() + 30.0, b.center().y - back.size().y / 2.0), back, theme::TEXT().gamma_multiply(a));
        }
        icons::pop_out(&p, Rect::from_center_size(pos2(line.left() + 20.0, line.center().y), vec2(15.0, 15.0)), theme::EMBER2().gamma_multiply(a));
        let room = b.left() - line.left() - 44.0;
        let says = if open { "In its own window" } else { "Opening its window…" };
        crate::emoji::paint_text(&p, pos2(line.left() + 37.0, line.center().y), Align2::LEFT_CENTER, says, theme::font(13.0), theme::BODY().gamma_multiply(a), Some(room.max(20.0)));
        let backed = bresp.on_hover_text("Bring it back in here").clicked();
        if backed {
            acts.push(Act::Popped { key, on: false });
        } else if open && resp.on_hover_text("Click to see where it is").clicked() {
            self.popped.shows_where(key);
        }
    }

    /// The top of the call's card: its fire, where it is, and how it's going.
    fn call_head(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, call: &CallView, there: &[VoiceParticipant], acts: &mut Vec<Act>) {
        let dm = s.is_private(call.channel_id);
        let place = st.call_place(&call.server_key, call.channel_id);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        // The fire, and its light on everything round it: it flares up as anyone talks.
        let fire = pos2(r.left() + 21.0, r.center().y);
        self.meters.show_fire(ui.painter(), fire, 150.0, there.iter().map(|p| p.session).collect());
        icons::flame(ui.painter(), Rect::from_center_size(fire, vec2(24.0, 24.0)));

        let mut right = r.right() - 4.0;
        // Its chat (a direct message's is the conversation it's in): with something new in it, the sign's the button.
        let news = crate::trail::of(s, call.channel_id).map(|(whose, n)| {
            let (h, w) = (26.0, crate::trail::button_width(ui.painter(), 26.0, whose, n, false));
            let at = Rect::from_min_max(pos2(right - w, r.center().y - h / 2.0), pos2(right, r.center().y + h / 2.0));
            right -= w + 3.0;
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt("call-chat-news"));
            crate::trail::button(&mut over, h, whose, n, false, "Open its chat")
        });
        let mut button = |ui: &mut egui::Ui, tip: &str, icon: &dyn Fn(&egui::Painter, Rect, Color32)| {
            let at = Rect::from_center_size(pos2(right - 15.0, r.center().y), vec2(30.0, 30.0));
            right -= 32.0;
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(("call-head", tip.len())));
            icon_button(&mut over, 30.0, tip, false, |p, r, c| icon(p, r, c))
        };
        let chat = news.unwrap_or_else(|| button(ui, "Open its chat", &|p, r, c| icons::chat(p, r, c)));
        if chat.clicked() {
            self.compact_open_chat(s, call.channel_id);
        }
        if !dm && button(ui, "Invite people", &|p, r, c| icons::add_person(p, r, c)).clicked() {
            acts.extend(crate::dialogs::open_invite(&mut self.ui.dialog, &s.key));
        }

        let x = r.left() + 42.0;
        let room = (right - x - 4.0).max(40.0);
        // (Its name as the channel list has it: its emoji in a place of its own.)
        let (lead, title) = crate::emoji::split_lead(&place);
        let mut at = x;
        if let Some(e) = &lead {
            let (w, gap) = crate::emoji::lead_slot(15.0);
            let ctx = ui.ctx().clone();
            crate::emoji::paint_faded(ui.painter(), Rect::from_center_size(pos2(at + w / 2.0, r.center().y - 8.5), vec2(w, w)), e, &mut |id| self.custom_emoji_tex(&ctx, &s.key, id), 1.0);
            at += w + gap;
        }
        crate::emoji::paint_text(ui.painter(), pos2(at, r.center().y - 8.5), Align2::LEFT_CENTER, title, theme::bold_font(15.0), theme::TEXT(), Some(room - (at - x)));
        let keys = !call.e2ee_ready && there.len() > 1;
        let kept = crate::app::key_kept(&self.engine).filter(|_| !call.muted && !call.deafened && call.audio_error.is_none() && !keys).map(|k| (crate::app::talk_key_kept(&k.0).1, k.0));
        let (says, ink) = if let Some(e) = &call.audio_error {
            (format!("Sound problem: {e}"), theme::LIVE())
        } else if keys {
            ("Exchanging keys…".into(), theme::EMBER2())
        } else if kept.is_some() {
            (crate::app::TALK_KEPT.into(), crate::app::IDLE)
        } else {
            ("Voice Connected".into(), theme::ONLINE())
        };
        let ping = match &kept {
            _ if call.audio_error.is_some() => String::new(),
            Some((_, name)) => format!(" · {name}"),
            None => format!(" · {} ms", call.stats.rtt_ms),
        };
        let other = self.ui.server.as_deref() != Some(s.key.as_str()) && !dm;
        let ping = if other { format!("{ping} · {}", s.name) } else { ping };
        let p = ui.painter();
        let g = p.layout_no_wrap(ping.clone(), theme::font(12.0), theme::MUTED());
        let says = if kept.is_some() { kept_title(p, room - g.size().x).into() } else { says };
        let main = crate::emoji::paint_text(p, pos2(x, r.center().y + 9.5), Align2::LEFT_CENTER, &says, theme::bold_font(12.0), ink, Some(room));
        if !ping.is_empty() && main.right() + g.size().x <= x + room {
            p.galley(pos2(main.right(), r.center().y + 9.5 - g.size().y / 2.0), g, theme::MUTED());
        } else if !ping.is_empty() {
            crate::emoji::paint_text(p, pos2(main.right(), r.center().y + 9.5), Align2::LEFT_CENTER, &ping, theme::font(12.0), theme::MUTED(), Some((x + room - main.right()).max(20.0)));
        }
        let words = Rect::from_min_max(pos2(x, r.top()), pos2(x + room, r.bottom()));
        let tip = if let Some(e) = &call.audio_error {
            e.clone()
        } else if let Some((long, _)) = kept {
            long
        } else {
            let safe = if call.e2ee_ready { format!("End-to-end encrypted, call code {}.", call.call_code) } else { "Exchanging encryption keys…".into() };
            format!("{place} / {}\n{} ms ping, {} ms buffer\n{safe}", s.name, call.stats.rtt_ms, call.stats.buffer_ms)
        };
        if ui.interact(words, ui.id().with("call-words"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
            self.compact_open_chat(s, call.channel_id);
        }
    }

    /// A channel's chat, or a conversation's.
    fn compact_open_chat(&mut self, s: &ServerView, id: ChannelId) {
        if s.is_private(id) {
            self.ui.home = true;
            self.ui.dm = Some((s.key.clone(), id));
        } else {
            self.ui.server = Some(s.key.clone());
            self.compact_read(&s.key, id);
        }
    }

    /// Someone in the call, a light behind them that comes up as they talk.
    #[allow(clippy::too_many_arguments)]
    fn call_person(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, call: &CallView, p: &VoiceParticipant, of: usize, acts: &mut Vec<Act>) {
        let (uid, me) = (p.user_id.clone(), p.session == call.session);
        let name = s.member_name(&uid);
        let talking = call.speaking.contains(&p.session);
        let live = p.tracks.iter().any(|t| t.id == track::SCREEN);
        let screen = VideoKey { session: p.session, track: track::SCREEN };
        let watching = call.watching.contains(&screen);
        let says = s.members.get(&uid).and_then(|m| crate::custom_status::of(st, m, pyr_proto::now_ms())).filter(|_| !live);
        // (A crowd sits closer together.)
        let h = match (live || says.is_some(), of) {
            (true, _) => 48.0,
            (_, 0..=6) => 42.0,
            _ => 36.0,
        };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let can_move = !s.is_private(call.channel_id) && (me || s.can(perm::MOVE_MEMBERS) && s.has(pyr_proto::control::MOVE_FEATURE));
        let resp = ui.interact(r, ui.id().with(("call-person", p.session)), if can_move { Sense::click_and_drag() } else { Sense::click() });
        if can_move && resp.drag_started() {
            self.ui.member_drag = Some((s.key.clone(), uid.clone(), call.channel_id));
        }
        let over = resp.contains_pointer();
        let open = self.ui.profile_card.as_ref().is_some_and(|(k, u, _)| *k == s.key && *u == uid);
        if over || open {
            ui.painter().rect_filled(r, theme::r(10), theme::HOVER());
        }
        let style = Style::now(&st.settings);
        let radius = if h < 40.0 { 13.0 } else { 15.5 };
        let c = pos2(r.left() + 21.0, r.center().y);
        self.meters.show_wash(&ui.painter().with_clip_rect(r.intersect(ui.clip_rect())), r, c.x, p.session);
        if style == Style::Glow {
            self.meters.show_halo(ui.painter(), c, radius, p.session);
        }
        let face = self.face_moving(ui.ctx(), s, &uid, talking || over);
        avatar(ui.painter(), c, radius, &uid, &name, talking, theme::ELEV(), face);

        // From the right: their meter (so everyone's line up), and what's off or on.
        let meter_on = !matches!(style, Style::Off | Style::Glow);
        let two = live || says.is_some();
        let line = |k: f32| r.center().y + if two { k } else { 0.0 };
        let mut x = r.right() - 8.0;
        if meter_on {
            let m = Rect::from_center_size(pos2(x - 21.0, r.center().y), vec2(42.0, 18.0));
            self.meters.show(ui.painter(), m, style, p.session, true);
            x -= 48.0;
        }
        for m in voice_marks(s, p).iter().filter(|m| !matches!(m, VoiceMark::Live)) {
            x -= m.width();
            m.paint(ui.painter(), pos2(x, r.center().y));
        }
        // Pointed at: a button to write to them.
        let can_dm = !me && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(&uid);
        let mut wrote = false;
        if can_dm && over {
            let b = Rect::from_center_size(pos2(x - 13.0, r.center().y), vec2(26.0, 26.0));
            let bresp = ui.interact(b, ui.id().with(("call-dm", p.session)), Sense::click());
            if bresp.hovered() {
                ui.painter().rect_filled(b, theme::r(7), theme::ELEV2());
            }
            icons::chat(ui.painter(), b.shrink(5.0), if bresp.hovered() { theme::TEXT() } else { theme::MUTED() });
            x -= 28.0;
            if bresp.on_hover_text(format!("Message {name}")).clicked() {
                acts.push(Act::OpenDm { key: s.key.clone(), uid: uid.clone() });
                wrote = true;
            }
        }
        let left = r.left() + 46.0;
        let shield = if crate::trust::shown(st, &uid, &name).is_some() { 17.0 } else { 0.0 };
        let ink = if talking || over { theme::TEXT() } else { theme::BODY() };
        let y = line(-9.0);
        let named = crate::emoji::paint_text(ui.painter(), pos2(left, y), Align2::LEFT_CENTER, &name, theme::bold_font(14.5), ink, Some((x - left - 4.0 - shield).max(30.0)));
        let shield_w = crate::trust::badge_at(ui, st, &uid, &name, pos2(named.right() + 4.0, y), 13.0);
        if let Some((pop, age)) = crate::soundboard::recent_pop(call, p.session) {
            let tex = crate::soundboard::custom_emoji_id(&pop.emoji).and_then(|id| self.custom_emoji_tex(ui.ctx(), &s.key, &id));
            crate::soundboard::paint_pop(ui.painter(), pos2(named.right() + shield_w + 13.0, y + 4.0), 18.0, &pop.emoji, age, &mut |_| tex);
            ui.ctx().request_repaint();
        }
        if live {
            // LIVE, and watching it (or not) one click away.
            let y = line(10.0);
            VoiceMark::Live.paint(ui.painter(), pos2(left - 4.0, y));
            let words = if me { "You're sharing" } else if watching { "Stop watching" } else { "Watch" };
            let g = ui.painter().layout_no_wrap(words.into(), theme::bold_font(12.0), if me { theme::MUTED() } else { theme::EMBER2() });
            let b = Rect::from_center_size(pos2(left + 44.0 + g.size().x / 2.0, y), g.size() + vec2(12.0, 6.0));
            if me {
                ui.painter().galley(b.center() - g.size() / 2.0, g, theme::MUTED());
            } else {
                let bresp = ui.interact(b, ui.id().with(("call-watch", p.session)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if bresp.hovered() {
                    ui.painter().rect_filled(b, theme::r(6), theme::ELEV2());
                }
                ui.painter().galley(b.center() - g.size() / 2.0, g, theme::EMBER2());
                // (Once I've had one in a window of its own, that's where the next one is too: `Settings::compact_popped`.)
                let out = st.settings.compact_popped;
                let tip = if watching { "Stop watching their screen" } else if out { "Watch their screen, in a window of its own" } else { "Watch their screen, right here" };
                if bresp.on_hover_text(tip).clicked() {
                    acts.push(Act::Watch { session: p.session, track: track::SCREEN, on: !watching });
                    wrote = true;
                }
                let o = Rect::from_center_size(pos2(b.right() + 14.0, y), vec2(24.0, b.height().max(20.0)));
                if !watching && !out && o.right() <= x - 2.0 {
                    let oresp = ui.interact(o, ui.id().with(("call-pop", p.session)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    if oresp.hovered() {
                        ui.painter().rect_filled(o, theme::r(6), theme::ELEV2());
                    }
                    icons::pop_out(ui.painter(), Rect::from_center_size(o.center(), vec2(13.0, 13.0)), if oresp.hovered() { theme::EMBER2() } else { theme::MUTED() });
                    if oresp.on_hover_text("Watch it in a window of its own").clicked() {
                        acts.push(Act::Popped { key: screen, on: true });
                        wrote = true;
                    }
                }
            }
        } else if let Some(t) = says {
            crate::emoji::paint_text(ui.painter(), pos2(left, line(9.5)), Align2::LEFT_CENTER, t, theme::font(12.0), theme::MUTED(), Some((x - left - 4.0).max(30.0)));
        }
        // (0.18.1: two clicks open the screen they're sharing, as Watch does.)
        if self.one_click(&resp, st, s, &uid, open, acts) && !wrote {
            self.ui.profile_card = if open { None } else { Some((s.key.clone(), uid.clone(), r)) };
        }
        self.voice_person_menu(&resp, st, s, &uid, r, acts);
    }

    /// Under everyone in the call: who it's ringing for, or that there's only me; and what was on before the connection
    /// dropped.
    fn call_foot(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, call: &CallView, there: &[VoiceParticipant], acts: &mut Vec<Act>) {
        let line = |ui: &mut egui::Ui, text: String| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(theme::MUTED())).wrap());
            });
            ui.add_space(4.0);
        };
        let ringing = st.outgoing_call.as_ref().filter(|o| o.server_key == call.server_key && o.channel_id == call.channel_id);
        if let Some(o) = ringing {
            for who in o.to.iter().filter(|w| !there.iter().any(|p| &p.user_id == *w)) {
                let name = s.member_name(who);
                line(ui, if o.declined.contains(who) { format!("{name} can't talk now") } else if o.state == RingState::Ringing { format!("Ringing {name}…") } else { format!("{name} didn't answer") });
            }
        } else if there.len() == 1 && !there[0].afk {
            line(ui, "Just you so far. Your friends see you're here.".into());
        }
        if there.iter().any(|p| p.session == call.session && p.afk) {
            line(ui, if st.deafened_in_afk() { "Everyone here is muted and deafened.".into() } else { "Nobody can talk in the AFK channel.".into() });
        }
        if let Some(o) = st.resume_offer.as_ref().filter(|o| o.server_key == call.server_key && o.channel_id == call.channel_id) {
            let what = match (o.camera, o.screen) {
                (true, true) => "your camera and screen share are",
                (true, false) => "your camera is",
                _ => "your screen share is",
            };
            line(ui, format!("The connection dropped, so {what} off now."));
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.x = 10.0;
                let link = |ui: &mut egui::Ui, text: &str, col: Color32| ui.add(egui::Button::new(RichText::new(text).size(12.0).color(col)).frame(false));
                if o.camera && link(ui, "Camera on", theme::LINK()).clicked() {
                    acts.push(Act::SettleResume { camera: true, screen: false, turn_on_camera: true });
                }
                if o.screen && link(ui, "Share again", theme::LINK()).clicked() {
                    acts.push(Act::SettleResume { camera: false, screen: true, turn_on_camera: false });
                    acts.push(Act::RefreshDevices);
                    self.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
                }
                if link(ui, "Not now", theme::MUTED()).clicked() {
                    acts.push(Act::SettleResume { camera: true, screen: true, turn_on_camera: false });
                }
            });
            ui.add_space(6.0);
        }
    }

    /// On any other page, over the call's buttons: where it is, and who's in it, with who's talking lit up. Clicked, back to
    /// it.
    fn call_strip(&mut self, ui: &mut egui::Ui, st: &AppState, call: &CallView) {
        let Some(s) = st.server(&call.server_key).cloned() else { return };
        let r = ui.max_rect();
        let resp = ui.interact(r, ui.id().with("call-strip"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0f32, theme::SHADOW_LINE()));
        if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, theme::HOVER().gamma_multiply(0.6));
        }
        let mut there: Vec<&VoiceParticipant> = s.voice_in(call.channel_id);
        there.sort_by_key(|p| p.session);
        let fire = pos2(r.left() + 20.0, r.center().y);
        self.meters.show_fire(&ui.painter().with_clip_rect(r), fire, 70.0, there.iter().map(|p| p.session).collect());
        icons::flame(ui.painter(), Rect::from_center_size(fire, vec2(18.0, 18.0)));
        // Their faces at the right, as many as leave the place its name.
        let most = (((r.width() - 150.0) / 26.0) as usize).clamp(1, 7);
        let (shown, more) = if there.len() > most { (&there[..most - 1], there.len() - (most - 1)) } else { (&there[..], 0) };
        let mut x = r.right() - 20.0;
        if more > 0 {
            ui.painter().text(pos2(x, r.center().y), Align2::CENTER_CENTER, format!("+{more}"), theme::bold_font(11.5), theme::MUTED());
            x -= 27.0;
        }
        for p in shown.iter().rev() {
            let name = s.member_name(&p.user_id);
            let talking = call.speaking.contains(&p.session);
            let face = self.face_moving(ui.ctx(), &s, &p.user_id, talking);
            avatar(ui.painter(), pos2(x, r.center().y), 10.0, &p.user_id, &name, talking, theme::SIDE_DARK(), face);
            x -= 26.0;
        }
        let left = r.left() + 36.0;
        crate::emoji::paint_text(ui.painter(), pos2(left, r.center().y), Align2::LEFT_CENTER, &st.call_place(&call.server_key, call.channel_id), theme::bold_font(13.0), theme::TEXT(), Some((x + 8.0 - left).max(40.0)));
        let who: Vec<String> = there.iter().map(|p| s.member_name(&p.user_id)).collect();
        if resp.on_hover_text(format!("{}\nBack to the call", who.join(", "))).clicked() {
            self.compact.reading = false;
            self.compact.people = false;
            self.ui.home = false;
        }
    }

    /// Not in a call, and people are: who, and one click to join them.
    fn join_card(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let busy = s
            .channels
            .iter()
            .filter(|c| c.kind == ChannelKind::Voice && s.info.afk_channel != Some(c.id))
            .map(|c| (c, s.voice_in(c.id).into_iter().filter(|p| p.user_id != st.my_uid).cloned().collect::<Vec<_>>()))
            .filter(|(_, p)| !p.is_empty())
            .max_by_key(|(c, p)| (p.len(), std::cmp::Reverse(c.id)));
        let Some((c, there)) = busy.filter(|_| s.status.is_connected() && st.voice_rejoin.is_none()) else { return };
        let shape = egui::Frame::new()
            .fill(theme::panel(theme::ELEV(), false))
            .stroke(Stroke::new(1.0f32, theme::mix(theme::LINE(), theme::EMBER(), 0.22)))
            .corner_radius(theme::r(16))
            .outer_margin(egui::Margin { left: 8, right: 8, top: 0, bottom: 10 })
            .inner_margin(egui::Margin { left: 12, right: 12, top: 12, bottom: 12 });
        shape.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            self.meters.show_fire(ui.painter(), pos2(r.left() + 12.0, r.center().y), 130.0, Vec::new());
            // Their faces, one over the next.
            let mut x = r.left() + 15.0;
            for (i, p) in there.iter().take(4).enumerate() {
                let name = s.member_name(&p.user_id);
                let face = self.face(ui.ctx(), s, &p.user_id);
                let at = pos2(x, r.center().y);
                if i > 0 {
                    ui.painter().rect_filled(Rect::from_center_size(at, vec2(32.0, 32.0)), theme::face_round(16.0), theme::ELEV());
                }
                avatar(ui.painter(), at, 14.0, &p.user_id, &name, false, theme::ELEV(), face);
                x += 20.0;
            }
            let x = x + 4.0;
            let who: Vec<String> = there.iter().map(|p| s.member_name(&p.user_id)).collect();
            crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y - 8.0), Align2::LEFT_CENTER, &names(&who, 3), theme::bold_font(14.0), theme::TEXT(), Some(r.right() - x));
            crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, &format!("in {}", c.name), theme::font(12.5), theme::MUTED(), Some(r.right() - x));
            ui.add_space(10.0);
            let words = if there.len() == 1 { format!("Join {}", who[0]) } else { "Join them".to_string() };
            let join = ui.vertical_centered(|ui| ui.add(theme::primary_button(&words).min_size(vec2(ui.available_width(), 34.0)))).inner;
            if join.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Act::Join { key: s.key.clone(), channel: c.id });
            }
        });
    }

    /// Over the call's buttons, as in the full window: my own visualizer, which moves with all I send.
    fn my_voice(&mut self, ui: &mut egui::Ui, st: &AppState, call: &CallView, bar: Rect, acts: &mut Vec<Act>) {
        // (It comes and goes with the bar's height.)
        let how = ((bar.height() - DOCK) / VOICE).clamp(0.0, 1.0);
        if how <= 0.0 {
            return;
        }
        let r = voice_at(bar);
        let mut p = ui.painter().with_clip_rect(bar);
        p.set_opacity(how);
        let now = Style::now(&st.settings);
        let style = if now == Style::Off { Style::look_of(&st.settings.voice_meter) } else { now };
        self.meters.show(&p, r, style, call.session, true);
        if my_voice_shows(&st.settings) {
            let resp = ui.interact(r, ui.id().with("my-voice"), Sense::click()).on_hover_ui(|ui| {
                ui.set_max_width(230.0);
                ui.label("You, as everyone hears you. Right-click to turn it off, or pick another look.");
            });
            self.my_voice_menu(&resp, st, acts);
        }
    }

    /// Its menu, on it and on the bar round the call's buttons (where it's turned back on): off and on, and its looks.
    fn my_voice_menu(&self, resp: &egui::Response, st: &AppState, acts: &mut Vec<Act>) {
        resp.context_menu(|ui| {
            menu::style(ui);
            let on = my_voice_shows(&st.settings);
            if menu::check_item(ui, icons::waveform, on, "My audio visualizer", false).clicked() {
                acts.push(Act::Settings(my_voice_set(&st.settings, !on)));
                if on {
                    acts.push(Act::Toast("Your visualizer is off in the compact window. Right-click the bar round the call's buttons to turn it back on.".into(), false));
                }
                ui.close();
            }
            ui.separator();
            menu::header(ui, "Its look");
            let now = if on { Style::now(&st.settings) } else { Style::Off };
            if let Some(s) = crate::meter::look_rows(ui, now, self.looks.trying_name().is_none()) {
                acts.push(Act::Settings(my_voice_set(&s.picked(&st.settings), true)));
            }
        });
    }

    /// The call's buttons, along the bottom.
    fn dock(&mut self, ui: &mut egui::Ui, st: &AppState, call: &CallView, acts: &mut Vec<Act>) {
        let full = ui.max_rect();
        ui.painter().line_segment([full.left_top(), full.right_top()], Stroke::new(1.0f32, theme::SHADOW_LINE()));
        self.ui.voice_panel = Some((full, ui.ctx().cumulative_pass_nr()));
        let around = ui.interact(full, ui.id().with("dock-around"), Sense::click());
        self.my_voice_menu(&around, st, acts);
        self.my_voice(ui, st, call, full, acts);
        let (size, hang, gap) = dock_sizes(full.width(), 5);
        let mut x = full.center().x - (5.0 * (size + gap) + hang) / 2.0 + size / 2.0;
        let y = full.bottom() - DOCK / 2.0;
        let mut next = || {
            let at = pos2(x, y);
            x += size + gap;
            at
        };
        let (muted, deafened) = self.engine.voice_prefs();
        let quiet = st.in_afk_channel();

        // My microphone, with a ring round it that grows with my voice: I can see it hears me.
        let (unheard, off) = (Self::unheard(st), muted || deafened);
        let at = next();
        self.meters.show_ring(ui.painter(), at, size / 2.0, call.session);
        let tip = unheard.map_or(if off { "Unmute" } else { "Mute" }, |(why, _)| why);
        let look = if quiet { Look::Faint } else if off || unheard.is_some() { Look::Off } else { Look::Plain };
        let mic = round_button(ui, at, size, "mic", look, &format!("{tip}\nRight-click: microphone, noise suppression, volume"), |p, r, c| icons::mic(p, r, c, off || unheard.is_some()));
        if mic.clicked() {
            match unheard {
                Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                None => acts.push(Act::Mute(!off)),
            }
        }
        self.quick_voice_on(&mic, st, true, acts);

        let unhearing = Self::unhearing(st);
        let deaf = deafened || unhearing.is_some();
        let tip = unhearing.map_or(if deafened { "Undeafen" } else { "Deafen" }, |(why, _)| why);
        let look = if deaf && st.deafened_in_afk() { Look::Faint } else if deaf { Look::Off } else { Look::Plain };
        let ears = round_button(ui, next(), size, "ears", look, &format!("{tip}\nRight-click: speakers, volume"), |p, r, c| icons::headphones(p, r, c, deaf));
        if ears.clicked() {
            match unhearing {
                Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                None => acts.push(Act::Deafen(!deafened)),
            }
        }
        self.quick_voice_on(&ears, st, false, acts);

        let tip = if quiet { "Soundboard (its sounds don't play in the AFK channel)".to_string() } else { crate::board_volume::button_tip(st) };
        let look = if self.soundboard_open() { Look::On } else if quiet { Look::Faint } else { Look::Plain };
        let board = round_button(ui, next(), size, "soundboard", look, &tip, |p, r, c| icons::soundboard(p, r, c));
        crate::board_volume::on_button(ui, &board, st, self.engine.sounds_playing(), acts);
        self.soundboard_anchor(crate::soundboard::FROM_PANEL, board.rect);
        if board.clicked() {
            self.toggle_soundboard(st, crate::soundboard::FROM_PANEL);
        }

        let more = call.screen_on && (call.stream_audio_on || crate::app::draw_passed_on(st, call));
        let tip = match (quiet, call.screen_on, more) {
            (true, ..) => pyr_engine::AFK_NOTHING,
            (_, false, _) => "Share your screen",
            (_, _, true) => "Stop sharing\nRight-click: its sound, and who may draw on it",
            _ => "Stop sharing",
        };
        let look = if quiet { Look::Faint } else if call.screen_on { Look::On } else { Look::Plain };
        let share = round_button(ui, next(), size, "share", look, tip, |p, r, c| icons::screen(p, r, c));
        crate::app::share_menu(&share, st, call, acts);
        if share.clicked() {
            if quiet {
                acts.push(Act::Toast(pyr_engine::AFK_NOTHING.into(), false));
            } else if call.screen_on {
                acts.push(Act::StopScreen);
            } else {
                acts.push(Act::RefreshDevices);
                self.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
            }
        }

        let tip = if quiet {
            pyr_engine::AFK_NOTHING
        } else if call.camera_on {
            "Turn off camera"
        } else if st.settings.camera_off() {
            "Your camera is off in Settings (Voice & Video)"
        } else {
            "Turn on camera"
        };
        let look = if quiet { Look::Faint } else if call.camera_on { Look::On } else { Look::Plain };
        if round_button(ui, next(), size, "camera", look, tip, |p, r, c| icons::camera(p, r, c, false)).clicked() {
            acts.push(if quiet { Act::Toast(pyr_engine::AFK_NOTHING.into(), false) } else { Act::Camera(!call.camera_on) });
        }

        let at = next() + vec2((hang - size) / 2.0, 0.0);
        let r = Rect::from_center_size(at, vec2(hang, size));
        let resp = ui.interact(r, ui.id().with("dock-leave"), Sense::click());
        let hot = ui.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.1);
        ui.painter().rect_filled(r.expand(hot), theme::r((size / 2.0 + hot) as u8), theme::mix(theme::LIVE(), Color32::WHITE, 0.14 * hot));
        icons::hangup(ui.painter(), Rect::from_center_size(at, Vec2::splat((size * 0.52).round())), Color32::WHITE);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Disconnect"));
        if crate::tips::over(resp.on_hover_cursor(egui::CursorIcon::PointingHand), "Disconnect").clicked() {
            acts.push(Act::Leave);
        }
    }

    // ------------------------------------------------------------ conversations

    /// The top of a page that's slid in: the way back, and what it is.
    fn compact_top(&mut self, ui: &mut egui::Ui, main: bool, what: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let fill = if main { theme::inner(theme::MAIN(), true) } else { theme::inner(theme::SIDE(), false) };
        let mut back = false;
        egui::TopBottomPanel::top(ui.id().with("top")).exact_height(HEAD).show_separator_line(false).frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin { left: 6, right: 8, top: 0, bottom: 0 })).show_inside(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().line_segment([pos2(r.left() - 6.0, r.bottom()), pos2(r.right() + 8.0, r.bottom())], Stroke::new(1.0f32, theme::SHADOW_LINE()));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                back = icon_button(ui, 34.0, "Back", false, |p, r, c| icons::chevron(p, r.shrink(3.0), c, std::f32::consts::FRAC_PI_2)).clicked();
                what(self, ui);
            });
        });
        if back {
            self.compact_back();
        }
    }

    fn compact_messages(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let asking = st.relations().iter().filter(|r| r.1 == RelationKind::Incoming).count() as u32;
        self.compact_top(ui, false, |app, ui| {
            for (friends, name) in [(false, "Messages"), (true, "Friends")] {
                let on = app.compact.friends == friends;
                let b = ui.add(egui::Button::new(RichText::new(name).font(theme::bold_font(14.5)).color(if on { theme::TEXT() } else { theme::MUTED() })).fill(if on { theme::row(theme::ELEV2()) } else { Color32::TRANSPARENT }).corner_radius(theme::r(8)).min_size(vec2(0.0, 32.0)));
                if friends && asking > 0 {
                    crate::trail::beside(ui, For::Me, asking);
                }
                if b.clicked() {
                    app.compact.friends = friends;
                }
            }
        });
        if self.compact.friends {
            self.friends_page(ui, st, acts);
        } else {
            self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("compact-messages").auto_shrink([false, false])).show(ui, |ui| {
                ui.add_space(8.0);
                self.conversations(ui, st, acts);
                ui.add_space(8.0);
                self.ui.glide.here(ui, "compact-messages");
            });
        }
    }

    /// What's open to read: its server, and which.
    fn compact_open(&mut self, st: &AppState) -> Option<(ServerView, ChannelId)> {
        if self.ui.home {
            let (k, id) = self.ui.dm.clone()?;
            return st.server(&k).filter(|s| s.is_private(id)).map(|s| (s.clone(), id));
        }
        let s = self.ui.server.clone().and_then(|k| st.server(&k).cloned())?;
        let c = self.current_channel(&s)?;
        Some((s, c))
    }

    fn compact_chat(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some((s, id)) = self.compact_open(st) else { return };
        self.compact_top(ui, true, |app, ui| app.compact_chat_top(ui, st, &s, id, acts));
        self.chat_view(ui, st, &s, id, crate::chat::Where::Compact, acts);
    }

    /// Whose conversation it is or which channel, and what else there is to do there.
    fn compact_chat_top(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, id: ChannelId, acts: &mut Vec<Act>) {
        let with = s.dm(id).map(|d| d.with.clone());
        let group = s.group(id).cloned();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if with.is_none() && icon_button(ui, 32.0, "Who's here", false, |p, r, c| icons::people(p, r, c)).clicked() {
                self.compact.people = true;
            }
            if with.is_some() || group.is_some() {
                let blocked = with.as_ref().is_some_and(|w| st.blocked.contains(w));
                let can_call = s.has(pyr_proto::control::DM_CALLS_FEATURE) && s.status.is_connected() && !blocked;
                let in_it = st.call.as_ref().is_some_and(|c| c.server_key == s.key && c.channel_id == id);
                if can_call && !in_it {
                    if !st.settings.camera_off() && icon_button(ui, 32.0, "Start a video call", false, |p, r, c| icons::camera(p, r, c, false)).clicked() {
                        acts.push(Act::CallDm { key: s.key.clone(), channel: id, video: true });
                    }
                    if icon_button(ui, 32.0, "Start a voice call", false, |p, r, c| icons::phone(p, r, c)).clicked() {
                        acts.push(Act::CallDm { key: s.key.clone(), channel: id, video: false });
                    }
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                let room = ui.available_width();
                if let Some(w) = &with {
                    let name = s.member_name(w);
                    let face = self.face_moving(ui.ctx(), s, w, resp.hovered());
                    avatar(ui.painter(), r.center(), 13.0, w, &name, false, theme::MAIN(), face);
                    status_dot(ui.painter(), r.center() + vec2(9.5, 9.5), crate::app::Presence::in_server(s, w), theme::MAIN());
                    let shield = if crate::trust::shown(st, w, &name).is_some() { 20.0 } else { 0.0 };
                    let named = crate::emoji::label_line(ui, &name, theme::bold_font(15.0), theme::TEXT(), room - shield - 6.0, &mut |_| None);
                    crate::trust::badge(ui, st, w, &name, 14.0);
                    let named = named.interact(Sense::click());
                    self.profile_toggle(&resp.union(named), st, s, w, acts);
                } else if let Some(g) = &group {
                    let p = ui.painter().clone();
                    crate::calls::group_picture(self, &p, ui.ctx(), s, g, &st.my_uid, r.center(), 13.0, theme::MAIN());
                    crate::emoji::label_line(ui, &s.group_name(g, &st.my_uid), theme::bold_font(15.0), theme::TEXT(), room - 6.0, &mut |_| None);
                } else if let Some(c) = s.channel(id) {
                    let at = Rect::from_center_size(r.center(), vec2(19.0, 19.0));
                    if c.kind == ChannelKind::Voice { icons::chat(ui.painter(), at, theme::DIM()) } else { icons::hash(ui.painter(), at, theme::DIM()) }
                    let ctx = ui.ctx().clone();
                    crate::emoji::name_line(ui, &c.name, theme::bold_font(15.0), theme::TEXT(), Some(room - 6.0), &mut |e| self.custom_emoji_tex(&ctx, &s.key, e));
                    if !c.topic.trim().is_empty() {
                        resp.on_hover_text(c.topic.trim());
                    }
                }
            });
        });
    }

    fn compact_people(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some((s, id)) = self.compact_open(st) else { return };
        let group = s.group(id).cloned();
        let title = match (&group, s.channel(id)) {
            (Some(g), _) => s.group_name(g, &st.my_uid),
            (_, Some(c)) => crate::emoji::without_emoji(&c.name).trim().to_string(),
            _ => String::new(),
        };
        self.compact_top(ui, false, |_, ui| {
            let room = ui.available_width() - 6.0;
            crate::emoji::label_line(ui, &format!("Who's in {title}"), theme::bold_font(15.0), theme::TEXT(), room, &mut |_| None);
        });
        match &group {
            Some(g) => self.group_members_panel(ui, st, &s, g, acts),
            None => self.member_list(ui, st, &s, Some(id), acts),
        }
    }
}

/// What's said of a talk key a program keeps, with so much room: in fewer words where it's the only way to have the program's name after it whole. (0.17.2: it was "Task Mana…".)
fn kept_title(p: &egui::Painter, room: f32) -> &'static str {
    let fits = |t: &&str| p.layout_no_wrap((*t).into(), theme::bold_font(12.0), theme::TEXT()).size().x <= room;
    [crate::app::TALK_KEPT, "Key not heard"].into_iter().find(fits).unwrap_or(crate::app::TALK_KEPT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_folds_to_its_own_corner() {
        let full = Rect::from_min_size(pos2(200.0, 100.0), FULL);
        let at = by_the_corner(full, SLIM);
        assert_eq!(at + vec2(SLIM.x, 0.0), full.right_top(), "the button that did it stays under the pointer");
        // And back out from there, to where it was.
        assert_eq!(by_the_corner(Rect::from_min_size(at, SLIM), FULL), full.min);
        // Kept on the screen: opened out from a corner of it, over its edge, or from one that's too small.
        let screen = Rect::from_min_size(pos2(1920.0, 0.0), vec2(1920.0, 1040.0));
        assert_eq!(kept_in(screen, pos2(1500.0, 300.0), FULL), pos2(1920.0, 240.0));
        assert_eq!(kept_in(screen, pos2(3600.0, -20.0), SLIM), pos2(3840.0 - SLIM.x, 0.0));
        assert_eq!(kept_in(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 500.0)), pos2(50.0, 50.0), FULL), Pos2::ZERO);
    }

    /// Two screens of different scales: a window's put back where it was, in the screens' own pixels, as big as the screen it
    /// goes to makes it. (By the points of the one it came from, it was looked for where there's no screen, and opened out
    /// on the wrong one.)
    #[test]
    fn it_goes_back_to_the_screen_it_was_on() {
        // The main one, 2560 by 1440 at 150%, and one at 100% to its right; a taskbar at the bottom of each.
        let main = Rect::from_min_max(Pos2::ZERO, pos2(2560.0, 1400.0));
        let second = Rect::from_min_max(pos2(2560.0, 0.0), pos2(4480.0, 1040.0));
        let screens = |p: Pos2| [(main, Some(1.5)), (second, Some(1.0))].into_iter().find(|(r, _)| r.contains(p));
        // Folded on the second, taken to the main one, opened out from there.
        let was = pos2(2700.0, 100.0);
        assert_eq!(on_screen(was, FULL, 1.5, 1.0, None, screens), Some(was));
        // The slim one, by the second's right edge, folded from the main one: it's 340 pixels wide there, not 510.
        let slim = pos2(4130.0, 40.0);
        assert_eq!(on_screen(slim, SLIM, 1.5, 1.0, None, screens), Some(slim));
        // And the other way: on the main one it's bigger than it was, and kept in all the same.
        assert_eq!(on_screen(pos2(2200.0, 40.0), SLIM, 1.0, 1.0, None, screens), Some(pos2(2560.0 - 510.0, 40.0)));
        // Zoomed (Ctrl and +), a point's that much more of them.
        assert_eq!(on_screen(pos2(4130.0, 40.0), SLIM, 1.25, 1.25, None, screens), Some(pos2(4480.0 - 425.0, 40.0)));
        // Maximized on the main one: its corner's off that by the frame it has then, and it's still that one's.
        let whole = Rect::from_min_max(pos2(-11.0, -11.0), pos2(2571.0, 1411.0));
        assert_eq!(on_screen(by_the_corner(whole, FULL * 1.5), FULL, 1.5, 1.0, None, screens), Some(pos2(2560.0 - 1920.0, 0.0)));
        // Where there's no screen any more, it can't be said.
        assert_eq!(on_screen(pos2(5000.0, 40.0), SLIM, 1.0, 1.0, None, screens), None);
        // Opened out from the left edge of the main one: most of it would be off that, with its middle on no screen. It's put
        // on the one the slim one is on.
        let slim = Rect::from_min_size(pos2(0.0, 100.0), SLIM * 1.5);
        let here = by_the_corner(slim, FULL * 1.5);
        assert_eq!((here, on_screen(here, FULL, 1.5, 1.0, None, screens)), (pos2(-1410.0, 100.0), None));
        assert_eq!(on_screen(here, FULL, 1.5, 1.0, Some(under_top(slim, 1.5)), screens), Some(pos2(0.0, 100.0)));
        // (X11's one screen, which doesn't say: the points are as big as they are here.)
        let one = |p: Pos2| main.contains(p).then_some((main, None));
        assert_eq!(on_screen(pos2(2200.0, 40.0), SLIM, 1.5, 1.0, None, one), Some(pos2(2560.0 - 510.0, 40.0)));
        // Folded from a laptop at 250% to where it was, against the right edge of a screen at 100%: it's 340 pixels wide there.
        // (By the laptop's 850, its middle was past that screen's edge, and it went by the full window's corner instead.)
        let laptop = Rect::from_min_max(Pos2::ZERO, pos2(2880.0, 1700.0));
        let beside = Rect::from_min_max(pos2(2880.0, 0.0), pos2(4800.0, 1040.0));
        let two = |p: Pos2| [(laptop, Some(2.5)), (beside, Some(1.0))].into_iter().find(|(r, _)| r.contains(p));
        let kept = pos2(4800.0 - SLIM.x, 40.0);
        assert_eq!(two(under_top(Rect::from_min_size(kept, SLIM * 2.5), 2.5)), None);
        assert_eq!(on_screen(kept, SLIM, 2.5, 1.0, None, two), Some(kept));
        // (Zoomed on that laptop, and on a screen of a scale nobody offers.)
        assert_eq!(on_screen(pos2(4800.0 - 425.0, 40.0), SLIM, 3.125, 1.25, None, two), Some(pos2(4800.0 - 425.0, 40.0)));
        let odd = |p: Pos2| [(laptop, Some(2.5)), (beside, Some(1.13))].into_iter().find(|(r, _)| r.contains(p));
        assert_eq!(on_screen(pos2(4400.0, 40.0), SLIM, 2.5, 1.0, None, odd), Some(pos2(4400.0, 40.0)));
    }

    /// Windows, with screens of different scales, as winit 0.30 has a window on them. What it's told is made pixels by the
    /// scale it has as it hears it. With most of it on another screen it takes that one's scale, as big as it was in points,
    /// but no smaller than the least it was told, in pixels as they were. Maximized, it's as big as the screen, till it's
    /// told a size or a place; told the least it may be, it's a frame's width short of it.
    struct Windows {
        screens: Vec<(Rect, f32)>,
        at: Pos2,
        size: Vec2,
        least: Vec2,
        scale: f32,
        /// Maximized, and what it was before it was.
        full: Option<(Pos2, Vec2)>,
    }

    impl Windows {
        /// The screen that has most of it.
        fn on(&self) -> (Rect, f32) {
            let area = |r: Rect| r.width().max(0.0) * r.height().max(0.0);
            let w = Rect::from_min_size(self.at, self.size);
            *self.screens.iter().max_by(|a, b| area(a.0.intersect(w)).total_cmp(&area(b.0.intersect(w)))).unwrap()
        }

        fn put(&mut self, at: Pos2, size: Vec2) {
            (self.at, self.size) = (at, size.max(self.least));
            let (screen, scale) = self.on();
            if scale == self.scale {
                return;
            }
            self.size = (self.size * (scale / self.scale)).max(self.least);
            self.scale = scale;
            // (Off that screen again by its new size, it's nudged back onto it.)
            while self.on().1 != scale {
                self.at.x += if self.on().0.left() == screen.right() { -1.0 } else { 1.0 };
            }
        }

        fn maximize(&mut self, on: bool) {
            if on && self.full.is_none() {
                self.full = Some((self.at, self.size));
                let screen = self.on().0;
                (self.at, self.size) = (screen.min, screen.size());
            } else if !on && let Some((at, size)) = self.full.take() {
                self.put(at, size);
            }
        }

        fn hear(&mut self, told: Vec<ViewportCommand>) {
            for c in told {
                match c {
                    ViewportCommand::OuterPosition(p) => {
                        self.maximize(false);
                        self.put(p * self.scale, self.size);
                    }
                    ViewportCommand::InnerSize(s) => {
                        self.maximize(false);
                        self.put(self.at, s * self.scale);
                    }
                    ViewportCommand::MinInnerSize(s) => {
                        self.least = s * self.scale;
                        if self.full.is_some() { self.size -= Vec2::splat(11.0) } else { self.put(self.at, self.size) }
                    }
                    ViewportCommand::Maximized(on) => self.maximize(on),
                    _ => unreachable!(),
                }
            }
        }

        /// Tells it, and goes on telling it, a frame at a time. How long till it was drawn, and till it was there.
        fn settles(&mut self, slim: bool, at: Pos2, maximized: bool) -> (f64, f64) {
            let (size, least) = if slim { (SLIM, SLIM_LEAST) } else { (FULL, FULL_LEAST) };
            let mut due = Due { size, least, at: Some(at), maximized, since: 5.0, told: 5.0, wait: 0.35, ppp: self.scale, tries: 0, sized: false };
            // (As `fold` and `unfold` have it. It's looked at in that same frame too, and it's as it was then: it hears it
            // all after.)
            let mut told: Vec<_> = self.full.map(|_| ViewportCommand::Maximized(false)).into_iter().chain(due.tell(!slim)).collect();
            told.extend(maximized.then_some(ViewportCommand::Maximized(true)));
            let (again, done) = due.step(5.0, slim, self.size.x / self.scale, self.scale, self.full.is_some(), self.full.is_none().then_some(self.at));
            assert!(!done && !due.sized);
            self.hear(told.into_iter().chain(again).collect());
            let (mut drawn, mut now) = (None, 5.0);
            loop {
                now += 1.0 / 60.0;
                let (again, done) = due.step(now, slim, self.size.x / self.scale, self.scale, self.full.is_some(), self.full.is_none().then_some(self.at));
                drawn = drawn.or(due.sized.then_some(now));
                if done {
                    return (drawn.unwrap() - 5.0, now - 5.0);
                }
                self.hear(again);
            }
        }
    }

    /// Folded and opened out between screens of different scales, the window gets to where it was told to go, as big as it was
    /// told to be there. (Told its size before its place, one opened out by the edge of the next screen was that one's by the
    /// time it heard where to go, and went to a third less than that, further off each time.)
    #[test]
    fn it_gets_there_from_a_screen_of_another_scale() {
        let main = (Rect::from_min_max(Pos2::ZERO, pos2(2560.0, 1440.0)), 1.5);
        let second = (Rect::from_min_max(pos2(2560.0, 0.0), pos2(4480.0, 1080.0)), 1.0);
        let on = |at: Pos2, points: Vec2, least: Vec2, scale: f32| Windows { screens: vec![main, second], at, size: points * scale, least: least * scale, scale, full: None };
        let gets_there = |mut w: Windows, slim: bool, at: Pos2, scale: f32| {
            let (drawn, there) = w.settles(slim, at, false);
            let (size, least) = if slim { (SLIM, SLIM_LEAST) } else { (FULL, FULL_LEAST) };
            assert_eq!((w.at, w.size, w.least, w.scale), (at, size * scale, least * scale, scale), "slim {slim}, to {at}");
            assert!(drawn < 0.06 && there < 0.2, "drawn after {drawn}, there after {there}");
        };
        // The slim one by the main screen's right edge, opened out to further left on it.
        gets_there(on(pos2(2050.0, 150.0), SLIM, SLIM_LEAST, 1.5), false, pos2(400.0, 150.0), 1.5);
        // (As it was told till now, and not again.)
        let mut w = on(pos2(2050.0, 150.0), SLIM, SLIM_LEAST, 1.5);
        w.hear(vec![ViewportCommand::MinInnerSize(FULL_LEAST), ViewportCommand::InnerSize(FULL), ViewportCommand::OuterPosition(pos2(400.0, 150.0) / 1.5)]);
        assert!((w.at - pos2(267.0, 100.0)).length() < 1.0, "the model has the fault: {}", w.at);
        // A full one that lies across both, most of it on the second, folded to where the slim one was on the main one.
        gets_there(on(pos2(2000.0, 100.0), FULL, FULL_LEAST, 1.0), true, pos2(2040.0, 150.0), 1.5);
        // From the one screen to the other, there and back, folding and opening out.
        gets_there(on(pos2(300.0, 100.0), FULL, FULL_LEAST, 1.5), true, pos2(4130.0, 40.0), 1.0);
        gets_there(on(pos2(4130.0, 40.0), SLIM, SLIM_LEAST, 1.0), false, pos2(300.0, 100.0), 1.5);
        gets_there(on(pos2(2700.0, 100.0), FULL, FULL_LEAST, 1.0), true, pos2(2000.0, 40.0), 1.5);
        gets_there(on(pos2(2000.0, 40.0), SLIM, SLIM_LEAST, 1.5), false, pos2(2900.0, 100.0), 1.0);
        // On one screen it's told once, and there at the first look.
        let mut w = on(pos2(500.0, 100.0), SLIM, SLIM_LEAST, 1.5);
        let (drawn, there) = w.settles(false, pos2(200.0, 100.0), false);
        assert!(drawn == there && there < 0.02);
        // Maximized when it was folded, it's that again, on the screen it was on, all of it, and what it was before it when it
        // isn't any more. (Told its place once more in the frame it was told all this in, it was in the corner instead, no
        // longer maximized. And told the least it may be, on a screen of another scale, it was short of its edges.)
        for (from, place, points, scale, screen) in [
            (on(pos2(2050.0, 150.0), SLIM, SLIM_LEAST, 1.5), pos2(400.0, 150.0), FULL, 1.5, main.0),
            (on(pos2(4130.0, 40.0), SLIM, SLIM_LEAST, 1.0), pos2(300.0, 100.0), FULL, 1.5, main.0),
            (on(pos2(2000.0, 40.0), SLIM, SLIM_LEAST, 1.5), pos2(2900.0, 100.0), FULL, 1.0, second.0),
        ] {
            let mut w = from;
            let (drawn, there) = w.settles(false, place, true);
            assert_eq!((w.full.map(|f| f.0), Rect::from_min_size(w.at, w.size), w.scale), (Some(place), screen, scale), "to {place}");
            assert!(drawn == there && there < 0.02, "there after {there}");
            // And folded from that, it's out of it.
            w.settles(true, place, false);
            assert_eq!((w.full, w.at), (None, place));
            assert!((w.size - SLIM * scale).abs().max_elem() < 1.0 && points == FULL, "{:?}", w.size);
        }
    }

    /// A window that was maximized takes no size on Wayland till the desktop's said it isn't any more: it's told again then,
    /// and not taken for the full one meanwhile, as wide as it is. (It opened out to the slim one's size.)
    #[test]
    fn a_maximized_one_is_not_there_yet() {
        let due = |maximized: bool| Due { size: FULL, least: FULL_LEAST, at: None, maximized, since: 0.0, told: 0.0, wait: 0.8, ppp: 1.0, tries: 0, sized: false };
        let mut d = due(false);
        assert_eq!((d.step(0.02, false, 1920.0, 1.0, true, None), d.sized), ((Vec::new(), false), false));
        assert_eq!((d.step(0.2, false, SLIM.x, 1.0, false, None), d.sized), ((vec![ViewportCommand::InnerSize(FULL)], false), false));
        assert_eq!((d.step(0.22, false, FULL.x, 1.0, false, None), d.sized), ((Vec::new(), true), true));
        // One that's to be maximized is there once it is, on whatever screen: it's told nothing, which would end that. (Nor
        // while it's waited for. The least it may be on a screen of another scale, it's told when it isn't any more.)
        let mut d = due(true);
        assert_eq!((d.step(0.2, false, SLIM.x, 1.0, false, Some(pos2(9.0, 9.0))), d.sized), ((Vec::new(), false), false));
        assert_eq!(d.step(0.22, false, 1706.0, 1.5, true, None), (Vec::new(), true));
        assert!(d.other(1.5) && !d.other(1.0));
        // And one the desktop never lets be is drawn as it is, after a while.
        for ppp in [1.0, 1.5] {
            let mut d = due(false);
            assert_eq!((d.step(0.81, false, 1920.0, ppp, true, None), d.sized), ((Vec::new(), true), true));
        }
    }

    /// Pyr's first frame can take longer than the window's waited for (as the PC starts, or with a heavy skin to read): on a
    /// screen of another scale than the main one it's told its size by that one's all the same. (It stayed half as wide
    /// again, and was kept so.)
    #[test]
    fn a_slow_first_frame_is_not_all_the_wait_there_is() {
        let mut d = Due { size: SLIM, least: SLIM_LEAST, at: None, maximized: false, since: 0.0, told: 0.0, wait: 0.35, ppp: 1.5, tries: 0, sized: false };
        let told = vec![ViewportCommand::MinInnerSize(SLIM_LEAST), ViewportCommand::InnerSize(SLIM)];
        assert_eq!((d.step(0.6, true, 450.0, 1.0, false, None), d.sized), ((told, false), false));
        assert_eq!((d.step(0.62, true, 340.0, 1.0, false, None), d.sized), ((Vec::new(), true), true));
    }

    #[test]
    fn what_opens_by_itself_in_the_slim_window() {
        let at = |k: &str, c: ChannelId| Some((k.to_string(), c));
        let here = |c: Compact| (c.reading, c.people);
        // Folded, it's the channels, whatever was opened in the full one since the last time. (It opened that one's chat.)
        let mut c = Compact { reading: true, people: true, channel: at("ember", 2), page: Page::Chat, ..Default::default() };
        c.start();
        c.follow(at("ember", 3), |_| true);
        assert_eq!((c.page, c.reading, c.people), (Page::Channels, false, false));
        // A message gone to in another channel: that one's chat, not who's in it.
        c.people = true;
        c.follow(at("ember", 4), |_| true);
        assert_eq!((c.channel.clone(), here(c)), (at("ember", 4), (true, false)));
        // The channel I'm reading is gone, and there's another in its place: the channels, not that one's chat.
        let mut c = Compact { reading: true, people: true, channel: at("ember", 4), ..Default::default() };
        c.follow(at("ember", 1), |_| false);
        assert_eq!(here(c), (false, false));
        // Its whole server is; and I went to another, or it's only the same one.
        let mut c = Compact { reading: true, channel: at("ember", 4), ..Default::default() };
        c.follow(at("frost", 1), |_| false);
        assert_eq!(here(c), (false, false));
        let mut c = Compact { reading: true, channel: at("ember", 4), ..Default::default() };
        c.follow(at("frost", 1), |_| true);
        c.follow(at("frost", 1), |_| false);
        assert_eq!(here(c), (true, false));
    }

    /// On Hyprland, where the slim window's asked to be: by the top right corner of the full one's tile, or where it was left,
    /// and all of it where windows go.
    #[test]
    fn it_has_a_place_on_hyprland_too() {
        let rooms = [(0, [0, 26, 1920, 1080]), (1, [1920, 0, 4480, 1440])];
        let w = |at: (i32, i32), size: (i32, i32), monitor: i64| Win { at, size, floating: false, pinned: false, filling: false, monitor, address: String::new() };
        let tile = w((22, 48), (1876, 1010), 0);
        let slim = |at: (i32, i32), pinned: bool| Want::Floating { at, size: (340, 660), pinned, filling: false };
        assert_eq!(on_desk(&rooms, &tile, SLIM, None, false), slim((22 + 1876 - 340, 48), false));
        assert_eq!(on_desk(&rooms, &tile, SLIM, Some([2000, 300]), true), slim((2000, 300), true), "left on the other monitor");
        assert_eq!(on_desk(&rooms, &tile, SLIM, Some([1700, 700]), false), slim((1580, 420), false), "half off this one");
        assert_eq!(on_desk(&rooms, &tile, SLIM, Some([5000, 300]), false), slim((1558, 48), false), "on one that's gone");
        // A low tile's corner, and one on a monitor nobody knows of.
        assert_eq!(on_desk(&rooms, &w((22, 700), (900, 358), 0), SLIM, None, false), slim((582, 420), false));
        assert_eq!(on_desk(&rooms, &w((22, 700), (900, 358), 9), SLIM, None, false), slim((582, 700), false));
    }

    #[test]
    fn nothing_is_drawn_in_a_window_that_is_not_there_yet() {
        // Folding: not in the full one's width; opening out: not in the slim one's (Settings had less than no room in it).
        assert!(!there(true, SLIM.x, FULL.x) && there(true, SLIM.x, SLIM.x));
        assert!(!there(false, FULL.x, SLIM.x) && there(false, FULL.x, FULL.x));
        // Opened out to less than it was told (a screen that small), it's still the full one's.
        assert!(there(false, 1900.0, FULL_LEAST.x));
    }

    #[test]
    fn it_opens_as_it_was_left() {
        let mut set = Settings::default();
        assert!(!set.compact, "the full window's how Pyr comes");
        assert_eq!(window(&set).inner_size, Some(FULL));
        assert_eq!(window(&set).min_inner_size, Some(FULL_LEAST));
        set.compact = true;
        assert_eq!((window(&set).inner_size, window(&set).min_inner_size), (Some(SLIM), Some(SLIM_LEAST)));
        set.compact_size = Some([420, 900]);
        assert_eq!(size_kept(&set), vec2(420.0, 900.0));
        // (Whatever's in the file, it's a window.)
        set.compact_size = Some([0, 4_000_000_000]);
        assert_eq!(size_kept(&set), vec2(SLIM_LEAST.x, 2400.0));
    }

    #[test]
    fn the_calls_buttons_fit_the_narrowest_window() {
        for w in [SLIM_LEAST.x, 320.0, SLIM.x, 420.0, 600.0] {
            let (size, hang, gap) = dock_sizes(w, 5);
            let all = 5.0 * (size + gap) + hang;
            assert!(all <= w - 8.0, "{w}: {all}");
            assert!(gap >= 5.0 && size >= 38.0, "{w}: big enough to hit, and apart");
        }
    }

    /// My visualizer goes over them, clear of them, and nothing's drawn on it.
    #[test]
    fn my_visualizer_is_over_the_buttons() {
        for w in [SLIM_LEAST.x, SLIM.x, 600.0] {
            let bar = Rect::from_min_size(pos2(0.0, 500.0), vec2(w, DOCK + VOICE));
            let (size, _, _) = dock_sizes(w, 5);
            let (r, buttons) = (voice_at(bar), bar.bottom() - DOCK / 2.0 - size / 2.0);
            assert!(bar.contains_rect(r) && r.height() >= 20.0 && r.width() >= w - 30.0, "{w}: {r:?}");
            assert!(r.bottom() + 5.0 <= buttons, "{w}: {} on the buttons at {buttons}", r.bottom());
        }
    }

    /// Off and on, by itself: the small ones by everyone's names stay, and the look that's picked.
    #[test]
    fn my_visualizer_goes_off_and_on() {
        let set = Settings { voice_meter: "wave".into(), ..Default::default() };
        assert!(my_voice_shows(&set), "it's there from the start");
        let off = my_voice_set(&set, false);
        assert!(!my_voice_shows(&off) && off.voice_meters_on() && Style::look_of(&off.voice_meter) == Style::Wave);
        assert_eq!(my_voice_set(&off, true), set);
        // All of them were turned off in Settings: turned on here, they're back as they were.
        let none = Settings { voice_meter: Style::off_setting("wave"), ..set.clone() };
        assert!(!my_voice_shows(&none));
        assert_eq!(my_voice_set(&none, true), set);
        // A look picked while it's off shows it.
        let picked = my_voice_set(&Style::Bars.picked(&off), true);
        assert!(my_voice_shows(&picked) && picked.voice_meter == "bars");
    }

    #[test]
    fn further_in_slides_in_over() {
        let mut deep = [Page::People, Page::Chat, Page::Channels, Page::Messages];
        deep.sort_by_key(|p| p.depth());
        assert_eq!(deep, [Page::Channels, Page::Messages, Page::Chat, Page::People]);
    }

    /// A program that keeps the talk key is named whole in the slim window (189 points are left for it there), and in all the words there are where there's room.
    #[test]
    fn who_keeps_the_talk_key_is_named_whole() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let p = ctx.debug_painter();
            let wide = |t: &str, bold: bool| p.layout_no_wrap(t.into(), if bold { theme::bold_font(12.0) } else { theme::font(12.0) }, theme::TEXT()).size().x;
            for name in ["Task Manager", "Registry Editor", "Game"] {
                let after = wide(&format!(" · {name}"), false);
                let said = kept_title(&p, 189.0 - after);
                assert!(wide(said, true) + after <= 189.0, "{said} · {name}");
                assert_eq!(kept_title(&p, 400.0 - after), crate::app::TALK_KEPT);
            }
            // (One that's too long either way is cut, after all the words.)
            assert_eq!(kept_title(&p, 20.0), crate::app::TALK_KEPT);
        });
    }

    #[test]
    fn who_is_in_there_in_words() {
        let n = |v: &[&str]| names(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), 3);
        assert_eq!(n(&["Mara"]), "Mara");
        assert_eq!(n(&["Mara", "Theo"]), "Mara and Theo");
        assert_eq!(n(&["Mara", "Theo", "Rae"]), "Mara, Theo and Rae");
        assert_eq!(n(&["Mara", "Theo", "Rae", "Kai"]), "Mara, Theo and 2 more");
    }
}
