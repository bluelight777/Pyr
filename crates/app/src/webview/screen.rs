//! A screen of its own for one program: as small a Wayland compositor as there can be.
//!
//! On today's Linux desktops a program draws its window into memory it shares with the compositor (Hyprland,
//! GNOME, KDE...), which puts it on the screen and tells it of the mouse. This does just that for one program, on
//! a screen that's nowhere but here: its first window fills the screen, and what's on it is handed over as
//! pictures. Any window after that is never shown, only told of. The program finds it through a socket it's
//! given (`WAYLAND_SOCKET`), so nothing else can get to it, nor it to the desktop.

use std::collections::HashMap;
use std::fs::File;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wayland_protocols::wp::cursor_shape::v1::server::wp_cursor_shape_device_v1::{self, Shape, WpCursorShapeDeviceV1};
use wayland_protocols::wp::cursor_shape::v1::server::wp_cursor_shape_manager_v1::{self, WpCursorShapeManagerV1};
use wayland_protocols::xdg::decoration::zv1::server::zxdg_decoration_manager_v1::{self, ZxdgDecorationManagerV1};
use wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::{self, Mode, ZxdgToplevelDecorationV1};
use wayland_protocols::xdg::shell::server::xdg_popup::{self, XdgPopup};
use wayland_protocols::xdg::shell::server::xdg_positioner::{self, XdgPositioner};
use wayland_protocols::xdg::shell::server::xdg_surface::{self, XdgSurface};
use wayland_protocols::xdg::shell::server::xdg_toplevel::{self, XdgToplevel};
use wayland_protocols::xdg::shell::server::xdg_wm_base::{self, XdgWmBase};
use wayland_server::backend::{ClientData, ClientId, DisconnectReason, ObjectId};
use wayland_server::protocol::wl_buffer::{self, WlBuffer};
use wayland_server::protocol::wl_callback::{self, WlCallback};
use wayland_server::protocol::wl_compositor::{self, WlCompositor};
use wayland_server::protocol::wl_data_device::{self, WlDataDevice};
use wayland_server::protocol::wl_data_device_manager::{self, WlDataDeviceManager};
use wayland_server::protocol::wl_data_source::{self, WlDataSource};
use wayland_server::protocol::wl_keyboard::{KeymapFormat, KeyState, WlKeyboard};
use wayland_server::protocol::wl_output::{self, WlOutput};
use wayland_server::protocol::wl_pointer::{self, Axis, AxisSource, ButtonState, WlPointer};
use wayland_server::protocol::wl_region::{self, WlRegion};
use wayland_server::protocol::wl_seat::{self, Capability, WlSeat};
use wayland_server::protocol::wl_shm::{self, Format, WlShm};
use wayland_server::protocol::wl_shm_pool::{self, WlShmPool};
use wayland_server::protocol::wl_subcompositor::{self, WlSubcompositor};
use wayland_server::protocol::wl_subsurface::{self, WlSubsurface};
use wayland_server::protocol::wl_surface::{self, WlSurface};
use wayland_server::{Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, Resource};

use super::keys::{PLACES, Place};

/// As often as the screen's drawn, at most: a program draws its next picture once it hears its last one was.
const EACH: Duration = Duration::from_micros(16_400);
/// No side of a picture is longer than this.
const LONGEST: i32 = 8192;

/// What came of it.
#[derive(Debug, PartialEq)]
pub enum Seen {
    /// What's on the screen now: red, green, blue and opacity for each pixel.
    Picture(u32, u32, Arc<Vec<u8>>),
    Cursor(Cursor),
    /// It opened another window, which isn't shown.
    Another,
    /// It ended, or let go of its screen.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    /// There's none.
    Hidden,
    /// By its name (one drawn by the program itself is only an arrow here).
    Named(Shape),
}

/// What the mouse does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Move,
    Down,
    Up,
    /// The right button.
    Right(bool),
    Leave,
}

pub struct Screen {
    display: Display<State>,
    state: State,
}

struct State {
    size: (i32, i32),
    began: Instant,
    serial: u32,
    /// What it draws on, by their ids.
    surfaces: HashMap<ObjectId, Surface>,
    window: Option<Window>,
    /// Its windows after the first: told of, and closed.
    others: Vec<XdgToplevel>,
    pointers: Vec<WlPointer>,
    /// The pointer's on its window.
    on: bool,
    /// It has a keyboard too (an app does; YouTube's page is steered by Pyr).
    typed: bool,
    keyboards: Vec<WlKeyboard>,
    /// The keyboard's its window's now.
    writes: bool,
    /// A key that writes something else than on an English keyboard: where it is, and what (`keymap`).
    odd: Option<(u8, char)>,
    /// Told once what it drew is on the screen.
    waiting: Vec<WlCallback>,
    /// Memory of pictures gone by, the latest first, for the next ones. (Asked for anew sixty times a second, eight
    /// megabytes at a time, it cost more than the pictures did.)
    spare: Vec<Arc<Vec<u8>>>,
    drawn: Instant,
    changed: bool,
    watched: bool,
    seen: Vec<Seen>,
    gone: Arc<AtomicBool>,
}

struct Window {
    surface: WlSurface,
    shell: XdgSurface,
    top: XdgToplevel,
    /// It's been told its size.
    told: bool,
    /// It asked to fill the screen. (It does anyway; but then it draws itself without its edges.)
    full: bool,
}

#[derive(Default)]
struct Surface {
    /// What it's given, till it says that's all of it (`commit`).
    next: Option<Option<WlBuffer>>,
    next_waiting: Vec<WlCallback>,
    picture: Option<Picture>,
    /// Those over it, from the lowest, and where it is on the one it's over itself.
    over: Vec<ObjectId>,
    at: (i32, i32),
}

struct Picture {
    w: usize,
    h: usize,
    pixels: Arc<Vec<u8>>,
    whole: bool,
}

/// Memory it shares. (Read as a file, never mapped: a program that cuts it short would take Pyr down with it.)
struct Pool(File);

struct Buffer {
    pool: Arc<Pool>,
    at: i32,
    w: i32,
    h: i32,
    row: i32,
    format: Format,
}

