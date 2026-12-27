//! (0.17.3) The menu of Pyr's icon by the clock, in Pyr's own look: a small window of its own (gorpnostic: "make it a custom context
//! menu", with the voice channel you're in, who's there, their screens at a glance, and sharing your own).
//!
//! Everything Windows' menu had, and over it, while you're in a call, where you are and who's with you. Someone who's sharing has a
//! Watch button: their screen comes up right there in the menu, and a click on it opens Pyr on it. What was only watched in the menu
//! isn't any more once that's gone.
//!
//! The icon's window procedure asks for it ([`open`]); Pyr's own window, which has its app run though it's hidden, has the window made
//! ([`step`], with the pictures there are to show), and that one's laid out by itself ([`draw`]). It's kept unseen till it's where it
//! goes, by the icon and as high as what's in it. What it does to windows is done between frames, by the icon's window procedure
//! ([`settle`]). It goes when something's chosen, with Escape, or when you click anywhere else. If it can't be made, the icon has
//! Windows' menu, as it had before.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, TextureId, Vec2, ViewportCommand, ViewportId, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::idle::Status as Mine;
use pyr_engine::state::VideoKey;
use pyr_engine::video::{ScreenSource, SourceKind};
use pyr_proto::control::SessionId;
use pyr_proto::media::track;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, HWND_TOPMOST, SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos};

use crate::app::{Act, Dialog, Presence, PyrApp, VoiceMark};
use crate::tray::{self, CMD_CHECK, CMD_COMPACT, CMD_OPEN, CMD_QUIT, CMD_UPDATE};
use crate::{icons, menu, theme};

/// How wide it is, and what's round its rows.
const WIDTH: f32 = 300.0;
const EDGE: f32 = 6.0;
/// Someone in the call.
const PERSON: f32 = 34.0;
/// With more in the call than fit in this, they scroll.
const PEOPLE: f32 = 330.0;

struct Open {
    id: ViewportId,
    /// Where the icon was clicked, in the screens' pixels.
    at: (i32, i32),
    since: Instant,
    /// Where the window's to go, and where it's been put (left, top, width, height).
    goes: Option<[i32; 4]>,
    put: Option<[i32; 4]>,
    /// The frame it was first laid out in at the size it has now.
    fits: Option<u64>,
    /// It's on the screen since; and it's had the keyboard.
    seen: Option<Instant>,
    front: bool,
    faces: HashMap<String, TextureId>,
    videos: HashMap<VideoKey, (TextureId, Vec2)>,
    /// The shares that are only being watched because of it.
    began: Vec<VideoKey>,
    /// Which screen to share is being asked.
    sharing: bool,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
/// Pyr's window runs, so it can be made.
static READY: AtomicBool = AtomicBool::new(false);
/// It was asked for once, and never came.
static FAILED: AtomicBool = AtomicBool::new(false);

/// What Pyr's window is to show, once it's up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wanted {
    /// What to share.
    Share,
    /// The call; and in it, this share.
    Call,
    See(VideoKey),
}
static WANTED: Mutex<Option<Wanted>> = Mutex::new(None);

fn kept<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(id: ViewportId, f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    kept(&OPEN).as_mut().filter(|o| o.id == id).map(f)
}

pub fn want(what: Wanted) {
    *kept(&WANTED) = Some(what);
}

/// Pyr's window can't make it for now (it's updating, or the graphics card's away).
pub fn not_now() {
    READY.store(false, Ordering::Relaxed);
}

/// Whether `window` is it.
pub fn is(window: ViewportId) -> bool {
    kept(&OPEN).as_ref().is_some_and(|o| o.id == window)
}

#[cfg(feature = "shots")]
pub fn id() -> Option<ViewportId> {
    kept(&OPEN).as_ref().map(|o| o.id)
}

/// Opens it at the icon. `false`: it can't be, so Windows' menu it is.
pub fn open(ctx: &egui::Context, engine: &Engine, x: i32, y: i32) -> bool {
    if !READY.load(Ordering::Relaxed) || FAILED.load(Ordering::Relaxed) {
        return false;
    }
    close(ctx, engine);
    // (A window of its own each time: the one before may not be gone yet.)
    static NTH: AtomicU64 = AtomicU64::new(0);
    let id = ViewportId::from_hash_of(("tray-menu", NTH.fetch_add(1, Ordering::Relaxed)));
    *kept(&OPEN) = Some(Open {
        id,
        at: (x, y),
        since: Instant::now(),
        goes: None,
        put: None,
        fits: None,
        seen: None,
        front: false,
        faces: HashMap::new(),
        videos: HashMap::new(),
        began: Vec::new(),
        sharing: false,
    });
    ctx.request_repaint();
    true
}

