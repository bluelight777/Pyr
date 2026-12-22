//! Linux: what people draw on my screen share, on my screen itself (0.16.23; Blue, Dec 22: "Drawings
//! on the Linux desktop"), as `ink_overlay` has it on Windows.
//!
//! - On Wayland, where a monitor's shared through wlr-screencopy (Hyprland, Sway and their like,
//!   `wl_capture`): a see-through surface over that monitor, above everything on it, a game full
//!   screen too (wlr-layer-shell's top layer). No click or key is for it.
//! - On X11, where the whole screen's shared: a window over all of it that clicks pass through (the
//!   Shape extension). See-through where a compositor runs; where none does, a window that's only the
//!   lines themselves.
//!
//! It's there while something's drawn and a little after ([`LINGERS`]), then gone. Neither desktop can
//! keep it out of what's shared, as Windows does, so there the lines are in the picture too, under
//! those each viewer's Pyr draws, on the same spot.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pyr_proto::control::SessionId;

use crate::ink::{self, Ink, Look, Painter, Part};

/// How long it stays once nothing's drawn any more, blank: a desktop may take a moment to bring a new
/// one in (Hyprland fades it in), and the next line would wait for that.
const LINGERS: Duration = Duration::from_secs(10);
/// Something's thinning away: a picture this often.
const FADES: Duration = Duration::from_millis(16);

/// Where it goes.
pub enum On {
    /// The monitor of this name (its connector), on Wayland.
    Monitor(String),
    /// X11's whole screen.
    X11,
}