impl Buffer {
    /// What's in it, in memory of `spare`'s where there's some that nobody holds any more.
    fn read(&self, spare: &mut Vec<Arc<Vec<u8>>>) -> Option<Picture> {
        if self.at < 0 || !(1..=LONGEST).contains(&self.w) || !(1..=LONGEST).contains(&self.h) || self.row < self.w * 4 || self.row > LONGEST * 8 {
            return None;
        }
        let (w, h, row) = (self.w as usize, self.h as usize, self.row as usize);
        let mut kept = spare.iter().position(|p| p.len() == w * h * 4 && Arc::strong_count(p) == 1).map_or_else(|| Arc::new(vec![0; w * h * 4]), |i| spare.remove(i));
        let pixels = Arc::get_mut(&mut kept)?;
        if row == w * 4 {
            self.pool.0.read_exact_at(pixels, self.at as u64).ok()?;
        } else {
            for (y, to) in pixels.chunks_exact_mut(w * 4).enumerate() {
                self.pool.0.read_exact_at(to, self.at as u64 + (y * row) as u64).ok()?;
            }
        }
        // (Blue, green, red to red, green, blue. A browser's picture could be seen through, and hardly ever is: that's
        // looked at on the way.)
        let solid = if self.format == Format::Xrgb8888 { 0xff00_0000 } else { 0 };
        let mut all = u32::MAX;
        for p in pixels.as_chunks_mut::<4>().0 {
            let v = u32::from_le_bytes(*p) | solid;
            all &= v;
            *p = ((v & 0xff00_ff00) | (v >> 16 & 0xff) | (v & 0xff) << 16).to_le_bytes();
        }
        Some(Picture { w, h, pixels: kept, whole: all >> 24 == 0xff })
    }
}

struct Alone(Arc<AtomicBool>);

impl ClientData for Alone {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {
        self.0.store(true, Ordering::Release);
    }
}

impl Screen {
    /// The screen, and the program's end of the socket. (`typed`: with a keyboard.)
    pub fn new(w: u32, h: u32, typed: bool) -> std::io::Result<(Self, UnixStream)> {
        let display: Display<State> = Display::new().map_err(std::io::Error::other)?;
        let mut d = display.handle();
        d.create_global::<State, WlCompositor, ()>(4, ());
        d.create_global::<State, WlSubcompositor, ()>(1, ());
        d.create_global::<State, WlShm, ()>(1, ());
        d.create_global::<State, WlOutput, ()>(3, ());
        d.create_global::<State, WlSeat, ()>(5, ());
        d.create_global::<State, XdgWmBase, ()>(3, ());
        d.create_global::<State, ZxdgDecorationManagerV1, ()>(1, ());
        d.create_global::<State, WpCursorShapeManagerV1, ()>(1, ());
        d.create_global::<State, WlDataDeviceManager, ()>(3, ());
        let (ours, its) = UnixStream::pair()?;
        let gone = Arc::new(AtomicBool::new(false));
        d.insert_client(ours, Arc::new(Alone(gone.clone())))?;
        let state = State {
            size: (w as i32, h as i32),
            began: Instant::now(),
            serial: 0,
            surfaces: HashMap::new(),
            window: None,
            others: Vec::new(),
            pointers: Vec::new(),
            on: false,
            typed,
            keyboards: Vec::new(),
            writes: false,
            odd: None,
            waiting: Vec::new(),
            spare: Vec::new(),
            drawn: Instant::now(),
            changed: false,
            watched: true,
            seen: Vec::new(),
            gone,
        };
        Ok((Self { display, state }, its))
    }

    /// Does what the program asks, till something comes of it, `wake` can be read (it says whether), or `most` has
    /// passed.
    pub fn step(&mut self, wake: RawFd, most: Duration) -> std::io::Result<(Vec<Seen>, bool)> {
        self.display.flush_clients()?;
        let next = if self.state.watched && !self.state.waiting.is_empty() { EACH.saturating_sub(self.state.drawn.elapsed()).min(most) } else { most };
        let here = self.display.backend().poll_fd().as_raw_fd();
        let mut both = [here, wake].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        // SAFETY: two of ours, open for as long as this takes. (Rounded up, or it'd come round again and again.)
        unsafe { libc::poll(both.as_mut_ptr(), 2, next.as_micros().div_ceil(1000) as i32) };
        self.display.dispatch_clients(&mut self.state)?;
        let s = &mut self.state;
        if std::mem::take(&mut s.changed) && s.watched {
            if let Some((w, h, pixels)) = s.look() {
                s.seen.push(Seen::Picture(w, h, pixels));
            }
        }
        if s.watched && !s.waiting.is_empty() && s.drawn.elapsed() >= EACH {
            s.drawn = Instant::now();
            let now = s.now();
            s.waiting.drain(..).for_each(|c| c.done(now));
        }
        if s.gone.load(Ordering::Acquire) {
            s.seen.push(Seen::Gone);
        }
        self.display.flush_clients()?;
        Ok((std::mem::take(&mut self.state.seen), both[1].revents != 0))
    }

    /// Another size.
    pub fn size(&mut self, w: u32, h: u32) {
        self.state.size = (w as i32, h as i32);
        self.state.tell_size();
    }

    /// Whether anyone's looking: the program needn't draw for nobody.
    pub fn watched(&mut self, on: bool) {
        self.state.watched = on;
        self.state.changed |= on;
    }

    pub fn hand(&mut self, what: Hand, x: f64, y: f64) {
        self.state.hand(what, x, y);
    }

    /// The wheel, in notches: across to the right, and down.
    pub fn wheel(&mut self, across: f64, down: f64, x: f64, y: f64) {
        self.state.hand(Hand::Move, x, y);
        let now = self.state.now();
        for p in self.state.pointers.iter().filter(|p| p.is_alive()) {
            p.axis_source(AxisSource::Wheel);
            for (by, axis) in [(down, Axis::VerticalScroll), (across, Axis::HorizontalScroll)] {
                if by != 0.0 {
                    // (A notch is this much, everywhere.)
                    p.axis_discrete(axis, by.signum() as i32 * by.abs().ceil() as i32);
                    p.axis(now, axis, by * 15.0);
                }
            }
            p.frame();
        }
    }

    /// A key pressed or let go of: where it is, what it writes there (an English keyboard's own sign, or another's), and
    /// what's held with it (Alt 1, Ctrl 2, Shift 8).
    pub fn key(&mut self, at: &'static Place, writes: Option<char>, down: bool, with: u32) {
        self.state.key(at, writes, down, with);
    }

    /// Closes the windows it opened after its first.
    pub fn close_others(&mut self) {
        self.state.others.drain(..).for_each(|t| t.close());
    }
}

impl State {
    fn now(&self) -> u32 {
        self.began.elapsed().as_millis() as u32
    }

