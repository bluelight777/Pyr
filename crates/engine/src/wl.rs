//! What Pyr's own Wayland connections share (0.16.23): push to talk's and the AFK key's
//! (`hotkey::wayland`), the one that hears a press ends AFK (`hotkey::presses`) and the drawings'
//! on the screen (`video::ink_overlay_linux`). Each is a connection of its own, apart from the
//! window's, so what a compositor might say against one ends that one alone.

use std::os::fd::AsRawFd;

use wayland_client::EventQueue;
use wayland_client::backend::WaylandError;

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
