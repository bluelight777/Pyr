//! What Pyr's own Wayland connections share (0.16.23): push to talk's (`hotkey::wayland`), the
//! shortcuts' that work anywhere (`hotkey::anywhere`), the one that hears a press ends AFK
//! (`hotkey::presses`), the one that tells whether I'm idle (`idle`) and the drawings' on the screen
//! (`video::ink_overlay_linux`). Each is a connection of its own, apart from the window's, so what a
//! compositor might say against one ends that one alone.

use std::os::fd::AsRawFd;

use wayland_client::backend::WaylandError;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{self, ExtIdleNotificationV1};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

/// What the compositor's said, waiting up to `wait_ms` for it. (Nothing there to read or no room to
/// write just now isn't the connection going: it's tried again next time round.)
pub(crate) fn pump<S: 'static>(queue: &mut EventQueue<S>, state: &mut S, wait_ms: i32) -> Result<(), String> {
    let busy = |e: &WaylandError| matches!(e, WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock);
    match queue.flush() {
        Err(e) if !busy(&e) => return Err(e.to_string()),
        _ => {}
    }
    queue.dispatch_pending(state).map_err(|e| e.to_string())?;
    if let Some(guard) = queue.prepare_read() {
        let mut fds = [libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 }];
        // SAFETY: one pollfd, for the connection's descriptor the guard holds open.
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), 1, wait_ms) };
        if ready > 0 {
            match guard.read() {
                Err(e) if !busy(&e) => return Err(e.to_string()),
                _ => {}
            }
        }
    }
    queue.dispatch_pending(state).map_err(|e| e.to_string())?;
    Ok(())
}

/// What an [`IdleClock`] tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    /// Nothing's been touched for as long as it was asked about.
    Quiet,
    /// Something has been, after that.
    Touched,
}

#[derive(Default)]
struct ClockState {
    told: Vec<Told>,
}

/// The compositor's word on when a key, the mouse or anything else was last touched, in whatever
/// program (ext-idle-notify, what screen lockers go by: Hyprland, KDE, sway and most others have it,
/// GNOME doesn't).
pub(crate) struct IdleClock {
    queue: EventQueue<ClockState>,
    state: ClockState,
    _clock: ExtIdleNotificationV1,
}

impl IdleClock {
    /// One that tells when nothing's been touched for `quiet_ms`.
    pub(crate) fn on(conn: &Connection, quiet_ms: u32) -> Result<IdleClock, String> {
        let (globals, queue) = registry_queue_init::<ClockState>(conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let notifier: ExtIdleNotifierV1 = globals.bind(&qh, 1..=2, ()).map_err(|e| format!("ext-idle-notify: {e}"))?;
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("a seat: {e}"))?;
        // (Version 2 has one that goes by what's touched alone, whatever keeps the screen awake: a
        // film playing, say.)
        let clock = if notifier.version() >= 2 { notifier.get_input_idle_notification(quiet_ms, &seat, &qh, ()) } else { notifier.get_idle_notification(quiet_ms, &seat, &qh, ()) };
        conn.flush().map_err(|e| e.to_string())?;
        Ok(IdleClock { queue, state: ClockState::default(), _clock: clock })
    }

    /// What it's told since the last look, in order (an error: it stopped telling).
    pub(crate) fn told(&mut self) -> Result<Vec<Told>, String> {
        pump(&mut self.queue, &mut self.state, 0)?;
        Ok(std::mem::take(&mut self.state.told))
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for ClockState {
    fn event(state: &mut Self, _: &ExtIdleNotificationV1, event: ext_idle_notification_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.told.push(Told::Quiet),
            ext_idle_notification_v1::Event::Resumed => state.told.push(Told::Touched),
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ClockState {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotifierV1, ()> for ClockState {
    fn event(_: &mut Self, _: &ExtIdleNotifierV1, _: <ExtIdleNotifierV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for ClockState {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
