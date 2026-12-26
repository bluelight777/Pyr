# Pyr's copy of epaint 0.33.3

crates.io's epaint 0.33.3 (MIT OR Apache-2.0), with two things of Pyr's (0.16.29 and 0.17.0). Patched in by Pyr's Cargo.toml; keep it at the version egui
takes.

## Words are kept for two passes (`GalleyCache::flush_cache`, `src/text/fonts.rs`)

egui keeps the words it has laid out for as long as every pass uses them: what the last pass didn't draw goes as the next begins. The casino made
bigger is a page with a pass of its own inside the window's (`vendor/eframe/src/inner.rs`), so every frame has two passes, one inside the other. Each
let go of all the other had used, and every word on the screen, the page's and the window's, was laid out again in every frame. Here what's been used
in this pass or the one before is kept.

## A letter there's no room for isn't drawn (`allocate_glyph`, `src/text/font.rs`; `has_room_for`, `src/texture_atlas.rs`)

A font says itself how big its letters are, and it may say anything: with 16 units to an em one of them can be four thousand times as wide as it's written. egui stops the program
at a letter that's wider than the picture all of them are kept in. A skin brings fonts of its own, and with such a one on Pyr was gone at every start, before anybody could take it
off. (A reader's find, not something that's happened.) Here a letter that's wider than that picture, or higher than a quarter of it, is empty. So is one that's more than sixteen
times as wide or eight times as high as it's written: letters that just fitted filled the whole picture, a gigabyte, four at a time, and it was begun again in every frame.