/// It goes, and so does what was only watched in it.
fn close(ctx: &egui::Context, engine: &Engine) {
    let Some(o) = kept(&OPEN).take() else { return };
    for k in o.began {
        engine.watch(k.session, k.track, false);
    }
    // (Out of sight at once; the window itself goes when Pyr's own no longer has it.)
    ctx.send_viewport_cmd_to(o.id, ViewportCommand::Visible(false));
    ctx.request_repaint_of(ViewportId::ROOT);
}

/// From Pyr's own window, each time its app is run (and nothing's held of the state).
pub fn step(app: &mut PyrApp, ctx: &egui::Context, acts: &mut Vec<Act>) {
    READY.store(true, Ordering::Relaxed);
    let up = !tray::window_hidden() && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
    if let Some(w) = up.then(|| kept(&WANTED).take()).flatten() {
        match w {
            Wanted::Share => {
                acts.push(Act::RefreshDevices);
                app.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
            }
            Wanted::Call => app.show_call(),
            Wanted::See(k) => {
                acts.push(Act::Watch { session: k.session, track: k.track, on: true });
                app.show_call();
            }
        }
    }
    let Some((id, late)) = kept(&OPEN).as_ref().map(|o| (o.id, o.seen.is_none() && o.since.elapsed() > Duration::from_secs(4))) else { return };
    let engine = app.engine.clone();
    if late {
        tracing::warn!("the icon's menu never came up: it's Windows' own from now on");
        FAILED.store(true, Ordering::Relaxed);
        close(ctx, &engine);
        return;
    }
    // The pictures it shows: everyone's face, and the shares that are watched.
    let (mut faces, mut shares) = (HashMap::new(), Vec::new());
    {
        let st = engine.state();
        if let Some((c, s)) = st.call.as_ref().and_then(|c| Some((c, st.server(&c.server_key)?))) {
            for p in s.voice_in(c.channel_id) {
                if let Some(t) = app.face(ctx, s, &p.user_id) {
                    faces.insert(p.user_id.clone(), t);
                }
            }
            shares.extend(c.watching.iter().filter(|k| k.track == track::SCREEN).copied());
        }
    }
    let videos = shares.into_iter().filter_map(|k| Some((k, app.picture_of(k)?))).collect();
    with(id, |o| (o.faces, o.videos) = (faces, videos));
    let updater = app.updater.clone();
    let how = egui::ViewportBuilder::default()
        .with_title("Pyr's menu")
        .with_inner_size(vec2(WIDTH, 420.0))
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_always_on_top()
        .with_drag_and_drop(false);
    ctx.show_viewport_deferred(id, how, move |ctx, _| draw(ctx, &engine, &updater));
}

/// A share has a new frame: it's put on its picture, and the menu painted again as it was.
pub fn paint_again(app: &mut PyrApp) -> eframe::Again {
    let shares: Vec<(VideoKey, Vec2)> = kept(&OPEN).as_ref().map(|o| o.videos.iter().map(|(k, v)| (*k, v.1)).collect()).unwrap_or_default();
    if shares.is_empty() {
        // (A share's first frame: it's laid out with it soon enough, as it is ten times a second.)
        return eframe::Again::Rest;
    }
    for (k, size) in shares {
        if app.picture_of(k).is_none_or(|p| p.1 != size) {
            return eframe::Again::LayOut;
        }
    }
    eframe::Again::Paint
}

/// Someone in the call.
struct Person {
    uid: String,
    session: SessionId,
    name: String,
    me: bool,
    talking: bool,
    live: bool,
    watching: bool,
    marks: Vec<VoiceMark>,
}

struct Call {
    place: String,
    /// Where that is, or what's the matter.
    under: String,
    fine: bool,
    private: bool,
    people: Vec<Person>,
    sharing: bool,
    /// In the AFK channel, where there's no sharing.
    quiet: bool,
}

