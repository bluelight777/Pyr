#!/usr/bin/env python3
"""Makes the whiteboards' pictures (crates/app/assets/board) from the ones Higgsfield drew.

  python3 tools/make-board-art.py <pictures> crates/app/assets/board [paints] [boards] [things] [words]

<pictures> holds them as they were drawn (2720 across, nothing round what's on them):
  box     the paint box: seven pans, six of them grey, the last with every colour in it
  drops   five drops of ink, grey, each bigger than the last
  white, slate    the two boards in their frames (5440 across)
  things  a marker, a stick of chalk, a felt eraser, a wooden one
  mine, theirs    an empty board's words

What's to be in any colour is made apart from its light: the paint, the ink, a marker's cap and the chalk
grey, to be tinted as they're drawn, and what shines on them white, drawn over that. `board_art.rs` has the
same numbers for where everything is.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

SRC, OUT = sys.argv[1], sys.argv[2]
os.makedirs(OUT, exist_ok=True)
# (Dots a point on the paints' sheet.)
P = 4


def load(n): return np.asarray(Image.open(os.path.join(SRC, n + '.png')).convert('RGBA')).astype(np.float32) / 255
def im(a): return Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8), 'RGBA')
def size(a, w, h):
    """made smaller by light, not by numbers that aren't seen: colours weighed by how much of them there is"""
    p = a.copy(); p[..., :3] *= p[..., 3:4]
    ch = [np.asarray(Image.fromarray(p[..., c], 'F').resize((w, h), Image.LANCZOS)) for c in range(4)]
    q = np.clip(np.stack(ch, -1), 0, 1); q[..., :3] = np.where(q[..., 3:4] > 1e-4, q[..., :3] / np.maximum(q[..., 3:4], 1e-4), 0); return np.clip(q, 0, 1)
def rr(h, w, r, inset, soft=1.2):
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32) + .5
    qx, qy = np.abs(xx - w / 2) - (w / 2 - inset - r), np.abs(yy - h / 2) - (h / 2 - inset - r)
    d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r
    return np.clip(.5 - d / soft, 0, 1)[..., None]
