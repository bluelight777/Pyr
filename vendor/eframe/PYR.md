# Pyr's copy of eframe 0.33.3

crates.io's eframe 0.33.3 (MIT OR Apache-2.0), with what eframe 0.37 does on Wayland backported
(Pyr 0.16.21, egui#5136 and #8326), the window laid out and painted no more than it has to be, and a
graphics card that goes away opened again (Pyr 0.16.24). Patched in by Pyr's Cargo.toml.

## The app's own mouse pointer (0.16.27)

`src/cursors.rs`: the app hands over pictures for some of egui's pointers (`cursors::set`), and the window
shows them in place of the system's, as real pointers of the system (winit's `CustomCursor`), so they
don't trail a frame behind as one drawn in the window would. Both integrations call `cursors::show` right
after egui-winit's `handle_platform_output`. Until the app has set any, nothing's different.
`crates/app/examples/cursor.rs` asks Windows what its pointer is then, without the mouse.

## Whether it has the keyboard (0.17.1)

`src/focus.rs`: both integrations note what the system says of the app's own window as it's said, for any thread to ask (`focus::is`): an app hears of it
with its next frame, and one that's on another workspace may have none.

## The window opens where it was left (0.16.29)

`src/place.rs`: the app says where its window goes in the screens' own pixels, and whether it's maximized (`place::open`), and both
integrations put it there once it's made, before it's first shown (`place::put`). Windows shows a window as it's maximized, to be seen yet
or not, so it's cloaked meanwhile. The app's side: `crates/app/src/place.rs`.

## The app's other windows (0.17.3)

A share can be in a window of its own beside Pyr's (`crates/app/src/popped.rs`): one of egui's deferred viewports. `src/others.rs`:

