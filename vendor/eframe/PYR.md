# Pyr's copy of eframe 0.33.3

crates.io's eframe 0.33.3 (MIT OR Apache-2.0), with what eframe 0.37 does on Wayland backported
(Pyr 0.16.21, egui#5136 and #8326). Patched in by Pyr's Cargo.toml.

On Wayland a compositor sends no frame callbacks to a window it doesn't show (Hyprland: one on
another workspace). eframe 0.33 swapped with vsync, so Mesa's `eglSwapBuffers` waited for a frame
callback that never came: Pyr's window thread stopped there, answered none of Hyprland's pings,
and Omarchy said "Pyr is not responding" while the call and the screen share (on other threads)
carried on. Now, on Wayland only:

- the swap doesn't wait (`SwapInterval::DontWait`), and `pre_present_notify` before presenting
  has winit hold the next `RedrawRequested` back until the frame callback: frames are paced by
  the compositor (src/native/glow_integration.rs, wgpu_integration.rs);
- the event loop sleeps while a redraw is held back, instead of `ControlFlow::Poll` busy-looping
  a core (src/native/run.rs, `check_redraw_requests`);
- a window whose `RedrawRequested` is 250 ms overdue has the app run without painting or
  presenting (`present: false`): only egui's texture changes are made, and screenshots, cut,
  copy and paste wait for the next painted frame. So Pyr carries on unseen (the unread count in
  the title, the join and leave chimes, whether the window has focus) a few times a second.

Elsewhere (Windows, X11, macOS) nothing changes: `pre_present_notify` does nothing there, and
every frame is painted and presented as before.