/// The drawings on my screen; dropping it takes them off.
pub struct InkOverlay {
    ink: Arc<Ink>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl InkOverlay {
    /// `share`: whose board is shown (my own session's).
    pub fn show(on: On, ink: Arc<Ink>, share: SessionId) -> InkOverlay {
        let stop = Arc::new(AtomicBool::new(false));
        let (i, s) = (ink.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("pyr-ink".into())
            .spawn(move || {
                let r = match &on {
                    On::Monitor(name) => run(|| wayland::Surface::open(name), &i, share, &s),
                    On::X11 => run(x11::Window::open, &i, share, &s),
                };
                if let Err(e) = r {
                    tracing::warn!("what people draw can't show on the screen: {e}");
                }
            })
            .ok();
        InkOverlay { ink, stop, thread }
    }
}

impl Drop for InkOverlay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.ink.ring();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Something over the screen to show pictures of the lines on.
trait Over {
    /// Its size in the screen's own pixels, once it's up (None: not yet).
    fn size(&mut self) -> Result<Option<(i32, i32)>, String>;
    /// Whether it can take another picture now (waiting up to `wait_ms` for the desktop's word).
    fn ready(&mut self, wait_ms: i32) -> Result<bool, String>;
    /// `px` (BGRA, premultiplied) at `at`, and nothing anywhere else.
    fn picture(&mut self, at: Part, px: &[u8]) -> Result<(), String>;
    /// It's gone (the monitor unplugged, say): another's needed.
    fn gone(&self) -> bool;
    /// Every so often while it's up.
    fn keep(&mut self) -> Result<(), String>;
}

/// The thread's work, whatever it's shown on: `open` puts one over the screen.
fn run<O: Over>(open: impl Fn() -> Result<O, String>, ink: &Ink, share: SessionId, stop: &AtomicBool) -> Result<(), String> {
    let mut over: Option<O> = None;
    let mut painter = Painter::default();
    // A picture that's not shown yet; since when there's been nothing to show; and when it was last
    // kept on top.
    let (mut waiting, mut blank, mut kept) = (false, Instant::now(), Instant::now());
    while !stop.load(Ordering::Relaxed) {
        let seen = ink.changes();
        if ink.board.lock().any(share) {
            blank = Instant::now();
        } else if over.is_none() || (!waiting && blank.elapsed() > LINGERS) {
            over = None;
            painter = Painter::default();
            ink.wait(seen, Duration::from_secs(1));
            continue;
        }
        let o = match &mut over {
            Some(o) => o,
            None => over.insert(open()?),
        };
        let size = o.size()?;
        if o.gone() {
            // (Its screen went, or changed: another in a moment, if it's back.)
            over = None;
            painter = Painter::default();
            ink.wait(seen, Duration::from_millis(500));
            continue;
        }
        let Some((w, h)) = size else { continue };
        let (look, fading) = painter.look(&ink.board, share, Instant::now(), w, h);
        waiting |= look == Look::New;
        if waiting {
            if !o.ready(4)? {
                continue;
            }
            o.picture(painter.at, &painter.px)?;
            waiting = false;
        }
        if kept.elapsed() > Duration::from_millis(500) {
            o.keep()?;
            kept = Instant::now();
        }
        ink.wait(seen, if fading { FADES } else { Duration::from_millis(200) });
    }
    Ok(())
}

mod wayland {
    use std::os::fd::{AsFd, FromRawFd, OwnedFd};
    use std::time::{Duration, Instant};

    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_buffer, wl_callback, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_surface};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
    use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1};
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1};

    use super::{Part, ink};

    /// What the desktop's told of a monitor.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Out {
        name: String,
        /// Its pixels, as it scans them out (a turned monitor's too), and how it's turned.
        mode: (i32, i32),
        transform: Option<wl_output::Transform>,
        scale: i32,
    }

    #[derive(Default)]
    struct State {
        outs: Vec<Out>,
        /// The surface's size, in the desktop's units, once it's said.
        size: Option<(i32, i32)>,
        closed: bool,
        free: [bool; 2],
        /// The last picture's been shown: time for another.
        shown: bool,
    }

    /// Two pictures as big as the monitor in memory shared with the desktop (only what's painted
    /// takes any), one shown while the other's painted.
    struct Pictures {
        size: (i32, i32),
        pool: wl_shm_pool::WlShmPool,
        buffers: [wl_buffer::WlBuffer; 2],
        map: memmap2::MmapMut,
        /// What's painted in each.
        at: [Part; 2],
    }

    impl Drop for Pictures {
        fn drop(&mut self) {
            for b in &self.buffers {
                b.destroy();
            }
            self.pool.destroy();
        }
    }

    pub struct Surface {
        queue: EventQueue<State>,
        state: State,
        shm: wl_shm::WlShm,
        surface: wl_surface::WlSurface,
        layer: ZwlrLayerSurfaceV1,
        viewport: Option<WpViewport>,
        out: usize,
        /// What the pictures were made for: the surface's size, and the monitor as it was.
        made_for: Option<((i32, i32), Out)>,
        pictures: Option<Pictures>,
        on_screen: Part,
        last: Instant,
    }

    /// How big a picture of the monitor is, in pixels, and how the desktop's to take it: its scale,
    /// and how it's turned. `size`: the surface's, in the desktop's units.
    fn picture_size(size: (i32, i32), out: &Out, viewport: bool) -> ((i32, i32), i32, wl_output::Transform) {
        // (As it's scanned out, turned as the monitor is: what's shared is copied that way, and lines
        // are kept by where they are on that. The desktop fits it to the surface.)
        if viewport && out.mode.0 > 0 && out.mode.1 > 0 {
            return (out.mode, 1, out.transform.unwrap_or(wl_output::Transform::Normal));
        }
        let s = out.scale.max(1);
        ((size.0 * s, size.1 * s), s, wl_output::Transform::Normal)
    }

    impl Surface {
        /// Over the monitor `name` (as `wl_capture` names them).
        pub fn open(name: &str) -> Result<Surface, String> {
            let gone = |e: &dyn std::fmt::Display| format!("the Wayland compositor: {e}");
            let conn = Connection::connect_to_env().map_err(|e| gone(&e))?;
            let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| gone(&e))?;
            let qh = queue.handle();
            let shell: ZwlrLayerShellV1 = globals.bind(&qh, 1..=4, ()).map_err(|_| "this desktop lets nothing be put over the screen (no wlr-layer-shell)".to_string())?;
            let compositor: wl_compositor::WlCompositor = globals.bind(&qh, 4..=6, ()).map_err(|e| gone(&e))?;
            let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).map_err(|e| gone(&e))?;
            let viewporter: Option<WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
            let mut state = State::default();
            let mut outputs = Vec::new();
            for g in globals.contents().clone_list().iter().filter(|g| g.interface == "wl_output") {
                outputs.push(globals.registry().bind::<wl_output::WlOutput, usize, State>(g.name, g.version.min(4), &qh, outputs.len()));
                state.outs.push(Out { scale: 1, ..Out::default() });
            }
            queue.roundtrip(&mut state).map_err(|e| gone(&e))?;
            queue.roundtrip(&mut state).map_err(|e| gone(&e))?;
            let named = |(i, o): (usize, &Out)| if o.name.is_empty() { format!("Monitor {}", i + 1) } else { o.name.clone() };
            let out = state.outs.iter().enumerate().position(|o| named(o) == name).ok_or_else(|| format!("the monitor shared isn't there ({name})"))?;
            let surface = compositor.create_surface(&qh, ());
            let layer = shell.get_layer_surface(&surface, Some(&outputs[out]), Layer::Overlay, "pyr-drawings".into(), &qh, ());
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            layer.set_size(0, 0);
            // (Over the desktop's bars too, and moving nothing out of its way.)
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            let nothing = compositor.create_region(&qh, ());
            surface.set_input_region(Some(&nothing));
            nothing.destroy();
            let viewport = viewporter.map(|v| v.get_viewport(&surface, &qh, ()));
            surface.commit();
            conn.flush().map_err(|e| gone(&e))?;
            Ok(Surface { queue, state, shm, surface, layer, viewport, out, made_for: None, pictures: None, on_screen: (0, 0, 0, 0), last: Instant::now() })
        }

        /// Two pictures of this size.
        fn make(&mut self, size: (i32, i32)) -> Result<Pictures, String> {
            let (w, h) = size;
            let one = w as usize * h as usize * 4;
            // SAFETY: memfd_create with a valid name; the descriptor's checked, then owned.
            let fd = unsafe { libc::memfd_create(c"pyr-drawings".as_ptr(), libc::MFD_CLOEXEC) };
            if fd < 0 {
                return Err(format!("no shared memory: {}", std::io::Error::last_os_error()));
            }
            // SAFETY: a new descriptor of our own.
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            let file = std::fs::File::from(fd.try_clone().map_err(|e| e.to_string())?);
            file.set_len(one as u64 * 2).map_err(|e| e.to_string())?;
            // SAFETY: our own memory; the desktop only reads it.
            let map = unsafe { memmap2::MmapMut::map_mut(&file) }.map_err(|e| e.to_string())?;
            let qh = self.queue.handle();
            let pool = self.shm.create_pool(fd.as_fd(), one as i32 * 2, &qh, ());
            let buffers = [0, 1].map(|i| pool.create_buffer(i as i32 * one as i32, w, h, w * 4, wl_shm::Format::Argb8888, &qh, i));
            self.state.free = [true; 2];
            Ok(Pictures { size, pool, buffers, map, at: [(0, 0, 0, 0); 2] })
        }
    }

    impl super::Over for Surface {
        fn size(&mut self) -> Result<Option<(i32, i32)>, String> {
            let wait = if self.state.size.is_none() { 50 } else { 0 };
            crate::wl::pump(&mut self.queue, &mut self.state, wait)?;
            let Some(size) = self.state.size.filter(|_| !self.state.closed) else { return Ok(None) };
            let out = self.state.outs[self.out].clone();
            if self.made_for.as_ref() != Some(&(size, out.clone())) {
                let (px, scale, transform) = picture_size(size, &out, self.viewport.is_some());
                if self.pictures.as_ref().is_none_or(|p| p.size != px) {
                    self.pictures = None;
                    self.pictures = Some(self.make(px)?);
                }
                self.surface.set_buffer_scale(scale);
                self.surface.set_buffer_transform(transform);
                if let Some(v) = &self.viewport {
                    v.set_destination(size.0, size.1);
                }
                self.on_screen = (0, 0, px.0, px.1);
                self.made_for = Some((size, out));
                self.state.shown = true;
            }
            Ok(self.pictures.as_ref().map(|p| p.size))
        }

        fn ready(&mut self, wait_ms: i32) -> Result<bool, String> {
            // (A monitor that's off shows nothing, and doesn't say when it would have.)
            let yes = |s: &Surface| s.state.free.contains(&true) && (s.state.shown || s.last.elapsed() > Duration::from_millis(100));
            if !yes(self) {
                crate::wl::pump(&mut self.queue, &mut self.state, wait_ms)?;
            }
            Ok(yes(self) && !self.state.closed)
        }

        fn picture(&mut self, at: Part, px: &[u8]) -> Result<(), String> {
            let (Some(p), Some(i)) = (&mut self.pictures, self.state.free.iter().position(|f| *f)) else { return Ok(()) };
            let (w, h) = p.size;
            let (stride, one) = (w as usize * 4, w as usize * h as usize * 4);
            let map = &mut p.map[i * one..(i + 1) * one];
            // (What this one had goes, then what's drawn now.)
            let had = p.at[i];
            for y in had.1..had.3 {
                map[y as usize * stride..][had.0 as usize * 4..had.2 as usize * 4].fill(0);
            }
            ink::put(px, at, map, (0, 0, w, h), stride);
            p.at[i] = at;
            let changed = ink::both(self.on_screen, at);
            self.on_screen = at;
            self.surface.attach(Some(&p.buffers[i]), 0, 0);
            self.surface.damage_buffer(changed.0, changed.1, changed.2 - changed.0, changed.3 - changed.1);
            self.surface.frame(&self.queue.handle(), ());
            self.surface.commit();
            self.state.free[i] = false;
            self.state.shown = false;
            self.last = Instant::now();
            crate::wl::pump(&mut self.queue, &mut self.state, 0)
        }

        fn gone(&self) -> bool {
            self.state.closed
        }

        fn keep(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    impl Drop for Surface {
        fn drop(&mut self) {
            self.pictures = None;
            if let Some(v) = &self.viewport {
                v.destroy();
            }
            self.layer.destroy();
            self.surface.destroy();
            let _ = self.queue.flush();
        }
    }

    impl Dispatch<wl_output::WlOutput, usize> for State {
        fn event(state: &mut Self, _: &wl_output::WlOutput, event: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
            let Some(o) = state.outs.get_mut(*i) else { return };
            match event {
                wl_output::Event::Name { name } => o.name = name,
                wl_output::Event::Mode { flags: WEnum::Value(flags), width, height, .. } if flags.contains(wl_output::Mode::Current) => o.mode = (width, height),
                wl_output::Event::Geometry { transform: WEnum::Value(t), .. } => o.transform = Some(t),
                wl_output::Event::Scale { factor } => o.scale = factor,
                _ => {}
            }
        }
    }

    impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
        fn event(state: &mut Self, layer: &ZwlrLayerSurfaceV1, event: zwlr_layer_surface_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            match event {
                zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                    layer.ack_configure(serial);
                    if width > 0 && height > 0 {
                        state.size = Some((width as i32, height as i32));
                    }
                }
                zwlr_layer_surface_v1::Event::Closed => state.closed = true,
                _ => {}
            }
        }
    }

    impl Dispatch<wl_buffer::WlBuffer, usize> for State {
        fn event(state: &mut Self, _: &wl_buffer::WlBuffer, event: wl_buffer::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
            if matches!(event, wl_buffer::Event::Release) {
                state.free[*i] = true;
            }
        }
    }

    impl Dispatch<wl_callback::WlCallback, ()> for State {
        fn event(state: &mut Self, _: &wl_callback::WlCallback, event: wl_callback::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            if matches!(event, wl_callback::Event::Done { .. }) {
                state.shown = true;
            }
        }
    }

    macro_rules! says_nothing {
        ($($t:ty: $d:ty),*) => {$(
            impl Dispatch<$t, $d> for State {
                fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &$d, _: &Connection, _: &QueueHandle<Self>) {}
            }
        )*};
    }
    says_nothing!(wl_registry::WlRegistry: GlobalListContents, wl_compositor::WlCompositor: (), wl_surface::WlSurface: (), wl_region::WlRegion: (), wl_shm::WlShm: (), wl_shm_pool::WlShmPool: (), WpViewporter: (), WpViewport: (), ZwlrLayerShellV1: ());

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A picture's pixels are the monitor's own, however the desktop scales or turns it: what's
        /// shared is copied so, and a line has to land on the same spot.
        #[test]
        fn a_picture_has_the_monitors_own_pixels() {
            use wl_output::Transform::{_90, Normal};
            let out = |mode, transform, scale| Out { name: "DP-1".into(), mode, transform: Some(transform), scale };
            assert_eq!(picture_size((1920, 1080), &out((1920, 1080), Normal, 1), true), ((1920, 1080), 1, Normal));
            // (A 4K one at 1.6667: the desktop says a scale of 2, and 2304x1296 of its units.)
            assert_eq!(picture_size((2304, 1296), &out((3840, 2160), Normal, 2), true), ((3840, 2160), 1, Normal));
            // On its side: 1080 units across and 1920 down.
            assert_eq!(picture_size((1080, 1920), &out((1920, 1080), _90, 1), true), ((1920, 1080), 1, _90));
            // A desktop that can't fit it for us: its units, times its whole scale.
            assert_eq!(picture_size((2304, 1296), &out((3840, 2160), Normal, 2), false), ((4608, 2592), 2, Normal));
            assert_eq!(picture_size((800, 600), &out((0, 0), Normal, 0), true), ((800, 600), 1, Normal));
        }
    }
}

