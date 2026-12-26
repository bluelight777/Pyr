# The House of Gold's three in blue, for a deck of four colours: their reds only, not their skin, lips or gold.
import numpy as np
from PIL import Image, ImageFilter
import sys
S = "C:/Users/mikej/pyr-lab/cards29/raw/"; O = "C:/Users/mikej/pyr-lab/cards31/raw/"
import os; os.makedirs(O, exist_ok=True)
# Faces kept as they are: (across, down, half across, half down), shares of the picture.
FACE = {"jd": (0.50, 0.215, 0.115, 0.135), "qd": (0.555, 0.385, 0.115, 0.115), "kd": (0.50, 0.33, 0.12, 0.14)}
for k in ("jd", "qd", "kd"):
    m = Image.open(S + k + ".png").convert("RGBA")
    a = np.asarray(m, np.float32) / 255
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    mx, mn = a[..., :3].max(-1), a[..., :3].min(-1)
    sat = (mx - mn) / np.maximum(mx, 1e-3)
    hue = np.where(mx == r, (g - b) / np.maximum(mx - mn, 1e-3), 9.0) * 60       # degrees about red
    w = np.clip((14 - np.abs(hue + 3)) / 7, 0, 1) * np.clip((sat - 0.50) / 0.18, 0, 1) * (r >= np.maximum(g, b))
    w = np.asarray(Image.fromarray((w * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.GaussianBlur(1.4)), np.float32) / 255
    h_, w_ = r.shape
    y, x = np.mgrid[0:h_, 0:w_].astype(np.float32)
    fx, fy, rx, ry = FACE[k]
    d = np.hypot((x / w_ - fx) / rx, (y / h_ - fy) / ry)
    if "whole" not in sys.argv: w = w * np.clip((d - 0.85) / 0.25, 0, 1)
    out = np.stack([b * 0.55 + r * 0.10, g * 0.55 + r * 0.30, np.clip(r * 1.06, 0, 1)], -1)
    a = a.copy(); a[..., :3] = a[..., :3] * (1 - w[..., None]) + out * w[..., None]
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(O + k + "4.png")
S_ = Image.new("RGB", (3 * 2 * 420, 560), (250, 250, 250))
for i, k in enumerate(("jd", "qd", "kd")):
    for j, p in enumerate((S + k + ".png", O + k + "4.png")):
        q = Image.open(p).convert("RGBA").resize((420, 560), Image.LANCZOS)
        S_.paste(q, ((i * 2 + j) * 420, 0), q)
S_.save("C:/Users/mikej/pyr-lab/cards31/blue.png")
