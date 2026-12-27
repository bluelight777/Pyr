# Pyr's copy of egui 0.33.3

crates.io's egui 0.33.3 (MIT OR Apache-2.0), with one thing of Pyr's (0.18.0, gorpnostic's). Patched in by Pyr's Cargo.toml; keep it at the version eframe takes.

## The mouse going over the window doesn't keep it drawing (`wants_repaint_after`, `src/input_state/mod.rs`; `src/containers/tooltip.rs`)

egui draws two more passes at once after anything that comes in, for what takes one to come right. A mouse that moves has moved again by then, so they
never ended: the whole window was laid out as often as the monitor could show it, or a processor core could do it, for as long as the mouse went about
over it. Here, when all that's new is where the pointer is (no button down, nothing scrolling), there's one more pass, 16 ms later. A tooltip that waits for the
mouse to stop looks again then too, instead of at once.

What asks for frames of its own (something that fades in as the pointer comes onto it) has them at once, as ever. How often the moves themselves have
the app run is eframe's: `Redraws::pointed` in `vendor/eframe`.