/// All it says, read in one go.
struct Now {
    call: Option<Call>,
    compact: bool,
    muted: bool,
    deafened: bool,
    status: Mine,
    screens: Vec<ScreenSource>,
}

impl Now {
    fn of(engine: &Engine) -> Now {
        let (muted, deafened) = engine.voice_prefs();
        let status = engine.status();
        let st = engine.state();
        let call = st.call.as_ref().and_then(|c| {
            let s = st.server(&c.server_key)?;
            let people: Vec<Person> = s
                .voice_in(c.channel_id)
                .into_iter()
                .map(|p| Person {
                    uid: p.user_id.clone(),
                    session: p.session,
                    name: s.member_name(&p.user_id),
                    me: p.session == c.session,
                    talking: c.speaking.contains(&p.session),
                    live: p.tracks.iter().any(|t| t.id == track::SCREEN),
                    watching: c.watching.contains(&VideoKey { session: p.session, track: track::SCREEN }),
                    marks: crate::app::voice_marks(s, p).into_iter().filter(|m| !matches!(m, VoiceMark::Live)).collect(),
                })
                .collect();
            let private = s.is_private(c.channel_id);
            let (under, fine) = match &c.audio_error {
                Some(_) => ("Sound problem: open Pyr to see it".to_string(), false),
                None if private => (format!("In a call · {} ms", c.stats.rtt_ms), true),
                None => (format!("{} · {} ms", s.name, c.stats.rtt_ms), true),
            };
            Some(Call {
                place: st.call_place(&c.server_key, c.channel_id),
                under,
                fine,
                private,
                quiet: s.voice.get(&c.session).is_some_and(|p| p.afk),
                people,
                sharing: c.screen_on,
            })
        });
        Now { call, compact: st.settings.compact, muted, deafened, status, screens: screens(&st.devices.screens) }
    }
}

/// The screens there are to share (not the windows: those are for Pyr's own window to pick from).
fn screens(all: &[ScreenSource]) -> Vec<ScreenSource> {
    // (Development builds, see `share_picker`: a trial has no business with the PC's real screens.)
    #[cfg(debug_assertions)]
    if let Some(id) = pyr_proto::env_var("DEV_SHARE").filter(|s| !s.is_empty()) {
        return vec![ScreenSource { id, name: "Test".into(), kind: SourceKind::Monitor, width: 1920, height: 1080 }];
    }
    all.iter().filter(|s| s.kind == SourceKind::Monitor).cloned().collect()
}

/// What was chosen.
enum Did {
    /// Something Windows' menu has too (tray.rs).
    Tell(usize),
    Show(Wanted),
    Status(Mine),
    Mute(bool),
    Deafen(bool),
    Leave,
    Watch(SessionId, bool),
    WhichScreen,
    Share(String),
    StopSharing,
}

fn draw(ctx: &egui::Context, engine: &Engine, updater: &crate::update::Updater) {
    let id = ctx.viewport_id();
    // (Closed: it's still there till Pyr's own window lets go of it.)
    let Some((faces, videos, sharing)) = with(id, |o| (o.faces.clone(), o.videos.clone(), o.sharing)) else { return };
    #[cfg(feature = "shots")]
    crate::shots::menu_taken(ctx);
    let now = Now::of(engine);
    let mut did = Vec::new();
    let fill = ctx.style().visuals.window_fill;
    let mut high = 0.0;
    egui::CentralPanel::default().frame(egui::Frame::new().fill(fill)).show(ctx, |ui| {
        // (As high as it comes to be, whatever the window is so far.)
        let room = Rect::from_min_size(ui.max_rect().min + vec2(EDGE, EDGE), vec2(WIDTH - 2.0 * EDGE, 4000.0));
        let rows = egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down_justified(egui::Align::Min));
        let out = ui.scope_builder(rows, |ui| {
            menu::style(ui);
            // (As in egui's own menus: a row's bare till the mouse is on it.)
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.set_width(room.width());
            all(ui, &now, updater, &faces, &videos, sharing, &mut did);
        });
        high = out.response.rect.height() + 2.0 * EDGE;
    });
    place(ctx, id, high);
    let leaves = ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) || lost(id);
    if leaves {
        close(ctx, engine);
        return;
    }
    for d in did {
        if done(d, ctx, id, engine) {
            close(ctx, engine);
            return;
        }
    }
    // (Who's talking, who's come and who's gone.)
    ctx.request_repaint_after(Duration::from_millis(100));
}