- on Windows one's made in the middle of the screen, as big as that has it, with nothing on it, so it's kept unseen from the start (cloaked,
  as the first one is while it's put where it goes) till the app has it where it's to be, with something on it, and says so (`others::seen`);
- `others::handle` is what Windows calls it, for what egui has no word for: its corners and its edge, and moving it (`popped/hands.rs`).

## A page at a size of its own (0.16.29)

`src/inner.rs`: the casino can be drawn bigger than the rest of the window (Blue, Dec 24: "Make an option to scale Pyr Casino's UI"). A
page like that is a window to egui, one shown inside a pass, with its own pixels per point, so its letters and pictures are made for the
pixels they're going on; but it has no window of the system's: what's drawn on it is handed back to the app, which puts it in its place.
Both integrations' `render_immediate_viewport` ask `inner::render` first; `EpiIntegration::update` calls `inner::settle` on the app's
output (the textures that changed while the page was drawn go first, nobody makes a window of it); and `wake_for_repaints` leaves its
requests to whoever drew it. The app's side, and its tests: `crates/app/src/casino/size.rs`. (0.16.31: up to four of them, `inner::MOST`, one after another in
the same pass: two or four of the casino's games at once, `crates/app/src/casino/split.rs`.)

## The graphics card goes away, and the window stays (0.16.24)

A graphics card can go away under a window: its driver's restarted or updated, Windows takes it back, or
it has no memory left for something. wgpu's way to say so is a panic in the middle of a frame, and
textures and buffers that aren't there. Pyr closed and started again then, out of the call and back in,
three times at the most (gorpnostic, Dec 23: "keeps cutting out", more when he shared his screen; the fourth
time, "Pyr ran into a problem and has to close"). Now, with wgpu:

- everything the painter does with the card is caught (`Painter::guarded`, vendor/egui-wgpu/src/winit.rs),
  and why it went is kept (`Painter::gone`: wgpu's device lost callback, its uncaptured errors, a panic);
- before the next frame, all of it's let go of and opened anew on the same window (`WgpuWinitRunning::card`
  in `src/native/wgpu_integration.rs`), at once, then less and less often for half a minute
  (`src/native/away.rs`). The app runs on meanwhile, and nothing's painted. After that, or gone eight
  times in a minute, it panics as it did, and whoever runs the window can start the program again;
- the app hears of both: `App::card_gone` (let go of any `RenderState`: DirectX gives a program one device
  for a card, the old one for as long as anything has it) and `App::card_back` (make every texture again,
  the fonts' too).

`crates/app/examples/card_lost.rs` takes the card away for real (`ID3D12Device5::RemoveDevice`, this program's
hold on it alone) and compares pictures of the window: the same to the pixel, back in under 0.4 s on Blue's
PC. A development build of Pyr with `PYR_DEV_GPU_LOST=<seconds>` has it happen every so many seconds. With
OpenGL (`glow`) it's as it was.

`away.rs` has tests of its own, run among Pyr's app's (`eframes_away`), as `redraws.rs` has.

## The window rests (0.16.24)

egui lays the whole window out for every frame, and runs two of them each time something asks for one.
In a call with someone sharing their screen that was the window laid out as often as the monitor could
show it, all the time. Now:

- **Painted again** (`src/again.rs`, `App::paint_again`, `paint_again` in both integrations): what the
  window was last painted with is kept (`epi_integration::Painted`). When all that's new is a picture
  on a texture it shows (a video's next frame, a GIF's), the app puts it there and the window's painted
  with the same triangles. The app isn't run.
  (0.17.3: every window there is is asked, each by itself, and there are three answers: lay it out, paint it
  as it was, or nothing's new in this one and it rests. A share's in a window of its own then without Pyr's
  being painted for each of its pictures: `video::Texture::aside`, whose pictures `video::puts` doesn't count.)
  A video can say how many pixels it's drawn on (`video::Texture::shown`, 0.17.3): the card makes it just that small first,
  out of all of it (`vendor/egui-wgpu/PYR.md`; on OpenGL by its mipmaps, `native/video_gl.rs`).
- **Whether a picture's been painted** (`video::Texture::waits`, 0.16.27): it isn't while the window's out of
  sight, which on Wayland nothing else says. The browser that plays YouTube there stops drawing by it.
- **Live shapes** (`again::live`): shapes drawn afresh each time the window's painted, either way, in
  their own place among the rest: voice meters.
- **Under a menu of Windows' own** (`again::look`, 0.17.3): such a menu runs a loop of its own on the window's
  thread till it's closed, and nothing in it wakes winit when the time it sleeps till has come: the window
  stood still. The app calls this now and then meanwhile (`crates/app/src/goes_on.rs`), and what's due is done.
- **The event loop sleeps, on every system** (`src/native/redraws.rs`, `run.rs`), as it has on Wayland
  since 0.16.21. It polled from asking winit for a redraw until it came, and Windows sends none to a
  hidden window: with Pyr in the tray, its window's thread went round and round, a whole core of the
  processor, until something else happened. (Tried: ten redraws asked of a hidden window, none came;
  of a minimized one, all ten.)
- **A window nobody can see** (minimized, or hidden on Windows) has the app run without painting, four
  times a second at most, and within 50 ms when something happened (another thread asked: a message,
  someone joining). It was laid out and painted as often as one in front of you, or, hidden, not run at
  all.
- **A window that's to start hidden does** (`starts_hidden`, 0.17.0): eframe showed it after its first frame
  whatever the app had asked for, so Pyr opened its window with Windows, with "Start in the tray" on.
- **The mouse's own motion isn't listened to** (`DeviceEvents::Never`): a gaming mouse reports it a
  thousand times a second and more, to whatever program has the focus, and each had the window laid out
  again, wherever the pointer was. The pointer over the window is heard of as ever.
- **A window being moved isn't laid out for each step** (`Redraws::moved`, 0.17.1): it looks the same
  wherever it is, and Windows waits for each step to be seen to, so the window trailed behind the mouse.
  The app's run once, 60 ms after the last step.
- **Nor for each move of the pointer over it** (`Redraws::pointed`, 0.17.2, gorpnostic's): with no button down, at most once
  16 ms after the app was last run. A click, a drag, the wheel, a key or an animation has it run at once.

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
