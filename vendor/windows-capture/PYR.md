# Pyr's copy of windows-capture 2.0.1

crates.io's windows-capture 2.0.1 (MIT, `LICENCE`), with two things of Windows' screen capture that
the library decides for itself made Pyr's to say (0.16.23, Gonz's screen share on an AMD card at 3 to
5 frames a second):

- **The frame pool** (`Settings::on_card`, `buffers`): it was one frame. Windows can't hand over the
  next until the graphics card has done with the last one, and on a card a game keeps busy that's a
  few frames a second. Pyr asks for three.
- **The graphics card** (`Settings::on_card`, `card`; `d3d11::create_d3d_device_on`): it was always
  Windows' default one. On a PC with two (a Radeon and the graphics built into its processor), that
  can be the one the screen isn't on, and every frame then goes across from one to the other. Pyr
  says the card the screen is on.

The rest is as it was; the examples and the Python bindings are left out. Every change says
"(Pyr, 0.16.23)".
