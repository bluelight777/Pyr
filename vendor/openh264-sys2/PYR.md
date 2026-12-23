# Pyr's copy of openh264-sys2 0.9.8

crates.io's openh264-sys2 0.9.8 (BSD-2-Clause, as OpenH264 itself: `upstream/LICENSE`), the source of
Cisco's OpenH264 2.6 and what builds it, with two changes of Pyr's (0.16.24). Patched in by Pyr's
Cargo.toml; keep it at the version `openh264` takes.

- **Memory's taken as it's used** (`upstream/codec/common/src/memory_align.cpp`). A decoder asks for
  27 MB for a 1080p share, and all of it was written to (set to nothing) before the first picture. A
  good part is for videos made in ways Pyr's aren't (motion from pictures to come), and 3 MB is for a
  frame's bytes, of which one takes a few tens of KB. Big blocks now come from the system, which has
  them at nothing already and gives each page when it's first written to; and they go back to it.
- **No nasm, no build** (`build.rs`). Without the assembler it left out OpenH264's fast code and said
  nothing, which is how Pyr 0.16.19 to 0.16.22 went out with shares at 5 frames a second.

(Tried and put back: a picture fewer in `GetTargetRefListSize`, kept there for making up what's missing,
which Pyr's decoder is told not to do. It's what the picture being shown is held in too, and without it
every share stops at its third frame.)

The pictures are the same to the bit (`the_decoder_makes_the_pictures_it_always_did` in
crates/engine/src/video/codec.rs has what they were before the changes).