def save(a, n, q):
    to = os.path.join(OUT, n + '.webp'); im(a).save(to, quality=q, alpha_quality=100, method=6); print(n, a.shape[1], 'x', a.shape[0], os.path.getsize(to) // 1024, 'KB')
K = 2720 / 1400

# ---- the paint box and the drops
# (in points: the pans' paint in the first row, their edges and shine in the second; the drops' ink, then their shine; the box's ends and a slice of its middle)
SHEET = (168, 128); PAN = (24, 28); PAN_IS = (21.0, 23.4); DROPS = [7.0, 10.5, 15.0, 20.5, 27.0]; CELLS = [12, 16, 20, 24, 32]; BOX = (19, 36); END = 5.5
def paints():
    B, D = load('box'), load('drops'); S = np.zeros((SHEET[1] * P, SHEET[0] * P, 4), np.float32)
    def put(a, x, y): S[y:y + a.shape[0], x:x + a.shape[1]] = a
    for n in range(7):
        x0, x1 = round((92 + n * 175.8) * K), round((256 + n * 175.8) * K); y0, y1 = round(303 * K), round(486 * K)
        a = B[y0:y1, x0:x1].copy(); h, w = a.shape[:2]; out, inn = rr(h, w, 17 * K, 1.5 * K), rr(h, w, 9 * K, 12.5 * K)
        l = a[..., :3].mean(-1, keepdims=True)
        # (the enamel's own light, without what runs over it from the paint)
        en = np.clip(.90 + (l - .88) * .8, .55, 1)
        if n < 6:
            s = np.clip(np.clip(l / .735, 0, 1.12) ** 1.6, 0, 1); hi = np.clip((l - .80) / .16, 0, 1) * .75
            under = np.concatenate([s.repeat(3, -1), inn], -1)
            al = inn * hi + (1 - inn) * out; over = np.concatenate([np.where(inn > .5, 1.0, en).repeat(3, -1), al], -1)
        else:
            under = np.concatenate([a[..., :3], inn], -1); e = B[y0:y1, x0 - 4 * round(175.8 * K):x1 - 4 * round(175.8 * K)][:, :w]; en = np.clip(.90 + (e[..., :3].mean(-1, keepdims=True) - .88) * .8, .55, 1); over = np.concatenate([en.repeat(3, -1), (1 - inn) * out], -1)
        pw, ph = round(PAN_IS[0] * P), round(PAN_IS[1] * P); x, y = n * PAN[0] * P + (PAN[0] * P - pw) // 2, (PAN[1] * P - ph) // 2
        put(size(under, pw, ph), x, y); put(size(over, pw, ph), x, y + PAN[1] * P)
    x = 0
    for (cx, cy, r), d, c in zip([(130, 395, 34.5), (287.5, 393.5, 58.5), (504.5, 394, 90), (792, 393.5, 124.5), (1145, 393.5, 154.5)], DROPS, CELLS):
        cx, cy, r = cx * K, cy * K, r * K; r0 = int(r + 3); a = D[round(cy) - r0:round(cy) + r0, round(cx) - r0:round(cx) + r0]; h, w = a.shape[:2]
        m = rr(h, w, r - .5, r0 - r + .5, 2.0); l = a[..., :3].mean(-1, keepdims=True)
        s = np.clip(np.clip(l / .56, 0, 1.25) ** 1.25 * .92, 0, 1); hi = np.clip((l - .66) / .22, 0, 1) * .95
        n = round(d * P); at = x + (c * P - n) // 2; y = 2 * PAN[1] * P + (36 * P - n) // 2
        put(size(np.concatenate([s.repeat(3, -1), m], -1), n, n), at, y); put(size(np.concatenate([np.ones_like(l).repeat(3, -1), m * hi], -1), n, n), at, y + 36 * P); x += c * P
    # the box: an end, a slice of its middle, and its other end, as high as it's drawn
    y0, y1, x0, x1 = round(250 * K), round(538 * K), round(55 * K), round(1346 * K); a = B[y0:y1, x0:x1].copy(); hh, ww = a.shape[:2]; k = .165
    e, H = round(END / k * K), round(BOX[1] / k * K); mid = np.repeat(a[:, e - 8:e - 4].mean(1, keepdims=True), 8, 1); t = np.concatenate([a[:, :e], mid, a[:, ww - e:]], 1)
    cut = hh - H; m = hh // 2; t = np.concatenate([t[:m - cut // 2 - cut % 2], t[m + cut // 2:]], 0); t[..., 3] = np.clip((t[..., 3] - .35) / .5, 0, 1)
    L, M, R = size(t[:, :e], round(END * P), BOX[1] * P), size(t[:, e:e + 8], 8 * P, BOX[1] * P), size(t[:, e + 8:], round(END * P), BOX[1] * P)
    put(np.concatenate([L, M, R], 1), 112 * P, 2 * PAN[1] * P); save(S, 'paints', 94)

# ---- the boards
def board(n, seen, op, wide):
    """`seen`: what's cut out; `op`: its opening. The rows in the middle of the opening are stretched till it's 16:9."""
    a = load(n); x0, y0, x1, y1 = seen; ox0, oy0, ox1, oy1 = op; a = a[y0:y1, x0:x1].copy(); ox0, ox1, oy0, oy1 = ox0 - x0, ox1 - x0, oy0 - y0, oy1 - y0
    a[..., 3] = np.clip((a[..., 3] - .45) / .5, 0, 1); al = a[..., 3]
    # (the hair of light round it off: two dots in from where it ends)
    al = np.asarray(Image.fromarray((al * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(5))).astype(np.float32) / 255; a[..., 3] = np.asarray(Image.fromarray((al * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(.8))).astype(np.float32) / 255
    want = (ox1 - ox0) * 9 / 16; t0, t1 = oy0 + (oy1 - oy0) // 5, oy1 - (oy1 - oy0) // 5; new = round(t1 - t0 + want - (oy1 - oy0))
    mid = np.stack([np.asarray(Image.fromarray(a[t0:t1, :, c], 'F').resize((a.shape[1], new), Image.BICUBIC)) for c in range(4)], -1); a = np.concatenate([a[:t0], np.clip(mid, 0, 1), a[t1:]], 0); oy1 += new - (t1 - t0)
    s = a[oy0:oy1, ox0:ox1, :3]
    if n == 'white':
        # as bright as paper: its own light and shade kept, a third as strong, and no colour in it but a breath of warmth
        l = s.mean(-1, keepdims=True); m = np.median(l); s[:] = np.clip((.981 + (l - m) * .8), 0, 1) * np.array([1.0, .997, .990])
    else:
        l = s.mean(-1, keepdims=True); s[:] = np.clip(s * .92, 0, 1)
    W = ox1 - ox0; marg = [ox0 / W, oy0 / W, (a.shape[1] - ox1) / W, (a.shape[0] - oy1) / W]; print(n, 'margins', [round(v, 5) for v in marg], 'opening', W, oy1 - oy0, 'surface', [round(float(v) * 255) for v in np.median(s, (0, 1))])
    save(size(a, wide, round(wide * a.shape[0] / a.shape[1])), n, 84); return a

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
    what = sys.argv[3:] or ['paints', 'boards', 'things', 'words']
    if 'paints' in what: paints()
    if 'boards' in what:
        board('white', (282, 304, 5160, 2821), (403, 372, 5036, 2663), 2800); board('slate', (238, 186, 5202, 2881), (412, 300, 5016, 2706), 2800)
    if 'things' in what: things()
    if 'words' in what: words('mine'); words('theirs')
