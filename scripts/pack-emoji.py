#!/usr/bin/env python3
"""Packs Pyr's emoji pictures so each can be had by itself (0.16.24):

  python3 scripts/pack-emoji.py crates/app/assets/emoji

Reads atlas.png and index.json (make-emoji.py's) and writes cells.bin: how many there are, where
each begins (and where the last ends), as 32-bit numbers, least byte first, then every emoji's
picture as lossless WebP. Pyr has only the ones it's drawing in memory (emoji.rs), where the whole
atlas was 35 MB from the start. Every picture is read back and compared.
"""
import io, json, os, struct, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image

d = sys.argv[1]
atlas = Image.open(os.path.join(d, "atlas.png")).convert("RGBA")
index = json.load(open(os.path.join(d, "index.json"), encoding="utf-8"))
c, cols, n = index["cell"], index["cols"], len(index["files"])


def cell(i):
    x, y = i % cols * c, i // cols * c
    return atlas.crop((x, y, x + c, y + c))


def seen(im):
    """What's seen of it: nothing's color where it's all see-through."""
    return [(0, 0, 0, 0) if p[3] == 0 else p for p in im.getdata()]


def packed(i):
    im, b = cell(i), io.BytesIO()
    im.save(b, "WEBP", lossless=True, quality=100, method=4)
    assert seen(Image.open(io.BytesIO(b.getvalue())).convert("RGBA")) == seen(im), index["files"][i]
    return b.getvalue()


with ThreadPoolExecutor(8) as pool:
    blobs = list(pool.map(packed, range(n)))
at = 4 + 4 * (n + 1)
starts = []
for b in blobs:
    starts.append(at)
    at += len(b)
starts.append(at)
with open(os.path.join(d, "cells.bin"), "wb") as f:
    f.write(struct.pack(f"<{n + 2}I", n, *starts))
    f.write(b"".join(blobs))
print(n, "emoji,", at, "bytes")
