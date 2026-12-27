#!/usr/bin/env python3
"""Makes the whiteboards' pictures (crates/app/assets/board) from the ones Higgsfield drew.

  python3 tools/make-board-art.py <pictures> crates/app/assets/board [things] [words]

<pictures> holds them as they were drawn (2720 across, nothing round what's on them):
  things  a marker, a stick of chalk, a felt eraser, a wooden one
  mine, theirs    an empty board's words

What's to be in any colour is made apart from its light: a marker's cap and the chalk grey, to be tinted as they're
drawn, and what shines on them white, drawn over that. `board_art.rs` has the same numbers for where everything is.
"""
import os
import sys

import numpy as np
from PIL import Image

SRC, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)


def load(n): return np.asarray(Image.open(os.path.join(SRC, n + '.png')).convert('RGBA')).astype(np.float32) / 255
def im(a): return Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8), 'RGBA')
def size(a, w, h):
    """made smaller by light, not by numbers that aren't seen: colours weighed by how much of them there is"""
    p = a.copy(); p[..., :3] *= p[..., 3:4]
    ch = [np.asarray(Image.fromarray(p[..., c], 'F').resize((w, h), Image.LANCZOS)) for c in range(4)]
    q = np.clip(np.stack(ch, -1), 0, 1); q[..., :3] = np.where(q[..., 3:4] > 1e-4, q[..., :3] / np.maximum(q[..., 3:4], 1e-4), 0); return np.clip(q, 0, 1)
def save(a, n, q):
    to = os.path.join(OUT, n + '.webp'); im(a).save(to, quality=q, alpha_quality=100, method=6); print(n, a.shape[1], 'x', a.shape[0], os.path.getsize(to) // 1024, 'KB')
# ---- what lies on the ledges: a marker and a stick of chalk (their colour apart), and two erasers
def things():
    T = load('things'); k = 2720 / 1400; S = np.zeros((4 * 72, 640, 4), np.float32); info = {}
    def cut(x0, y0, x1, y1):
        c = T[round(y0 * k):round(y1 * k), round(x0 * k):round(x1 * k)].copy(); c[..., 3] = np.clip((c[..., 3] - .4) / .5, 0, 1); ys, xs = np.where(c[..., 3] > .4); return c[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    for r, (n, b, tint) in enumerate([('marker', (80, 195, 645, 285), 'end'), ('chalk', (770, 195, 1312, 285), 'all'), ('felt', (84, 485, 640, 632), None), ('wood', (762, 476, 1318, 632), None)]):
        c = cut(*b); h = 60 if r > 1 else 34; w = round(h * c.shape[1] / c.shape[0]); w, h = (600, round(600 * c.shape[0] / c.shape[1])) if w > 600 else (w, h)
        l = c[..., :3].mean(-1, keepdims=True)
        info[n] = (w, h); q = size(c, w, h); y = r * 72
        if tint is None: S[y:y + h, :w] = q; continue
        l = q[..., :3].mean(-1, keepdims=True); m = np.ones_like(l)
        if tint == 'end': xx = np.arange(w)[None, :, None] / w; x0 = (477 - 84) / (637 - 84); m = np.clip((xx - x0) * w / 1.5, 0, 1) * np.ones_like(l); mid = float(np.median(l[h // 3:2 * h // 3, round(w * .78):round(w * .92)]))
        else: mid = float(np.median(l[h // 3:2 * h // 3]))
        hi = np.clip((l - mid) / (1.02 - mid), 0, 1) ** 1.3 * .8; s = np.clip(l / mid, 0, 1)
        S[y:y + h, :w] = np.concatenate([s.repeat(3, -1), q[..., 3:4] * m], -1)
        S[y + 36:y + 36 + h, :w] = np.concatenate([q[..., :3] * (1 - m) + m, q[..., 3:4] * ((1 - m) + m * hi)], -1)
    print(info); save(S, 'things', 92)
def words(n):
    a = load(n)[..., 3]; ys, xs = np.where(a > .2); a = a[ys.min() - 4:ys.max() + 5, xs.min() - 4:xs.max() + 5]; w = 1100; h = round(w * a.shape[0] / a.shape[1])
    a = np.asarray(Image.fromarray(a, 'F').resize((w, h), Image.LANCZOS)); q = np.ones((h, w, 4), np.float32); q[..., 3] = np.clip(a, 0, 1); save(q, n, 80)
if __name__ == '__main__':
    what = sys.argv[3:] or ['things', 'words']
    if 'things' in what: things()
    if 'words' in what: words('mine'); words('theirs')