/// Does it. Whether the menu's done with (what's turned on and off there, or looked at, leaves it up).
fn done(d: Did, ctx: &egui::Context, id: ViewportId, engine: &Engine) -> bool {
    match d {
        Did::Tell(cmd) => {
            tray::choose(cmd);
            return true;
        }
        Did::Show(what) => {
            // (Watched in Pyr from here on.)
            if let Wanted::See(k) = what {
                with(id, |o| o.began.retain(|b| *b != k));
            }
            want(what);
            tray::choose(CMD_OPEN);
            return true;
        }
        Did::Status(s) => {
            engine.set_status(s);
            return true;
        }
        Did::Leave => {
            engine.leave_voice();
            return true;
        }
        Did::Share(source) => {
            engine.settle_resume_offer(false, true);
            engine.start_screen(&source);
            return true;
        }
        Did::StopSharing => {
            engine.stop_screen();
            return true;
        }
        Did::Mute(on) => engine.set_mute(on),
        Did::Deafen(on) => engine.set_deafen(on),
        Did::WhichScreen => {
            engine.refresh_devices();
            with(id, |o| o.sharing = !o.sharing);
        }
        Did::Watch(session, on) => {
            let k = VideoKey { session, track: track::SCREEN };
            engine.watch(session, k.track, on);
            with(id, |o| {
                o.began.retain(|b| *b != k);
                if on {
                    o.began.push(k);
                }
            });
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }
    ctx.request_repaint();
    false
}

/// Its rows.
fn all(ui: &mut egui::Ui, now: &Now, updater: &crate::update::Updater, faces: &HashMap<String, TextureId>, videos: &HashMap<VideoKey, (TextureId, Vec2)>, sharing: bool, did: &mut Vec<Did>) {
    use crate::update::Status;
    let line = |ui: &mut egui::Ui| {
        ui.add_space(3.0);
        ui.separator();
        ui.add_space(3.0);
    };
    if menu::item(ui, |p, r, _| icons::flame(p, r), "Open Pyr").clicked() {
        did.push(Did::Tell(CMD_OPEN));
    }
    if menu::check_item(ui, icons::compact, now.compact, "Compact mode", false).clicked() {
        did.push(Did::Tell(CMD_COMPACT));
    }
    line(ui);
    if let Some(c) = &now.call {
        voice(ui, c, faces, videos, did);
        ui.add_space(5.0);
    }
    match &now.call {
        Some(c) if c.sharing => {
            if menu::danger_item(ui, icons::stop, "Stop sharing your screen").clicked() {
                did.push(Did::StopSharing);
            }
        }
        Some(c) if !c.quiet => {
            let r = menu::item(ui, icons::screen, "Share your screen");
            icons::chevron(ui.painter(), Rect::from_center_size(pos2(r.rect.right() - 18.0, r.rect.center().y), vec2(14.0, 14.0)), if r.hovered() { theme::on_ember() } else { theme::MUTED() }, if sharing { std::f32::consts::FRAC_PI_2 } else { 0.0 });
            if r.clicked() {
                did.push(Did::WhichScreen);
            }
            if sharing {
                which_screen(ui, &now.screens, did);
            }
        }
        // (There all the same, so it's known to be: it takes a call.)
        other => {
            let why = if other.is_some() { "not in the AFK channel" } else { "in a voice channel" };
            ui.add_enabled_ui(false, |ui| {
                let r = menu::item(ui, icons::screen, "Share your screen").rect;
                ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, why, theme::font(11.5), theme::MUTED());
            });
        }
    }
    if menu::check_item(ui, |p, r, c| icons::mic(p, r, c, false), now.muted, "Mute", false).clicked() {
        did.push(Did::Mute(!now.muted));
    }
    if menu::check_item(ui, |p, r, c| icons::headphones(p, r, c, false), now.deafened, "Deafen", false).clicked() {
        did.push(Did::Deafen(!now.deafened));
    }
    if let Some(c) = &now.call {
        if menu::danger_item(ui, icons::hangup, if c.private { "Hang up" } else { "Leave voice" }).clicked() {
            did.push(Did::Leave);
        }
    }
    line(ui);
    for (s, p) in [(Mine::Online, Presence::Online), (Mine::Idle, Presence::Idle), (Mine::Dnd, Presence::Dnd), (Mine::Invisible, Presence::Invisible)] {
        if menu::status(ui, p, now.status == s).clicked() {
            did.push(Did::Status(s));
        }
    }
    line(ui);
    let status = updater.status();
    match &status {
        Status::Available(m) => {
            if menu::item(ui, |p, r, c| icons::download(p, r, c, 0.0), format!("Update Pyr to {}", m.version)).clicked() {
                did.push(Did::Tell(CMD_UPDATE));
            }
        }
        Status::Downloading(..) | Status::Ready(..) => {
            let says = if let Status::Downloading(got, of) = &status { format!("Downloading the update ({}%)", got * 100 / (*of).max(1)) } else { "Installing the update…".into() };
            ui.add_enabled_ui(false, |ui| menu::item(ui, |p, r, c| icons::download(p, r, c, 0.0), says));
        }
        _ => {}
    }
    if !matches!(status, Status::Downloading(..) | Status::Ready(..)) {
        let checking = updater.checking();
        ui.add_enabled_ui(!checking, |ui| {
            if menu::item(ui, |p, r, c| icons::refresh(p, r, c, 0.0), if checking { "Checking for updates…" } else { "Check for updates" }).clicked() {
                did.push(Did::Tell(CMD_CHECK));
            }
        });
    }
    if menu::danger_item(ui, icons::leave, "Quit Pyr").clicked() {
        did.push(Did::Tell(CMD_QUIT));
    }
}

