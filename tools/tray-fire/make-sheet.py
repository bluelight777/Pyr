#!/usr/bin/env python3
"""The fire in the icon by the clock, lit while you're talking (0.16.24, crates/app/src/tray_fire.rs):
its frames, cut from the two clips beside this into one sheet.

    python3 tools/tray-fire/make-sheet.py        (needs ffmpeg and Pillow)

The clips were made with Higgsfield (Seedance 2.5, Dec 22, 2026) from Pyr's own icon and a still of it
ablaze (Seedream 5.5): `flare.mp4`, a small fire growing to a blaze, and `burn.mp4`, the blaze burning.
The logs are where the icon has them in every frame.

  * FLARE: from the frame where the fire is as big as the icon's (22) to where it's at its height (66).
  * BURN: two licks of the flames that end as they began (28 to 74), at twelve a second.

Writes crates/app/assets/icon/speaking.webp: SIDE x SIDE each, ACROSS in a row, FLARE's and then BURN's.
"""
import os
import subprocess
import tempfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "..", "crates", "app", "assets", "icon", "speaking.webp")
SIDE, ACROSS = 112, 6
FLARE = range(22, 67, 4)
BURN = range(28, 76, 2)

with tempfile.TemporaryDirectory() as t:
    frames = []
    for clip, which in (("flare", FLARE), ("burn", BURN)):
        subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(HERE, clip + ".mp4"), os.path.join(t, clip + "%03d.png")], check=True)
        frames += [Image.open(os.path.join(t, f"{clip}{i:03}.png")).convert("RGB").resize((SIDE, SIDE), Image.LANCZOS) for i in which]
    assert (len(FLARE), len(BURN)) == (12, 24), "tray_fire.rs counts on it"
    rows = -(-len(frames) // ACROSS)
    sheet = Image.new("RGB", (ACROSS * SIDE, rows * SIDE))
    for k, f in enumerate(frames):
        sheet.paste(f, (k % ACROSS * SIDE, k // ACROSS * SIDE))
    sheet.save(OUT, quality=92, method=6)
    print(sheet.size, os.path.getsize(OUT), "bytes")
