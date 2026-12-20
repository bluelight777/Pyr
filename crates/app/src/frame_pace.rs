//! Frames on Wayland: Pyr keeps its own pace instead of waiting on the desktop to draw.
//!
//! With vsync on, a frame's swap waits until the desktop says the frame before was shown: Mesa's
//! EGL (Pyr's OpenGL on Linux), and Vulkan's FIFO, wait for Wayland's frame callback. A window the
//! desktop isn't drawing, on another workspace or minimized, never gets that callback, so the
//! window's thread waited inside the swap for as long as the window was out of sight. Nothing else
//! ran on that thread meanwhile, Wayland's pings among them: Hyprland says "Application Not
//! Responding" when ten go unanswered, fifteen seconds (Prog, Dec 9: "I get this like every 45
//! seconds using Pyr", his call's window on another workspace). Pyr asks for a frame at least every
//! quarter second, so any Pyr window out of sight stopped this way, in a call or not.
//!
//! On Wayland the swap never waits now (vsync off: EGL's swap interval 0, wgpu's AutoNoVsync), and
//! the frames are paced here: before each one, a sleep that never lasts longer than one frame, to
//! 120 frames a second at most while the window's in front and 30 while it isn't (a call's meters
//! ask for 33). The window's thread is back for the desktop's pings within a frame, out of sight or
//! not. Wayland draws a whole frame or none, so frames that don't wait for the screen don't tear.
//! Elsewhere (Windows, macOS, X) nothing changes.
//!
//! `PYR_VSYNC=1` puts vsync back as it was (to compare, or if a desktop draws badly without it).

use std::time::{Duration, Instant};

/// The shortest time between frames, in front: a 120th of a second (rounded up, so no second
/// ever holds a 121st).
pub const FRONT: Duration = Duration::from_nanos(8_333_334);
/// The shortest time between frames out of front (unfocused, or out of sight): a 30th.
pub const BEHIND: Duration = Duration::from_nanos(33_333_334);

/// Whether Pyr paces its own frames: on Wayland (where winit opens the window when
/// `WAYLAND_DISPLAY` is set), unless `PYR_VSYNC` asks for the old way.
pub fn own_pace() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) || std::env::var_os("WAYLAND_SOCKET").is_some())
        && pyr_proto::env_var("VSYNC").is_none_or(|v| v.trim() != "1")
}

/// How long to wait before the next frame starts: the frame's interval less the time since the
/// last one started, never more than one interval (a clock that jumped back waits no longer).
pub fn wait_before(last: Option<Instant>, now: Instant, in_front: bool) -> Duration {
    let interval = if in_front { FRONT } else { BEHIND };
    match last {
        Some(last) => interval.saturating_sub(now.saturating_duration_since(last)).min(interval),
        None => Duration::ZERO,
    }
}

static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Called as each frame starts (`PyrApp::update`): sleeps what `wait_before` says, then notes
/// the frame's start. Does nothing when Pyr isn't pacing itself.
pub fn frame(in_front: bool) {
    if !*ON.get_or_init(own_pace) {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let wait = wait_before(*last, Instant::now(), in_front);
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
    *last = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_never_waits() {
        assert_eq!(wait_before(None, Instant::now(), true), Duration::ZERO);
        assert_eq!(wait_before(None, Instant::now(), false), Duration::ZERO);
    }

    #[test]
    fn a_frame_waits_out_the_rest_of_its_interval_and_no_more() {
        let t0 = Instant::now();
        // Straight after the last frame: a whole interval.
        assert_eq!(wait_before(Some(t0), t0, true), FRONT);
        assert_eq!(wait_before(Some(t0), t0, false), BEHIND);
        // Part way: the rest of it.
        let t = t0 + Duration::from_millis(5);
        assert_eq!(wait_before(Some(t0), t, true), FRONT - Duration::from_millis(5));
        assert_eq!(wait_before(Some(t0), t, false), BEHIND - Duration::from_millis(5));
        // Late, or long after (a window out of sight a minute): straight on.
        assert_eq!(wait_before(Some(t0), t0 + Duration::from_millis(9), true), Duration::ZERO);
        assert_eq!(wait_before(Some(t0), t0 + Duration::from_secs(60), false), Duration::ZERO);
    }

    #[test]
    fn a_frame_never_waits_longer_than_one_frame() {
        // The longest the window's thread is ever held here is one frame, out of sight or not:
        // far inside the 15 seconds of pings Hyprland lets go by (anr_missed_pings 10, a ping
        // every 1.5 s), and its default 5 (7.5 s).
        let t0 = Instant::now();
        for ms in [0u64, 1, 4, 8, 16, 33, 34, 250, 1_000, 60_000] {
            for front in [true, false] {
                let w = wait_before(Some(t0), t0 + Duration::from_millis(ms), front);
                assert!(w <= BEHIND, "{ms} ms after, in front {front}: waits {w:?}");
            }
        }
        // A clock that went backwards (the last frame "in the future") waits one interval at most.
        let later = t0 + Duration::from_secs(5);
        assert_eq!(wait_before(Some(later), t0, true), FRONT);
        assert_eq!(wait_before(Some(later), t0, false), BEHIND);
    }

    #[test]
    fn at_most_120_frames_a_second_in_front_and_30_behind() {
        // Frames asked for back to back (a casino page drawing all the time): paced to the
        // interval, so a second holds at most 120 in front, 30 behind.
        for (front, most) in [(true, 120u32), (false, 30)] {
            let mut t = Instant::now();
            let start = t;
            let mut last = None;
            let mut frames = 0u32;
            while t.duration_since(start) < Duration::from_secs(1) {
                t += wait_before(last, t, front);
                if t.duration_since(start) >= Duration::from_secs(1) {
                    break;
                }
                last = Some(t);
                frames += 1;
                // The frame itself takes a millisecond.
                t += Duration::from_millis(1);
            }
            assert!(frames <= most, "in front {front}: {frames} frames in a second");
            assert!(frames >= most - 1, "in front {front}: only {frames} frames in a second");
        }
    }
}