    fn next(&mut self) -> u32 {
        self.serial += 1;
        self.serial
    }

    fn tell_size(&mut self) {
        let serial = self.next();
        let (w, h) = self.size;
        if let Some(win) = &mut self.window {
            win.told = true;
            let how = [xdg_toplevel::State::Activated, if win.full { xdg_toplevel::State::Fullscreen } else { xdg_toplevel::State::Maximized }];
            let states = how.iter().flat_map(|s| (*s as u32).to_ne_bytes()).collect();
            win.top.configure(w, h, states);
            win.shell.configure(serial);
        }
    }

    fn hand(&mut self, what: Hand, x: f64, y: f64) {
        let Some(surface) = self.window.as_ref().map(|w| w.surface.clone()) else { return };
        let (now, enters) = (self.now(), !self.on && what != Hand::Leave);
        let (a, b) = (self.next(), self.next());
        for p in self.pointers.iter().filter(|p| p.is_alive()) {
            if enters {
                p.enter(a, &surface, x, y);
            }
            match what {
                Hand::Move if enters => {}
                Hand::Move => p.motion(now, x, y),
                Hand::Down => p.button(b, now, 0x110, ButtonState::Pressed),
                Hand::Up => p.button(b, now, 0x110, ButtonState::Released),
                Hand::Right(down) => p.button(b, now, 0x111, if down { ButtonState::Pressed } else { ButtonState::Released }),
                Hand::Leave if self.on => p.leave(a, &surface),
                Hand::Leave => {}
            }
            p.frame();
        }
        self.on = what != Hand::Leave;
    }

    fn key(&mut self, at: &'static Place, writes: Option<char>, down: bool, with: u32) {
        let Some(surface) = self.window.as_ref().map(|w| w.surface.clone()) else { return };
        let own = if with & 8 != 0 { at.shifted } else { at.plain };
        let odd = writes.filter(|c| down && *c != own && at.plain != '\0').map(|c| (at.linux, c));
        let (now, enters) = (self.now(), !std::mem::replace(&mut self.writes, true));
        // (And once it writes its own again, with Caps Lock off say, it's to be told that: it went on writing the capital.)
        let back = down && odd.is_none() && self.odd.is_some_and(|o| o.0 == at.linux);
        let anew = back || down && odd.is_some() && odd != self.odd;
        if anew {
            self.odd = odd;
        }
        let (a, b, c) = (self.next(), self.next(), self.next());
        self.keyboards.retain(WlKeyboard::is_alive);
        for k in &self.keyboards {
            if anew {
                tell_keymap(k, self.odd);
            }
            if enters {
                k.enter(a, &surface, Vec::new());
            }
            // (As the map below has them: Shift the first, Ctrl the third, Alt the fourth.)
            k.modifiers(b, (with >> 3 & 1) | (with >> 1 & 1) << 2 | (with & 1) << 3, 0, 0, 0);
            k.key(c, now, u32::from(at.linux), if down { KeyState::Pressed } else { KeyState::Released });
        }
    }

    /// What's on the screen.
    fn look(&self) -> Option<(u32, u32, Arc<Vec<u8>>)> {
        let id = self.window.as_ref()?.surface.id();
        let own = self.surfaces.get(&id)?;
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let mut all = Vec::new();
        self.over(&id, (0, 0), &mut all);
        // (One picture as big as the screen, as it is mostly: that's it.)
        if let [(only, (0, 0))] = all.as_slice() {
            if only.whole && (only.w, only.h) == (w, h) {
                return Some((w as u32, h as u32, only.pixels.clone()));
            }
        }
        // (Not yet the size it's to have: it's on its way.)
        all.first().filter(|(p, _)| (p.w, p.h) == (w, h) || !own.over.is_empty())?;
        let mut out = [0u8, 0, 0, 255].repeat(w * h);
        for (p, (x, y)) in all {
            lay(&mut out, w, h, p, x, y);
        }
        Some((w as u32, h as u32, Arc::new(out)))
    }

    /// The pictures of one and all that's over it, from the lowest, and where they are.
    fn over<'a>(&'a self, id: &ObjectId, at: (i32, i32), all: &mut Vec<(&'a Picture, (i32, i32))>) {
        let Some(s) = self.surfaces.get(id) else { return };
        all.extend(s.picture.as_ref().map(|p| (p, at)));
        for o in &s.over {
            let to = self.surfaces.get(o).map_or((0, 0), |s| s.at);
            self.over(o, (at.0 + to.0, at.1 + to.1), all);
        }
    }

    fn commit(&mut self, surface: &WlSurface) {
        let id = surface.id();
        let Some(s) = self.surfaces.get_mut(&id) else { return };
        self.waiting.append(&mut s.next_waiting);
        match s.next.take() {
            Some(Some(b)) => {
                // (It's copied, so it can have it back at once. One that comes while nobody's looking too: it may be the
                // last for long, and there's no more than one.)
                if let Some(new) = b.data::<Buffer>().and_then(|b| b.read(&mut self.spare)) {
                    if let Some(old) = s.picture.replace(new) {
                        keep(&mut self.spare, old.pixels);
                    }
                }
                b.release();
                self.changed = true;
            }
            Some(None) => (s.picture, self.changed) = (None, true),
            None => {}
        }
        if self.window.as_ref().is_some_and(|w| w.surface == *surface && !w.told) {
            self.tell_size();
        }
    }
}

/// Keeps a picture's memory for the next ones, and no more than four: of another size than it is now, they go.
fn keep(spare: &mut Vec<Arc<Vec<u8>>>, old: Arc<Vec<u8>>) {
    spare.insert(0, old);
    spare.truncate(4);
}