/// The PC's screens, each shared with a click, and one window, which Pyr's own window has the list of.
fn which_screen(ui: &mut egui::Ui, screens: &[ScreenSource], did: &mut Vec<Did>) {
    let left = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
        egui::Frame::new().inner_margin(egui::Margin { left: 18, ..Default::default() }).show(ui, |ui| add(ui));
    };
    for (i, s) in screens.iter().enumerate() {
        left(ui, &mut |ui| {
            let words = if screens.len() == 1 { "Your whole screen".to_string() } else { format!("Screen {}", i + 1) };
            let r = menu::item(ui, icons::monitor, words);
            let c = if r.hovered() { theme::on_ember() } else { theme::MUTED() };
            ui.painter().text(pos2(r.rect.right() - 10.0, r.rect.center().y), Align2::RIGHT_CENTER, format!("{} × {}", s.width, s.height), theme::font(11.5), c);
            if r.clicked() {
                did.push(Did::Share(s.id.clone()));
            }
        });
    }
    left(ui, &mut |ui| {
        if menu::item(ui, icons::window, "A window…").clicked() {
            did.push(Did::Show(Wanted::Share));
        }
    });
}

/// The call: where it is, and who's in it.
fn voice(ui: &mut egui::Ui, c: &Call, faces: &HashMap<String, TextureId>, videos: &HashMap<VideoKey, (TextureId, Vec2)>, did: &mut Vec<Did>) {
    egui::Frame::new().fill(theme::ELEV()).corner_radius(theme::r(8)).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, theme::r(6), theme::HOVER());
        }
        let ink = if c.fine { theme::ONLINE() } else { theme::LIVE() };
        let icon = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), vec2(19.0, 19.0));
        if c.private { icons::phone(ui.painter(), icon, ink) } else { icons::speaker(ui.painter(), icon, ink) }
        let (x, room) = (r.left() + 40.0, r.width() - 48.0);
        crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y - 8.5), Align2::LEFT_CENTER, &c.place, theme::bold_font(14.5), theme::TEXT(), Some(room));
        crate::emoji::paint_text(ui.painter(), pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, &c.under, theme::font(12.0), if c.fine { theme::MUTED() } else { ink }, Some(room));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            did.push(Did::Show(Wanted::Call));
        }
        egui::ScrollArea::vertical().max_height(PEOPLE).show(ui, |ui| {
            for p in &c.people {
                menu::own(ui, p.session, |ui| person(ui, p, faces.get(&p.uid).copied(), did));
                if p.live && p.watching && !p.me {
                    let k = VideoKey { session: p.session, track: track::SCREEN };
                    share(ui, k, videos.get(&k).copied(), did);
                }
            }
        });
    });
}

