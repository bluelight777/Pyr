"""Four puffs of smoke for the Bomb Pot's bang (0.16.32), two by two, white on nothing: lit from the upper left, thick in the middle, in billows at the
edge. The app gives them their colour (fire, by adding their light; smoke, by laying them on).
python -I puffs.py <out.webp>"""
import sys
import numpy as np
from PIL import Image

N = 256
def noise(rng, cells):
    """Smooth noise over N by N, so many cells across."""
    g = rng.random((cells + 3, cells + 3)); x = np.arange(N) / N * cells; i = x.astype(int); f = x - i; s = f * f * (3 - 2 * f)
    rows = lambda j: g[j][:, i] * (1 - s) + g[j][:, i + 1] * s
    return rows(i) * (1 - s)[:, None] + rows(i + 1) * s[:, None]
def puff(seed):
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:N, 0:N] / (N - 1) * 2 - 1
    # Balls of it, one against the other: the biggest in the middle.
    high = np.zeros((N, N))
    balls = [(0.0, 0.0, 0.56)] + [(0.50 * np.cos(a + rng.random() * 0.5), 0.50 * np.sin(a + rng.random() * 0.5), 0.24 + 0.12 * rng.random()) for a in np.arange(9) / 9 * 2 * np.pi] + [(0.32 * np.cos(a), 0.32 * np.sin(a), 0.24 + 0.10 * rng.random()) for a in np.arange(6) / 6 * 2 * np.pi + 0.4]
    wob = sum((noise(rng, c) - 0.5) * k for c, k in ((5, 0.34), (11, 0.20), (23, 0.12), (47, 0.07)))
    wob2 = sum((noise(rng, c) - 0.5) * k for c, k in ((6, 0.34), (13, 0.20), (29, 0.12)))
    for cx, cy, r in balls:
        d = ((x + wob * 0.55 - cx) ** 2 + (y + wob2 * 0.55 - cy) ** 2) / (r * r)
        high = np.maximum(high, np.sqrt(np.clip(1 - d, 0, 1)) * r)
    gy, gx = np.gradient(high * 2.2 + wob * 0.16, 2 / N)
    n = np.stack([-gx, -gy, np.ones_like(gx)], -1); n /= np.linalg.norm(n, axis=-1, keepdims=True)
    lit = np.clip(n @ (np.array([-0.55, -0.62, 0.56]) / np.linalg.norm([-0.55, -0.62, 0.56])), 0, 1)
    shade = np.clip(0.34 + 0.72 * lit + 0.30 * (high / high.max() - 0.5), 0, 1)
    a = np.clip(high / 0.17, 0, 1) ** 0.8 * np.clip((1 - np.hypot(x, y)) / 0.14, 0, 1)
    return np.dstack([shade, shade, shade, a])
top = np.hstack([puff(3), puff(11)]); low = np.hstack([puff(29), puff(47)])
im = Image.fromarray((np.vstack([top, low]) * 255 + 0.5).astype('uint8'), 'RGBA')
im.save(sys.argv[1], quality=82, method=6)
print(im.size)