/// Lays a picture on another that's `w` by `h`, at `x` and `y`. (Its colors are already as strong as it's opaque.)
fn lay(out: &mut [u8], w: usize, h: usize, p: &Picture, x: i32, y: i32) {
    for row in 0..p.h {
        let to = y + row as i32;
        if !(0..h as i32).contains(&to) {
            continue;
        }
        let (from, start) = ((-x).max(0) as usize, x.max(0) as usize);
        let n = p.w.saturating_sub(from).min(w.saturating_sub(start));
        // (All of it off to one side.)
        if n == 0 {
            return;
        }
        let (a, b) = ((row * p.w + from) * 4, (to as usize * w + start) * 4);
        let (src, dst) = (&p.pixels[a..a + n * 4], &mut out[b..b + n * 4]);
        if p.whole {
            dst.copy_from_slice(src);
        } else {
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                let left = 255 - u32::from(s[3]);
                for i in 0..3 {
                    d[i] = (u32::from(s[i]) + (u32::from(d[i]) * left + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}

/// What a program can find here, and makes nothing more of than that it's there.
macro_rules! there {
    ($($what:ty),*) => { $(
        impl GlobalDispatch<$what, ()> for State {
            fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<$what>, _: &(), init: &mut DataInit<'_, Self>) {
                init.init(new, ());
            }
        }
    )* };
}
there!(WlCompositor, WlSubcompositor, WlDataDeviceManager, XdgWmBase, ZxdgDecorationManagerV1, WpCursorShapeManagerV1);

impl GlobalDispatch<WlShm, ()> for State {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, new: New<WlShm>, _: &(), init: &mut DataInit<'_, Self>) {
        let shm = init.init(new, ());
        shm.format(Format::Argb8888);
        shm.format(Format::Xrgb8888);
    }
}

impl GlobalDispatch<WlOutput, ()> for State {
    fn bind(s: &mut Self, _: &DisplayHandle, _: &Client, new: New<WlOutput>, _: &(), init: &mut DataInit<'_, Self>) {
        let o = init.init(new, ());
        let (w, h) = s.size;
        o.geometry(0, 0, w / 4, h / 4, wl_output::Subpixel::None, "Pyr".into(), "Pyr".into(), wl_output::Transform::Normal);
        o.mode(wl_output::Mode::Current | wl_output::Mode::Preferred, w, h, 60_000);
        if o.version() >= 2 {
            o.scale(1);
            o.done();
        }
    }
}

impl GlobalDispatch<WlSeat, ()> for State {
    fn bind(s: &mut Self, _: &DisplayHandle, _: &Client, new: New<WlSeat>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(new, ()).capabilities(if s.typed { Capability::Pointer | Capability::Keyboard } else { Capability::Pointer });
    }
}

/// The keyboard's map, as every Linux desktop writes one (XKB): an English one, and `odd`, a key that writes something
/// else just now. So a program's told what was written, whatever keyboard it was written on, and where the key is.
fn keymap(odd: Option<(u8, char)>) -> String {
    use std::fmt::Write;
    let (mut codes, mut signs) = (String::new(), String::new());
    for p in PLACES {
        let n = p.linux;
        let _ = write!(codes, "<K{n}> = {}; ", n + 8);
        let _ = match (p.plain, odd.filter(|o| o.0 == n)) {
            ('\0', _) => {
                let name = match p.name {
                    "Backspace" => "BackSpace",
                    "Enter" => "Return",
                    "Control" => "Control_L",
                    "Shift" => "Shift_L",
                    "Alt" => "Alt_L",
                    "PageUp" => "Prior",
                    "PageDown" => "Next",
                    other => other.strip_prefix("Arrow").unwrap_or(other),
                };
                write!(signs, "key <K{n}> {{ [ {name} ] }}; ")
            }
            (_, Some((_, c))) => write!(signs, "key <K{n}> {{ type= \"TWO_LEVEL\", [ U{0:04X}, U{0:04X} ] }}; ", c as u32),
            (a, None) => write!(signs, "key <K{n}> {{ type= \"TWO_LEVEL\", [ U{:04X}, U{:04X} ] }}; ", a as u32, p.shifted as u32),
        };
    }
    format!(
        "xkb_keymap {{\nxkb_keycodes \"pyr\" {{ minimum = 8; maximum = 255; {codes}}};\n\
         xkb_types \"pyr\" {{ type \"ONE_LEVEL\" {{ modifiers= none; level_name[Level1]= \"Any\"; }}; \
         type \"TWO_LEVEL\" {{ modifiers= Shift; map[Shift]= Level2; level_name[Level1]= \"Base\"; level_name[Level2]= \"Shift\"; }}; }};\n\
         xkb_compatibility \"pyr\" {{ interpret Any+AnyOf(all) {{ action= SetMods(modifiers=modMapMods,clearLocks); }}; }};\n\
         xkb_symbols \"pyr\" {{ name[Group1]= \"English\"; {signs}\n\
         modifier_map Shift {{ <K42> }}; modifier_map Control {{ <K29> }}; modifier_map Mod1 {{ <K56> }}; }};\n}};\n"
    )
}

/// Hands a program the keyboard's map, in memory it can read.
fn tell_keymap(k: &WlKeyboard, odd: Option<(u8, char)>) {
    let mut map = keymap(odd).into_bytes();
    map.push(0);
    // SAFETY: a new file in memory alone, ours till it's let go of here (the program has it by then).
    let file = unsafe {
        let fd = libc::memfd_create(c"pyr-keymap".as_ptr(), libc::MFD_CLOEXEC);
        if fd < 0 {
            return;
        }
        <File as std::os::fd::FromRawFd>::from_raw_fd(fd)
    };
    if file.write_all_at(&map, 0).is_ok() {
        k.keymap(KeymapFormat::XkbV1, std::os::fd::AsFd::as_fd(&file), map.len() as u32);
    }
}

type Init<'a, 'b> = &'a mut DataInit<'b, State>;

impl Dispatch<WlCompositor, ()> for State {
    fn request(s: &mut Self, _: &Client, _: &WlCompositor, r: wl_compositor::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            wl_compositor::Request::CreateSurface { id } => {
                let surface = init.init(id, ());
                s.surfaces.insert(surface.id(), Surface::default());
            }
            wl_compositor::Request::CreateRegion { id } => _ = init.init(id, ()),
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for State {
    fn request(s: &mut Self, _: &Client, surface: &WlSurface, r: wl_surface::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            wl_surface::Request::Attach { buffer, .. } => {
                if let Some(it) = s.surfaces.get_mut(&surface.id()) {
                    it.next = Some(buffer);
                }
            }
            wl_surface::Request::Frame { callback } => {
                let c = init.init(callback, ());
                if let Some(it) = s.surfaces.get_mut(&surface.id()) {
                    it.next_waiting.push(c);
                }
            }
            wl_surface::Request::Commit => s.commit(surface),
            _ => {}
        }
    }

    fn destroyed(s: &mut Self, _: ClientId, surface: &WlSurface, _: &()) {
        let id = surface.id();
        s.surfaces.remove(&id);
        s.surfaces.values_mut().for_each(|o| o.over.retain(|x| *x != id));
        if s.window.as_ref().is_some_and(|w| w.surface == *surface) {
            s.window = None;
            s.on = false;
        }
        s.changed = true;
    }
}

impl Dispatch<WlSubcompositor, ()> for State {
    fn request(s: &mut Self, _: &Client, _: &WlSubcompositor, r: wl_subcompositor::Request, _: &(), _: &DisplayHandle, init: Init) {
        if let wl_subcompositor::Request::GetSubsurface { id, surface, parent } = r {
            init.init(id, (surface.id(), parent.id()));
            // (Never over itself, however roundabout, nor over two at once: it'd have no end.)
            if s.surfaces.values().any(|x| x.over.contains(&surface.id())) {
                return;
            }
            let (mut up, mut n) = (Some(parent.id()), 0);
            while let Some(u) = up.filter(|_| n < 32) {
                if u == surface.id() {
                    return;
                }
                up = s.surfaces.iter().find(|(_, x)| x.over.contains(&u)).map(|(k, _)| k.clone());
                n += 1;
            }
            if n < 32 {
                if let Some(p) = s.surfaces.get_mut(&parent.id()) {
                    p.over.push(surface.id());
                }
            }
        }
    }
}

impl Dispatch<WlSubsurface, (ObjectId, ObjectId)> for State {
    fn request(s: &mut Self, _: &Client, _: &WlSubsurface, r: wl_subsurface::Request, (me, under): &(ObjectId, ObjectId), _: &DisplayHandle, _: Init) {
        let above = matches!(r, wl_subsurface::Request::PlaceAbove { .. });
        match r {
            wl_subsurface::Request::SetPosition { x, y } => {
                if let Some(it) = s.surfaces.get_mut(me) {
                    it.at = (x.clamp(-LONGEST, LONGEST), y.clamp(-LONGEST, LONGEST));
                }
            }
            wl_subsurface::Request::PlaceAbove { sibling } | wl_subsurface::Request::PlaceBelow { sibling } => {
                if let Some(p) = s.surfaces.get_mut(under) {
                    p.over.retain(|x| x != me);
                    let i = p.over.iter().position(|x| *x == sibling.id()).map_or(if above { p.over.len() } else { 0 }, |i| i + usize::from(above));
                    p.over.insert(i, me.clone());
                }
            }
            _ => {}
        }
        s.changed = true;
    }

    fn destroyed(s: &mut Self, _: ClientId, _: &WlSubsurface, (me, under): &(ObjectId, ObjectId)) {
        if let Some(p) = s.surfaces.get_mut(under) {
            p.over.retain(|x| x != me);
        }
        s.changed = true;
    }
}

impl Dispatch<WlShm, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &WlShm, r: wl_shm::Request, _: &(), _: &DisplayHandle, init: Init) {
        if let wl_shm::Request::CreatePool { id, fd, .. } = r {
            init.init(id, Arc::new(Pool(File::from(fd))));
        }
    }
}

impl Dispatch<WlShmPool, Arc<Pool>> for State {
    fn request(_: &mut Self, _: &Client, _: &WlShmPool, r: wl_shm_pool::Request, pool: &Arc<Pool>, _: &DisplayHandle, init: Init) {
        if let wl_shm_pool::Request::CreateBuffer { id, offset, width, height, stride, format } = r {
            let format = format.into_result().unwrap_or(Format::Argb8888);
            init.init(id, Buffer { pool: pool.clone(), at: offset, w: width, h: height, row: stride, format });
        }
    }
}

impl Dispatch<XdgWmBase, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &XdgWmBase, r: xdg_wm_base::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            xdg_wm_base::Request::GetXdgSurface { id, surface } => _ = init.init(id, surface),
            xdg_wm_base::Request::CreatePositioner { id } => _ = init.init(id, ()),
            _ => {}
        }
    }
}