fn person(ui: &mut egui::Ui, p: &Person, face: Option<TextureId>, did: &mut Vec<Did>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), PERSON), Sense::hover());
    let y = r.center().y;
    crate::app::avatar(ui.painter(), pos2(r.left() + 19.0, y), 12.0, &p.uid, &p.name, p.talking, theme::ELEV(), face);
    let mut x = r.right() - 6.0;
    if p.live {
        let (words, ink) = if p.me { ("You", theme::MUTED()) } else if p.watching { ("Hide", theme::MUTED()) } else { ("Watch", theme::on_ember()) };
        let g = ui.painter().layout_no_wrap(words.into(), theme::bold_font(12.0), ink);
        if !p.me {
            let b = Rect::from_min_max(pos2(x - g.size().x - 18.0, y - 11.0), pos2(x, y + 11.0));
            let resp = ui.interact(b, ui.id().with("watch"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let fill = if p.watching { theme::ELEV2() } else { theme::EMBER() };
            ui.painter().rect_filled(b, theme::r(6), if resp.hovered() { theme::mix(fill, Color32::WHITE, 0.12) } else { fill });
            ui.painter().galley(b.center() - g.size() / 2.0, g, ink);
            if resp.clicked() {
                did.push(Did::Watch(p.session, !p.watching));
            }
            x = b.left() - 2.0;
        }
        x -= VoiceMark::Live.width();
        VoiceMark::Live.paint(ui.painter(), pos2(x, y));
    }
    for m in &p.marks {
        x -= m.width();
        m.paint(ui.painter(), pos2(x, y));
    }
    let left = r.left() + 40.0;
    crate::emoji::paint_text(ui.painter(), pos2(left, y), Align2::LEFT_CENTER, &p.name, theme::bold_font(13.5), if p.talking { theme::TEXT() } else { theme::BODY() }, Some((x - left - 4.0).max(30.0)));
}

/// Someone's screen, as it is now. A click opens Pyr on it.
fn share(ui: &mut egui::Ui, k: VideoKey, video: Option<(TextureId, Vec2)>, did: &mut Vec<Did>) {
    let w = ui.available_width();
    let size = fits(video.map_or(vec2(16.0, 9.0), |v| v.1), vec2(w, 190.0));
    let (r, resp) = ui.allocate_exact_size(vec2(w, size.y + 4.0), Sense::click());
    let r = Rect::from_center_size(pos2(r.center().x, r.top() + size.y / 2.0), size);
    let p = ui.painter();
    match video {
        Some((tex, _)) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.add(egui::epaint::RectShape::filled(r, theme::r(6), Color32::WHITE).with_texture(tex, uv));
        }
        None => {
            p.rect_filled(r, theme::r(6), theme::MAIN());
            p.text(r.center(), Align2::CENTER_CENTER, "Getting their screen…", theme::font(12.5), theme::MUTED());
        }
    }
    if resp.hovered() {
        p.rect_stroke(r, theme::r(6), Stroke::new(2.0f32, theme::EMBER()), egui::StrokeKind::Inside);
        let g = p.layout_no_wrap("Open in Pyr".into(), theme::bold_font(12.0), Color32::WHITE);
        let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 20.0), g.size() + vec2(18.0, 8.0));
        p.rect_filled(b, theme::r(6), Color32::from_black_alpha(200));
        p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
    }
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        did.push(Did::Show(Wanted::See(k)));
    }
}

/// As big as goes in `room`, in its own shape.
fn fits(of: Vec2, room: Vec2) -> Vec2 {
    let k = (room.x / of.x.max(1.0)).min(room.y / of.y.max(1.0));
    vec2((of.x * k).max(40.0), (of.y * k).max(24.0))
}

/// Where it goes (left, top), `size` big, for a click `at` on a screen with this much room (left, top, right, bottom): up from there and
/// to the right, or whichever way there's room, and never off it.
fn beside(at: (i32, i32), size: (i32, i32), room: [i32; 4]) -> (i32, i32) {
    let x = if at.0 + size.0 <= room[2] { at.0 } else { at.0 - size.0 };
    let y = if at.1 - size.1 >= room[1] { at.1 - size.1 } else { at.1 };
    (x.min(room[2] - size.0).max(room[0]), y.min(room[3] - size.1).max(room[1]))
}

/// The room there is on the screen a click was on: all of it but the taskbar.
fn room_at(at: (i32, i32)) -> [i32; 4] {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let RECT { left, top, right, bottom } = unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcWork
    };
    [left, top, right, bottom]
}

