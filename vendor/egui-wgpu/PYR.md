# Pyr's copy of egui-wgpu 0.33.3

crates.io's egui-wgpu 0.33.3 (MIT OR Apache-2.0), with three things of Pyr's (0.16.24, and more to one in 0.17.3). Patched in by
Pyr's Cargo.toml; keep it at the version eframe takes (`vendor/eframe`).

## What goes to the card goes by way of a few buffers (`src/uploads.rs`)

wgpu makes a buffer for each picture and each paint's triangles, writes into it, and lets go of it
when the card has it. The graphics driver holds on to that memory: on Blue's PC (DirectX 12, an RTX
4070 Ti) one picture of 4096 by 4096 left the program 64 MB bigger for as long as it ran
(`crates/app/examples/gpu_memory.rs`). Here the same few buffers are used again and again, a big
picture goes a strip at a time, and there's never more than 12 MB on its way.

`Renderer::update_texture_with`, `put_video` and `update_buffers` put their copies among an encoder's
commands; those are submitted with `Renderer::submit` (the painter in `winit.rs` does).

## Videos (`src/video.rs`, `src/video.wgsl`)

A video's frame is sent as its decoder made it (brightness and two smaller planes of color, half the
bytes of its picture) and the card works out the picture, on a texture that's drawn like any other.
Pyr's app tries it against the sums themselves and against what the processor made
(`the_card_makes_the_picture_the_processor_did` in crates/app/src/graphics.rs): off by no more than
rounding. eframe's `video.rs` is what the app uses, and its `native/video_gl.rs` does the same with
OpenGL.

(0.16.25) How brightness and colors add up goes with the frame (`Colors`): a screen share's or a camera's is
BT.601 with limited range, as it was, and a film's is whatever its file says (HD video is BT.709, and some
films use all of the range). The sums go to the card as they are for each (`Colors::sums`).

(0.17.3) One that's drawn smaller than it is, as a screen share is in a small window of its own, can be made just that small
first, out of all of the frame (`Renderer::show_video`, `finish_videos`, `src/smaller.wgsl`): halved while there's four times
too much of it, then Catmull's and Rom's sums across, and down. Drawn straight from the whole picture each pixel is only the
four nearest to its middle: letters fall apart, and fine lines flicker as they move. It's asked for by the video
(`eframe::video::Texture::shown`); any other is drawn as it was. Pyr's app tries it against the sums themselves
(`a_smaller_picture_is_made_of_all_of_it` in crates/app/src/graphics.rs).

## A graphics card that goes away (`src/winit.rs`)

It doesn't stop the program: the painter says so (`Painter::gone`), and can be closed and opened again on the
same windows (`close`, `open_again`, `set_window`). See vendor/eframe/PYR.md. Part of a picture for a texture
that isn't there is passed over (`Renderer::update_texture_with`); it was a panic.