impl Dispatch<XdgSurface, WlSurface> for State {
    fn request(s: &mut Self, _: &Client, shell: &XdgSurface, r: xdg_surface::Request, surface: &WlSurface, _: &DisplayHandle, init: Init) {
        match r {
            xdg_surface::Request::GetToplevel { id } => {
                let top = init.init(id, ());
                if s.window.is_none() {
                    s.window = Some(Window { surface: surface.clone(), shell: shell.clone(), top, told: false, full: false });
                } else {
                    s.others.push(top);
                    s.seen.push(Seen::Another);
                }
            }
            // (A menu, or a word on what's under the pointer: not shown.)
            xdg_surface::Request::GetPopup { id, .. } => init.init(id, ()).popup_done(),
            _ => {}
        }
    }
}

impl Dispatch<XdgToplevel, ()> for State {
    fn request(s: &mut Self, _: &Client, top: &XdgToplevel, r: xdg_toplevel::Request, _: &(), _: &DisplayHandle, _: Init) {
        let Some(w) = s.window.as_mut().filter(|w| w.top == *top) else { return };
        match r {
            xdg_toplevel::Request::SetFullscreen { .. } => w.full = true,
            xdg_toplevel::Request::UnsetFullscreen => w.full = false,
            xdg_toplevel::Request::SetMaximized | xdg_toplevel::Request::UnsetMaximized => {}
            _ => return,
        }
        // (Whatever it asks to be, its size is the screen's; but it's to be told.)
        if w.told {
            s.tell_size();
        }
    }

    fn destroyed(s: &mut Self, _: ClientId, top: &XdgToplevel, _: &()) {
        s.others.retain(|o| o != top);
    }
}

impl Dispatch<ZxdgDecorationManagerV1, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &ZxdgDecorationManagerV1, r: zxdg_decoration_manager_v1::Request, _: &(), _: &DisplayHandle, init: Init) {
        if let zxdg_decoration_manager_v1::Request::GetToplevelDecoration { id, .. } = r {
            // (Its edges are the screen's to draw, which has none.)
            init.init(id, ()).configure(Mode::ServerSide);
        }
    }
}