/// It's been laid out, `high`: it goes where that's to be; and once it's there with it on it, it's seen.
fn place(ctx: &egui::Context, id: ViewportId, high: f32) {
    let k = ctx.pixels_per_point();
    let frame = ctx.cumulative_frame_nr();
    let window = ctx.content_rect().size() * k;
    let again = with(id, |o| {
        let size = ((WIDTH * k).round() as i32, (high * k).round() as i32);
        let (x, y) = beside(o.at, size, room_at(o.at));
        let goes = [x, y, size.0, size.1];
        if o.put != Some(goes) {
            (o.goes, o.fits) = (Some(goes), None);
            return true;
        }
        if o.seen.is_some() || (window.x - size.0 as f32).abs() > 1.5 || (window.y - size.1 as f32).abs() > 1.5 {
            return o.seen.is_none();
        }
        // (Painted like this at least once.)
        if frame > *o.fits.get_or_insert(frame) {
            o.seen = Some(Instant::now());
            return true;
        }
        true
    });
    if again == Some(true) {
        tray::settle_menu();
        ctx.request_repaint();
    }
}

/// Pictures are being taken of it: it's painted, and nobody sees it (shots.rs).
fn unseen() -> bool {
    cfg!(feature = "shots") && std::env::var_os("PYR_SHOTS").is_some()
}

/// Between frames, from the icon's window procedure: the window's put where it goes, and shown. (Windows tells a window of that at once,
/// and in the middle of a frame there's nobody to hear it.)
pub fn settle() {
    let Some((id, goes, seen, front)) = kept(&OPEN).as_mut().map(|o| (o.id, o.goes.take(), o.seen.is_some(), o.front)) else { return };
    let Some(window) = eframe::others::handle(id) else {
        with(id, |o| o.goes = o.goes.or(goes));
        return;
    };
    let window = HWND(window as *mut core::ffi::c_void);
    unsafe {
        if let Some([x, y, w, h]) = goes {
            // Round corners, a shadow and a thin edge, as Windows 11 gives its own menus (10 has none of it, and it stays square).
            let round = if theme::rf(8.0) >= 2.0 { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
            let edge = theme::LINE();
            let edge = u32::from_le_bytes([edge.r(), edge.g(), edge.b(), 0]);
            let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
            let _ = DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, (&raw const edge).cast(), 4);
            let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            with(id, |o| o.put = Some([x, y, w, h]));
        }
        if seen && !front && !unseen() {
            eframe::others::seen(id);
            let _ = SetForegroundWindow(window);
            with(id, |o| o.front = true);
        }
    }
}

/// Somebody clicked somewhere else: another window's in front now.
fn lost(id: ViewportId) -> bool {
    let Some(true) = with(id, |o| o.front && o.seen.is_some_and(|t| t.elapsed() > Duration::from_millis(150))) else { return false };
    let window = eframe::others::handle(id);
    !unseen() && window.is_some_and(|w| unsafe { GetForegroundWindow() }.0 as isize != w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_by_the_icon_and_stays_on_the_screen() {
        // A screen with the taskbar at its bottom, and the icon near its right end: up, and to the left.
        let screen = [0, 0, 2560, 1392];
        assert_eq!(beside((2400, 1410), (300, 600), screen), (2100, 792));
        assert_eq!(beside((2000, 1410), (300, 600), screen), (2000, 792));
        // The taskbar at the top: down from it.
        assert_eq!(beside((2000, 20), (300, 600), [0, 48, 2560, 1440]), (2000, 48));
        // Another screen, left of the main one.
        assert_eq!(beside((-1000, 1000), (300, 600), [-1920, 0, 0, 1040]), (-1000, 400));
        // Higher than there's room for: its top's what's seen.
        assert_eq!(beside((500, 700), (300, 900), [0, 0, 1280, 720]), (500, 0));
    }

    #[test]
    fn a_share_keeps_its_shape() {
        assert_eq!(fits(vec2(1920.0, 1080.0), vec2(280.0, 190.0)), vec2(280.0, 157.5));
        // (A phone's, held upright.)
        assert_eq!(fits(vec2(1080.0, 1920.0), vec2(280.0, 192.0)), vec2(108.0, 192.0));
    }
}
