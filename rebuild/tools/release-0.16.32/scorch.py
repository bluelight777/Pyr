"""What the Bomb Pot's bang leaves on the cloth (0.16.32): soot thrown out from the middle, in streaks, on nothing. python -I scorch.py <out.webp>"""
import sys
import numpy as np
from PIL import Image

W, H = 768, 400
rng = np.random.default_rng(12)
def noise(cells_x, cells_y, wrap=False):
    g = rng.random((cells_y + 2, cells_x + 1 + (0 if wrap else 1)))
    if wrap: g[:, -1] = g[:, 0]
    def at(u, v):
        x, y = u * cells_x, v * cells_y; i, j = np.floor(x).astype(int), np.floor(y).astype(int); f, h = x - i, y - j; f, h = f * f * (3 - 2 * f), h * h * (3 - 2 * h)
        i = np.clip(i, 0, cells_x - (0 if wrap else 0)) % (cells_x + (0 if wrap else 1)); j = np.clip(j, 0, cells_y)
        return (g[j, i] * (1 - f) + g[j, i + 1] * f) * (1 - h) + (g[j + 1, i] * (1 - f) + g[j + 1, i + 1] * f) * h
    return at
y, x = np.mgrid[0:H, 0:W]; x = (x + 0.5) / W * 2 - 1; y = (y + 0.5) / H * 2 - 1
r = np.hypot(x, y); turn = np.arctan2(y, x) / (2 * np.pi) + 0.5
# How far the soot got, each way; and streaks in it, that get thinner as they go out.
far = 0.60 + 0.20 * (noise(17, 1, True)(turn, r * 0 + 0.3) - 0.5) + 0.22 * (noise(61, 1, True)(turn, r * 0 + 0.3) - 0.5)
streak = 0.55 * noise(97, 3, True)(turn, np.clip(r, 0, 0.99)) + 0.45 * noise(211, 4, True)(turn, np.clip(r, 0, 0.99))
grain = 0.5 * noise(96, 50)((x + 1) / 2.0001, (y + 1) / 2.0001) + 0.5 * noise(240, 126)((x + 1) / 2.0001, (y + 1) / 2.0001)
soot = np.clip(1.10 - r / far, 0, 1) ** 1.15
a = soot * (0.52 + 0.75 * streak * np.clip(r / 0.25, 0.4, 1)) * (0.78 + 0.44 * grain)
# (Burnt through in the middle, brown at the edge of it.)
core = np.clip(1 - r / 0.30, 0, 1)
a = np.clip(a * 0.92 + 0.10 * core, 0, 0.86) * np.clip((1 - r) / 0.08, 0, 1)
edge = np.clip(1 - np.abs(soot - 0.18) / 0.18, 0, 1)
rgb = np.stack([12 + 34 * edge, 8 + 17 * edge, 6 + 6 * edge], -1)
im = Image.fromarray(np.dstack([rgb, a * 255]).round().astype('uint8'), 'RGBA'); im.save(sys.argv[1], quality=80, method=6, alpha_quality=80); print(im.size)