mod x11 {
    use x11rb::connection::{Connection as _, RequestConnection as _};
    use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
    use x11rb::protocol::xproto::*;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::{Part, ink};

    pub struct Window {
        c: RustConnection,
        win: u32,
        gc: u32,
        size: (u16, u16),
        /// None: see-through (a compositor's running). Else it's only the lines' own pixels, and this
        /// is what's painted behind them.
        solid: Option<u32>,
        on_screen: Part,
    }

    /// A visual of plain 8-bit colours, `depth` bits a pixel (32: with its own alpha).
    fn visual(screen: &Screen, depth: u8) -> Option<u32> {
        let mut of = screen.allowed_depths.iter().filter(|d| d.depth == depth).flat_map(|d| &d.visuals);
        of.find(|v| v.class == VisualClass::TRUE_COLOR && (v.red_mask, v.green_mask, v.blue_mask) == (0xff_0000, 0xff00, 0xff)).map(|v| v.visual_id)
    }

    /// The pixels of a picture at `at` that show without see-through (half there or more), as rows of
    /// them.
    fn rows(px: &[u8], at: Part) -> Vec<Rectangle> {
        let w = (at.2 - at.0).max(0) as usize;
        let mut out = Vec::new();
        if w == 0 {
            return out;
        }
        for (y, row) in px.chunks_exact(w * 4).enumerate() {
            let there = |x: usize| row[x * 4 + 3] >= 128;
            let mut x = 0;
            while x < w {
                if !there(x) {
                    x += 1;
                    continue;
                }
                let from = x;
                while x < w && there(x) {
                    x += 1;
                }
                out.push(Rectangle { x: (at.0 as usize + from) as i16, y: (at.1 as usize + y) as i16, width: (x - from) as u16, height: 1 });
            }
        }
        out
    }