impl Dispatch<ZxdgToplevelDecorationV1, ()> for State {
    fn request(_: &mut Self, _: &Client, d: &ZxdgToplevelDecorationV1, r: zxdg_toplevel_decoration_v1::Request, _: &(), _: &DisplayHandle, _: Init) {
        if matches!(r, zxdg_toplevel_decoration_v1::Request::SetMode { .. } | zxdg_toplevel_decoration_v1::Request::UnsetMode) {
            d.configure(Mode::ServerSide);
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn request(s: &mut Self, _: &Client, _: &WlSeat, r: wl_seat::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            wl_seat::Request::GetPointer { id } => {
                s.pointers.retain(WlPointer::is_alive);
                s.pointers.push(init.init(id, ()));
                s.on = false;
            }
            wl_seat::Request::GetKeyboard { id } => {
                let k = init.init(id, ());
                tell_keymap(&k, s.odd);
                if k.version() >= 4 {
                    // (A key that's held says so itself: it isn't pressed over and over from here.)
                    k.repeat_info(30, 450);
                }
                s.keyboards.push(k);
                s.writes = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &WlKeyboard, _: wayland_server::protocol::wl_keyboard::Request, _: &(), _: &DisplayHandle, _: Init) {}
}

impl Dispatch<WlPointer, ()> for State {
    fn request(s: &mut Self, _: &Client, _: &WlPointer, r: wl_pointer::Request, _: &(), _: &DisplayHandle, _: Init) {
        if let wl_pointer::Request::SetCursor { surface, .. } = r {
            s.seen.push(Seen::Cursor(if surface.is_some() { Cursor::Named(Shape::Default) } else { Cursor::Hidden }));
        }
    }
}

/// Something dragged out of its window, a link say: there's nowhere for it to go, so it's over as soon as it's begun.
/// (A browser takes it that there's this wherever there's a mouse: without it, one fell over.)
impl Dispatch<WlDataDeviceManager, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &WlDataDeviceManager, r: wl_data_device_manager::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            wl_data_device_manager::Request::CreateDataSource { id } => _ = init.init(id, ()),
            wl_data_device_manager::Request::GetDataDevice { id, .. } => _ = init.init(id, ()),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &WlDataDevice, r: wl_data_device::Request, _: &(), _: &DisplayHandle, _: Init) {
        if let wl_data_device::Request::StartDrag { source: Some(what), .. } = r {
            what.cancelled();
        }
    }
}

impl Dispatch<WpCursorShapeManagerV1, ()> for State {
    fn request(_: &mut Self, _: &Client, _: &WpCursorShapeManagerV1, r: wp_cursor_shape_manager_v1::Request, _: &(), _: &DisplayHandle, init: Init) {
        match r {
            wp_cursor_shape_manager_v1::Request::GetPointer { cursor_shape_device, .. } => _ = init.init(cursor_shape_device, ()),
            wp_cursor_shape_manager_v1::Request::GetTabletToolV2 { cursor_shape_device, .. } => _ = init.init(cursor_shape_device, ()),
            _ => {}
        }
    }
}

impl Dispatch<WpCursorShapeDeviceV1, ()> for State {
    fn request(s: &mut Self, _: &Client, _: &WpCursorShapeDeviceV1, r: wp_cursor_shape_device_v1::Request, _: &(), _: &DisplayHandle, _: Init) {
        if let wp_cursor_shape_device_v1::Request::SetShape { shape, .. } = r {
            s.seen.push(Seen::Cursor(Cursor::Named(shape.into_result().unwrap_or(Shape::Default))));
        }
    }
}

/// What it may say of these makes no difference here.
macro_rules! unheard {
    ($($what:ty, $request:ty, $data:ty);* $(;)?) => { $(
        impl Dispatch<$what, $data> for State {
            fn request(_: &mut Self, _: &Client, _: &$what, _: $request, _: &$data, _: &DisplayHandle, _: Init) {}
        }
    )* };
}
unheard!(
    WlBuffer, wl_buffer::Request, Buffer;
    WlCallback, wl_callback::Request, ();
    WlDataSource, wl_data_source::Request, ();
    WlOutput, wl_output::Request, ();
    WlRegion, wl_region::Request, ();
    XdgPopup, xdg_popup::Request, ();
    XdgPositioner, xdg_positioner::Request, ();
);

#[cfg(test)]
mod tests {
    use super::{Cursor, EACH, Hand, Picture, Screen, Seen, Shape, keep, lay};
    use std::fs::File;
    use std::io::Write;
    use std::os::fd::{AsFd, AsRawFd, FromRawFd};
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    use wayland_client::protocol::{wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_source, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
    use wayland_protocols::wp::cursor_shape::v1::client::{wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1};
    use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

    /// A program with windows, as simple as they come: what it's heard.
    #[derive(Default)]
    struct Program {
        heard: Vec<String>,
        size: (i32, i32),
    }

    type Q = QueueHandle<Program>;

    impl Dispatch<wl_registry::WlRegistry, ()> for Program {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &(), _: &Connection, _: &Q) {}
    }
    impl Dispatch<xdg_surface::XdgSurface, ()> for Program {
        fn event(p: &mut Self, s: &xdg_surface::XdgSurface, e: xdg_surface::Event, _: &(), _: &Connection, _: &Q) {
            if let xdg_surface::Event::Configure { serial } = e {
                s.ack_configure(serial);
                p.heard.push(format!("{}x{}", p.size.0, p.size.1));
            }
        }
    }
    impl Dispatch<xdg_toplevel::XdgToplevel, ()> for Program {
        fn event(p: &mut Self, _: &xdg_toplevel::XdgToplevel, e: xdg_toplevel::Event, _: &(), _: &Connection, _: &Q) {
            match e {
                xdg_toplevel::Event::Configure { width, height, .. } => p.size = (width, height),
                xdg_toplevel::Event::Close => p.heard.push("close".into()),
                _ => {}
            }
        }
    }
    impl Dispatch<wl_pointer::WlPointer, ()> for Program {
        fn event(p: &mut Self, _: &wl_pointer::WlPointer, e: wl_pointer::Event, _: &(), _: &Connection, _: &Q) {
            match e {
                wl_pointer::Event::Enter { surface_x, surface_y, .. } => p.heard.push(format!("in {surface_x},{surface_y}")),
                wl_pointer::Event::Motion { surface_x, surface_y, .. } => p.heard.push(format!("at {surface_x},{surface_y}")),
                wl_pointer::Event::Button { button, state, .. } => p.heard.push(format!("{button} {}", if state == WEnum::Value(wl_pointer::ButtonState::Pressed) { "down" } else { "up" })),
                wl_pointer::Event::Leave { .. } => p.heard.push("out".into()),
                _ => {}
            }
        }
    }
    impl Dispatch<wl_callback::WlCallback, ()> for Program {
        fn event(p: &mut Self, _: &wl_callback::WlCallback, _: wl_callback::Event, _: &(), _: &Connection, _: &Q) {
            p.heard.push("shown".into());
        }
    }
    impl Dispatch<wl_buffer::WlBuffer, ()> for Program {
        fn event(p: &mut Self, _: &wl_buffer::WlBuffer, _: wl_buffer::Event, _: &(), _: &Connection, _: &Q) {
            p.heard.push("back".into());
        }
    }
    impl Dispatch<wl_data_source::WlDataSource, ()> for Program {
        fn event(p: &mut Self, _: &wl_data_source::WlDataSource, e: wl_data_source::Event, _: &(), _: &Connection, _: &Q) {
            if let wl_data_source::Event::Cancelled = e {
                p.heard.push("nowhere to go".into());
            }
        }
    }
    delegate_noop!(Program: ignore wl_data_device_manager::WlDataDeviceManager);
    delegate_noop!(Program: ignore wl_data_device::WlDataDevice);
    delegate_noop!(Program: ignore wl_compositor::WlCompositor);
    delegate_noop!(Program: ignore wl_subcompositor::WlSubcompositor);
    delegate_noop!(Program: ignore wl_subsurface::WlSubsurface);
    delegate_noop!(Program: ignore wl_surface::WlSurface);
    delegate_noop!(Program: ignore wl_shm::WlShm);
    delegate_noop!(Program: ignore wl_shm_pool::WlShmPool);
    delegate_noop!(Program: ignore wl_seat::WlSeat);
    delegate_noop!(Program: ignore xdg_wm_base::XdgWmBase);
    delegate_noop!(Program: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
    delegate_noop!(Program: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);

    /// Memory to share, with these pixels in it (as Wayland has them: 0xAARRGGBB).
    fn memory(pixels: &[u32]) -> File {
        // SAFETY: a new file that's only in memory, and nobody else's.
        let mut f = unsafe { File::from_raw_fd(libc::memfd_create(c"pyr-test".as_ptr(), libc::MFD_CLOEXEC)) };
        f.write_all(&pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap();
        f
    }

    struct Pen {
        q: Q,
        shm: wl_shm::WlShm,
    }

    impl Pen {
        fn buffer(&self, f: &File, w: i32, h: i32, row: i32, format: wl_shm::Format) -> wl_buffer::WlBuffer {
            self.shm.create_pool(f.as_fd(), row * h, &self.q, ()).create_buffer(0, w, h, row, format, &self.q, ())
        }

        fn draw(&self, on: &wl_surface::WlSurface, b: &wl_buffer::WlBuffer) {
            on.attach(Some(b), 0, 0);
            on.damage(0, 0, 9999, 9999);
            on.commit();
        }
    }

    /// The program's side, on a thread of its own: it does each step once it's told to go on.
    fn program(its: UnixStream, go: &mpsc::Receiver<()>, say: &mpsc::Sender<Vec<String>>) {
        let c = Connection::from_socket(its).unwrap();
        let mut events: EventQueue<Program> = c.new_event_queue();
        let (q, mut p) = (events.handle(), Program::default());
        let reg = c.display().get_registry(&q, ());
        // (What's offered is the first thing said, numbered from one in the order it's made.)
        let compositor: wl_compositor::WlCompositor = reg.bind(1, 4, &q, ());
        let sub: wl_subcompositor::WlSubcompositor = reg.bind(2, 1, &q, ());
        let shm: wl_shm::WlShm = reg.bind(3, 1, &q, ());
        let seat: wl_seat::WlSeat = reg.bind(5, 5, &q, ());
        let shell: xdg_wm_base::XdgWmBase = reg.bind(6, 3, &q, ());
        let shapes: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1 = reg.bind(8, 1, &q, ());
        let pen = Pen { q: q.clone(), shm };
        let next = |events: &mut EventQueue<Program>, p: &mut Program| {
            events.roundtrip(p).unwrap();
            // (Once more, a little later: it's told that it was shown in its own time.)
            std::thread::sleep(EACH * 2);
            events.roundtrip(p).unwrap();
            say.send(std::mem::take(&mut p.heard)).unwrap();
            go.recv().unwrap();
            events.roundtrip(p).unwrap();
        };

        let main = compositor.create_surface(&q, ());
        let xdg = shell.get_xdg_surface(&main, &q, ());
        let _top = xdg.get_toplevel(&q, ());
        main.commit();
        next(&mut events, &mut p); // 1: it's told its size

        let red = pen.buffer(&memory(&[0xffc8_1e28; 6 * 4]), 6, 4, 24, wl_shm::Format::Argb8888);
        main.frame(&q, ());
        pen.draw(&main, &red);
        next(&mut events, &mut p); // 2: it's seen

        // Half see-through white on part of it, its rows further apart than they're long.
        let over = compositor.create_surface(&q, ());
        let place = sub.get_subsurface(&over, &main, &q, ());
        place.set_position(4, 1);
        place.set_desync();
        let white = pen.buffer(&memory(&[0x8080_8080, 0x8080_8080, 0, 0x8080_8080, 0x8080_8080, 0]), 2, 2, 12, wl_shm::Format::Argb8888);
        pen.draw(&over, &white);
        next(&mut events, &mut p); // 3: something over it

        let mouse = seat.get_pointer(&q, ());
        let shape = shapes.get_pointer(&mouse, &q, ());
        next(&mut events, &mut p); // 4: the mouse
        shape.set_shape(1, wp_cursor_shape_device_v1::Shape::Pointer);
        next(&mut events, &mut p); // 5: its cursor

        // Another window, with a menu's worth of trouble: only told of.
        let two = compositor.create_surface(&q, ());
        let _top2 = shell.get_xdg_surface(&two, &q, ()).get_toplevel(&q, ());
        two.commit();
        next(&mut events, &mut p); // 6: another

        // Memory that's cut short under it, and pictures that can't be.
        place.destroy();
        over.destroy();
        let short = memory(&[0xff00_ff00; 6 * 4]);
        let green = pen.buffer(&short, 6, 4, 24, wl_shm::Format::Xrgb8888);
        short.set_len(8).unwrap();
        pen.draw(&main, &green);
        for (w, h, row) in [(6, 4, 20), (0, 4, 24), (6, -4, 24), (i32::MAX, 1, i32::MAX), (6, i32::MAX, 24)] {
            let pool = pen.shm.create_pool(memory(&[0; 24]).as_fd(), 96, &q, ());
            pen.draw(&main, &pool.create_buffer(0, w, h, row, wl_shm::Format::Xrgb8888, &q, ()));
        }
        next(&mut events, &mut p); // 7: still there
        let blue = pen.buffer(&memory(&[0x0014_28dc; 6 * 4]), 6, 4, 24, wl_shm::Format::Xrgb8888);
        pen.draw(&main, &blue);
        next(&mut events, &mut p); // 8: and drawn again

        // Something dragged off, a link say.
        let drags: wl_data_device_manager::WlDataDeviceManager = reg.bind(9, 3, &q, ());
        let link = drags.create_data_source(&q, ());
        link.offer("text/uri-list".into());
        drags.get_data_device(&seat, &q, ()).start_drag(Some(&link), &main, None, 1);
        next(&mut events, &mut p); // 9: it goes nowhere
        let gold = pen.buffer(&memory(&[0x00dc_a028; 6 * 4]), 6, 4, 24, wl_shm::Format::Xrgb8888);
        pen.draw(&main, &gold);
        next(&mut events, &mut p); // 10: drawn while nobody's looking
        assert!(main.is_alive());
    }

    /// A program's window is seen, with what's over it; it's told its size, that it was seen, and what the mouse does;
    /// another window of its is only told of; and whatever's wrong with what it draws, there's just no picture of it.
    #[test]
    fn a_programs_window_is_seen_and_told_of_the_mouse() {
        let (mut screen, its) = Screen::new(6, 4, false).unwrap();
        let (go_to, go) = mpsc::channel();
        let (say, said) = mpsc::channel();
        let its = std::thread::spawn(move || program(its, &go, &say));
        let (quiet, _keep) = std::io::pipe().unwrap();
        let mut seen = Vec::new();
        let mut until_said = |screen: &mut Screen| {
            let t = Instant::now();
            loop {
                seen.extend(screen.step(quiet.as_raw_fd(), Duration::from_millis(5)).unwrap().0);
                if let Ok(s) = said.try_recv() {
                    return (s, std::mem::take(&mut seen));
                }
                assert!(t.elapsed() < Duration::from_secs(10));
            }
        };
        let picture = |seen: &[Seen]| match seen.iter().rfind(|s| matches!(s, Seen::Picture(..))) {
            Some(Seen::Picture(w, h, p)) => Some((*w, *h, p.as_chunks::<4>().0.to_vec())),
            _ => None,
        };
        let (red, half) = ([200, 30, 40, 255], [228, 143, 148, 255]);

        assert_eq!(until_said(&mut screen), (vec!["6x4".to_string()], vec![]));
        go_to.send(()).unwrap();
        let (heard, got) = until_said(&mut screen);
        assert_eq!(picture(&got), Some((6, 4, vec![red; 24])));
        assert_eq!((heard, got.len()), (vec!["back".into(), "shown".into()], 1));
        go_to.send(()).unwrap();
        let (_, got) = until_said(&mut screen);
        let mut both = vec![red; 24];
        [10, 11, 16, 17].iter().for_each(|i| both[*i] = half);
        assert_eq!(picture(&got), Some((6, 4, both)));

        go_to.send(()).unwrap();
        until_said(&mut screen);
        for (what, x, y) in [(Hand::Move, 1.0, 2.0), (Hand::Move, 3.5, 2.0), (Hand::Down, 3.5, 2.0), (Hand::Up, 3.5, 2.0), (Hand::Leave, 0.0, 0.0), (Hand::Leave, 0.0, 0.0), (Hand::Down, 5.0, 3.0)] {
            screen.hand(what, x, y);
        }
        go_to.send(()).unwrap();
        let (heard, got) = until_said(&mut screen);
        assert_eq!(heard, ["in 1,2", "at 3.5,2", "272 down", "272 up", "out", "in 5,3", "272 down"]);
        assert_eq!(got, [Seen::Cursor(Cursor::Named(Shape::Pointer))]);

        go_to.send(()).unwrap();
        assert_eq!(until_said(&mut screen), (vec![], vec![Seen::Another]));
        screen.close_others();
        screen.size(12, 8);
        go_to.send(()).unwrap();
        let (heard, got) = until_said(&mut screen);
        assert!(heard.contains(&"close".into()) && heard.contains(&"12x8".into()), "{heard:?}");
        assert_eq!(picture(&got), None);
        screen.size(6, 4);
        go_to.send(()).unwrap();
        assert_eq!(picture(&until_said(&mut screen).1), Some((6, 4, vec![[20, 40, 220, 255]; 24])));

        go_to.send(()).unwrap();
        assert!(until_said(&mut screen).0.contains(&"nowhere to go".into()));
        // Nobody's looking: nothing's handed over. Once somebody is, they see what it is by then.
        screen.watched(false);
        go_to.send(()).unwrap();
        assert_eq!(picture(&until_said(&mut screen).1), None);
        screen.watched(true);
        let now = screen.step(quiet.as_raw_fd(), Duration::from_millis(5)).unwrap().0;
        assert_eq!(picture(&now), Some((6, 4, vec![[220, 160, 40, 255]; 24])));
        // And it's gone.
        go_to.send(()).unwrap();
        let t = Instant::now();
        while screen.step(quiet.as_raw_fd(), Duration::from_millis(5)).unwrap().0 != [Seen::Gone] {
            assert!(t.elapsed() < Duration::from_secs(10));
        }
        its.join().unwrap();
    }
    /// Of pictures of another size than they're now, none stay to be in the way: the latest is always there for the next.
    #[test]
    fn a_pictures_memory_goes_to_the_next() {
        let (mut spare, of) = (Vec::new(), |n: usize| Arc::new(vec![0u8; n]));
        for n in [8, 8, 8, 8, 8, 16, 32] {
            keep(&mut spare, of(n));
            assert_eq!(spare[0].len(), n);
        }
        assert_eq!(spare.iter().map(|p| p.len()).collect::<Vec<_>>(), [32, 16, 8, 8]);
    }

    /// A picture that's all off to one side leaves the rest as it is.
    #[test]
    fn a_picture_off_the_screen_isnt_on_it() {
        let p = Picture { w: 2, h: 2, pixels: Arc::new(vec![255; 16]), whole: true };
        let mut out = vec![7u8; 6 * 4 * 4];
        for (x, y) in [(6, 3), (7, 2), (4000, 3), (-2, 3), (-3, 2), (-4000, 2), (0, 4), (0, -2), (i32::MIN / 4, i32::MAX / 4)] {
            lay(&mut out, 6, 4, &p, x, y);
        }
        assert!(out.iter().all(|v| *v == 7));
        lay(&mut out, 6, 4, &p, 5, 3);
        assert_eq!(out.iter().filter(|v| **v == 255).count(), 4);
    }
}
