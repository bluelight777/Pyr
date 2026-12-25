# Pyr's copy of epaint 0.33.3

crates.io's epaint 0.33.3 (MIT OR Apache-2.0), with one thing of Pyr's (0.16.29). Patched in by Pyr's Cargo.toml; keep it at the version egui
takes.

## Words are kept for two passes (`GalleyCache::flush_cache`, `src/text/fonts.rs`)

egui keeps the words it has laid out for as long as every pass uses them: what the last pass didn't draw goes as the next begins. The casino made
bigger is a page with a pass of its own inside the window's (`vendor/eframe/src/inner.rs`), so every frame has two passes, one inside the other. Each
let go of all the other had used, and every word on the screen, the page's and the window's, was laid out again in every frame. Here what's been used
in this pass or the one before is kept.
