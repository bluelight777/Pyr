# Pyr's copy of eframe 0.33.3

crates.io's eframe 0.33.3 (MIT OR Apache-2.0), with what eframe 0.37 does on Wayland backported
(Pyr 0.16.21, egui#5136 and #8326), and the window laid out and painted no more than it has to be
(Pyr 0.16.24). Patched in by Pyr's Cargo.toml.

## The window rests (0.16.24)

egui lays the whole window out for every frame, and runs two of them each time something asks for one.
In a call with someone sharing their screen that was the window laid out as often as the monitor could
show it, all the time. Now:

- **Painted again** (`src/again.rs`, `App::paint_again`, `paint_again` in both integrations): what the
  window was last painted with is kept (`epi_integration::Painted`). When all that's new is a picture
  on a texture it shows (a video's next frame, a GIF's), the app puts it there and the window's painted
  with the same triangles. The app isn't run.
- **Live shapes** (`again::live`): shapes drawn afresh each time the window's painted, either way, in
  their own place among the rest: voice meters.
- **The event loop sleeps, on every system** (`src/native/redraws.rs`, `run.rs`), as it has on Wayland
  since 0.16.21. It polled from asking winit for a redraw until it came, and Windows sends none to a
  hidden window: with Pyr in the tray, its window's thread went round and round, a whole core of the
  processor, until something else happened. (Tried: ten redraws asked of a hidden window, none came;
  of a minimized one, all ten.)
- **A window nobody can see** (minimized, or hidden on Windows) has the app run without painting, four
  times a second at most, and within 50 ms when something happened (another thread asked: a message,
  someone joining). It was laid out and painted as often as one in front of you, or, hidden, not run at
  all.
- **The mouse's own motion isn't listened to** (`DeviceEvents::Never`): a gaming mouse reports it a
  thousand times a second and more, to whatever program has the focus, and each had the window laid out
  again, wherever the pointer was. The pointer over the window is heard of as ever.

`redraws.rs` is apart from winit, with tests of its own: Pyr's app has them among its own tests
(`eframes_redraws` in crates/app/src/main.rs), since Cargo won't run a vendored crate's.

## Wayland (0.16.21)

On Wayland a compositor sends no frame callbacks to a window it doesn't show (Hyprland: one on
another workspace). eframe 0.33 swapped with vsync, so Mesa's `eglSwapBuffers` waited for a frame
callback that never came: Pyr's window thread stopped there, answered none of Hyprland's pings,
and Omarchy said "Pyr is not responding" while the call and the screen share (on other threads)
carried on. Now, on Wayland only:

- the swap doesn't wait (`SwapInterval::DontWait`), and `pre_present_notify` before presenting
  has winit hold the next `RedrawRequested` back until the frame callback: frames are paced by
  the compositor (src/native/glow_integration.rs, wgpu_integration.rs);
- the event loop sleeps while a redraw is held back, instead of `ControlFlow::Poll` busy-looping
  a core (src/native/run.rs, `check_redraw_requests`; everywhere since 0.16.24);
- a window whose `RedrawRequested` is 250 ms overdue has the app run without painting or
  presenting (`present: false`): only egui's texture changes are made, and screenshots, cut,
  copy and paste wait for the next painted frame. So Pyr carries on unseen (the unread count in
  the title, the join and leave chimes, whether the window has focus) a few times a second.

Elsewhere (Windows, X11, macOS) `pre_present_notify` does nothing.