    /// The colours without see-through: each pixel's own, whole.
    fn whole_colours(px: &[u8]) -> Vec<u8> {
        let mut out = px.to_vec();
        for p in out.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = (*c as u32 * 255 / a).min(255) as u8;
                }
            }
        }
        out
    }

    impl Window {
        /// Over X11's whole screen.
        pub fn open() -> Result<Window, String> {
            Window::make().map_err(|e| format!("X11: {e}"))
        }

        fn make() -> Result<Window, Box<dyn std::error::Error>> {
            let (c, n) = x11rb::connect(None)?;
            let screen = c.setup().roots[n].clone();
            // (Without an input shape it would take every click.)
            let v = c.shape_query_version()?.reply()?;
            if (v.major_version, v.minor_version) < (1, 1) {
                return Err("its Shape extension is too old to let clicks through".into());
            }
            if c.setup().image_byte_order != ImageOrder::LSB_FIRST {
                return Err("its pixels are the other way round".into());
            }
            let atom = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> { Ok(c.intern_atom(false, name)?.reply()?.atom) };
            let compositor = atom(format!("_NET_WM_CM_S{n}").as_bytes())?;
            let composited = c.get_selection_owner(compositor)?.reply()?.owner != x11rb::NONE;
            let see_through = composited.then(|| visual(&screen, 32)).flatten();
            let (depth, visual) = match see_through {
                Some(v) => (32, v),
                None => (24, visual(&screen, 24).ok_or("no plain colours on this screen")?),
            };
            let (w, h) = (screen.width_in_pixels, screen.height_in_pixels);
            let (win, gc, map) = (c.generate_id()?, c.generate_id()?, c.generate_id()?);
            c.create_colormap(ColormapAlloc::NONE, map, screen.root, visual)?;
            let look = CreateWindowAux::new().override_redirect(1).background_pixel(0).border_pixel(0).colormap(map);
            c.create_window(depth, win, screen.root, 0, 0, w, h, 0, WindowClass::INPUT_OUTPUT, visual, &look)?.check()?;
            c.create_gc(gc, win, &CreateGCAux::new())?;
            c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[])?.check()?;
            c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"Drawings on your screen")?;
            c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"pyr-drawings\0pyr\0")?;
            c.change_property32(PropMode::REPLACE, win, atom(b"_NET_WM_WINDOW_TYPE")?, AtomEnum::ATOM, &[atom(b"_NET_WM_WINDOW_TYPE_NOTIFICATION")?])?;
            // (A compositor may step aside for something over the whole screen: not for this.)
            c.change_property32(PropMode::REPLACE, win, atom(b"_NET_WM_BYPASS_COMPOSITOR")?, AtomEnum::CARDINAL, &[2])?;
            let solid = if see_through.is_none() {
                let behind = c.generate_id()?;
                c.create_pixmap(24, behind, win, w, h)?.check()?;
                c.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, win, 0, 0, &[])?;
                Some(behind)
            } else {
                None
            };
            c.map_window(win)?;
            c.flush()?;
            tracing::info!(see_through = solid.is_none(), "the drawings over X11's screen, {w}x{h}");
            Ok(Window { c, win, gc, size: (w, h), solid, on_screen: (0, 0, 0, 0) })
        }

        /// `px` on `to` at `at`, in as many pieces as the server takes.
        fn put(&self, to: u32, depth: u8, at: Part, px: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
            let row = (at.2 - at.0).max(0) as usize * 4;
            if row == 0 {
                return Ok(());
            }
            let most = (self.c.maximum_request_bytes().saturating_sub(64) / row).max(1);
            for (i, piece) in px.chunks(row * most).enumerate() {
                self.c.put_image(ImageFormat::Z_PIXMAP, to, self.gc, (row / 4) as u16, (piece.len() / row) as u16, at.0 as i16, (at.1 as usize + i * most) as i16, 0, depth, piece)?;
            }
            Ok(())
        }

        fn draw(&mut self, at: Part, px: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
            let changed = ink::both(self.on_screen, at);
            self.on_screen = at;
            let Some(behind) = self.solid else {
                // The old lines' place and the new ones', in one piece: nothing's seen half done.
                let w = (changed.2 - changed.0) as usize;
                let mut both = vec![0u8; w * (changed.3 - changed.1) as usize * 4];
                ink::put(px, at, &mut both, changed, w * 4);
                self.put(self.win, 32, changed, &both)?;
                self.c.flush()?;
                return Ok(());
            };
            // Its colours behind the lines, then the window cut to them: what that uncovers the server
            // paints from behind, now and whenever another window's been over it.
            self.put(behind, 24, at, &whole_colours(px))?;
            self.c.change_window_attributes(self.win, &ChangeWindowAttributesAux::new().background_pixmap(behind))?;
            let rows = rows(px, at);
            let most = (self.c.maximum_request_bytes().saturating_sub(64) / 8).max(1);
            let mut pieces = rows.chunks(most);
            self.c.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, self.win, 0, 0, pieces.next().unwrap_or(&[]))?;
            for more in pieces {
                self.c.shape_rectangles(SO::UNION, SK::BOUNDING, ClipOrdering::UNSORTED, self.win, 0, 0, more)?;
            }
            if at.2 > at.0 && at.3 > at.1 {
                self.c.clear_area(false, self.win, at.0 as i16, at.1 as i16, (at.2 - at.0) as u16, (at.3 - at.1) as u16)?;
            }
            self.c.flush()?;
            Ok(())
        }
    }

    impl super::Over for Window {
        fn size(&mut self) -> Result<Option<(i32, i32)>, String> {
            Ok(Some((self.size.0 as i32, self.size.1 as i32)))
        }

        fn ready(&mut self, _: i32) -> Result<bool, String> {
            Ok(true)
        }

        fn picture(&mut self, at: Part, px: &[u8]) -> Result<(), String> {
            self.draw(at, px).map_err(|e| format!("X11: {e}"))
        }

        fn gone(&self) -> bool {
            false
        }

        /// On top of whatever's come up since; and what the server's said heard.
        fn keep(&mut self) -> Result<(), String> {
            let up = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            self.c.configure_window(self.win, &up).map_err(|e| format!("X11: {e}"))?;
            while let Some(e) = self.c.poll_for_event().map_err(|e| format!("X11: {e}"))? {
                if let x11rb::protocol::Event::Error(e) = e {
                    tracing::debug!("the drawings over X11's screen: {e:?}");
                }
            }
            self.c.flush().map_err(|e| format!("X11: {e}"))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Without a compositor the window's only the lines' own pixels, each its own whole colour.
        #[test]
        fn without_see_through_its_the_lines_alone() {
            // Two rows of four: faint, half, whole, none; none, whole, whole, whole.
            let px = [[1, 2, 3, 20], [10, 60, 100, 128], [5, 6, 7, 255], [0; 4], [0; 4], [9, 9, 9, 255], [9, 9, 9, 255], [9, 9, 9, 255]].concat();
            let r: Vec<_> = rows(&px, (100, 50, 104, 52)).iter().map(|r| (r.x, r.y, r.width, r.height)).collect();
            assert_eq!(r, [(101, 50, 2, 1), (101, 51, 3, 1)]);
            let c = whole_colours(&px);
            assert_eq!(c[4..7], [19, 119, 199]);
            assert_eq!(c[8..11], [5, 6, 7]);
            assert!(rows(&[], (0, 0, 0, 0)).is_empty());
        }
    }
}
