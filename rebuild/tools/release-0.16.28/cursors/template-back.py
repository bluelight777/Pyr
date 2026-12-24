# The four pointers every set has, plain, on one sheet (a picture to go by for whoever paints them):
# arrow, pointing hand / text bar, closed hand (both the back of a right one). template-back.py -> template-back.png (2048 square, black outline, white inside)
from PIL import Image, ImageDraw, ImageFilter, ImageChops
import math

S = 2           # drawn this much bigger, then made smaller
N = 2048
C = N // 2      # a cell


def sheet():
    return Image.new('L', (N * S, N * S), 0)


def capsule(d, a, b, r):
    (x0, y0), (x1, y1) = a, b
    d.line([(x0 * S, y0 * S), (x1 * S, y1 * S)], fill=255, width=int(2 * r * S))
    for x, y in (a, b):
        d.ellipse([(x - r) * S, (y - r) * S, (x + r) * S, (y + r) * S], fill=255)


def poly(d, pts, r=0):
    p = [(x * S, y * S) for x, y in pts]
    d.polygon(p, fill=255)
    if r:
        for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
            capsule(d, (x0, y0), (x1, y1), r)


def grown(m, px):
    # (A round brush: a blur and a cut stand in for it.)
    k = int(px * S) | 1
    out = m
    left = k
    while left > 0:
        step = min(left, 15) | 1
        out = out.filter(ImageFilter.MaxFilter(step))
        out = out.filter(ImageFilter.GaussianBlur(step / 3)).point(lambda v: 255 if v > 110 else 0)
        left -= step // 2 * 2 or 1
    return out


inside, lines = sheet(), sheet()
d, l = ImageDraw.Draw(inside), ImageDraw.Draw(lines)

# ---- the arrow: the shape everybody knows, its corners a little round. Its tip's at (250, 150).
k = 35.0
ox, oy = 262, 160
arrow = [(0, 0), (0, 17.2), (3.9, 13.6), (6.6, 19.9), (9.4, 18.7), (6.8, 12.6), (12.2, 12.2)]
poly(d, [(ox + x * k, oy + y * k) for x, y in arrow], 12)

# ---- the pointing hand, the back of a right one: a finger up, the knuckles of the three that curl away, the thumb along
# its left side. Its fingertip's at (C + 420, 150).
hx, hy = C + 420, 214
W = 62
capsule(d, (hx, hy), (hx, hy + 440), W)
capsule(d, (hx + 122, hy + 336), (hx + 122, hy + 460), 62)
capsule(d, (hx + 240, hy + 352), (hx + 240, hy + 470), 60)
capsule(d, (hx + 346, hy + 388), (hx + 346, hy + 490), 54)
poly(d, [(hx - 48, hy + 400), (hx + 386, hy + 420), (hx + 392, hy + 520), (hx + 322, hy + 650), (hx + 44, hy + 650), (hx - 48, hy + 540)], 14)
capsule(d, (hx - 122, hy + 410), (hx - 18, hy + 560), 50)
capsule(d, (hx + 62, hy + 668), (hx + 306, hy + 668), 42)
for x, a, b in ((hx + 62, hy + 330, hy + 372), (hx + 181, hy + 330, hy + 380), (hx + 295, hy + 356, hy + 402)):
    capsule(l, (x, a), (x, b), 9)

# ---- the text bar: a line with a serif at each end. Its middle's at (512, C + 512).
tx, ty = 512, C + 512
capsule(d, (tx, ty - 270), (tx, ty + 270), 30)
for s in (-1, 1):
    y = ty + s * 300
    capsule(d, (tx, y - s * 26), (tx - 118, y + s * 26), 28)
    capsule(d, (tx, y - s * 26), (tx + 118, y + s * 26), 28)

# ---- the closed hand, the back of a right one: four knuckles along the top, the thumb at its left. Its middle's at
# (C + 512, C + 512).
gx, gy = C + 512, C + 512
for i, dx in enumerate((-180, -60, 60, 174)):
    capsule(d, (gx + dx, gy - 128 + (0, -10, -4, 16)[i]), (gx + dx, gy + 20), (60, 62, 61, 55)[i])
poly(d, [(gx - 232, gy - 70), (gx + 222, gy - 56), (gx + 226, gy + 80), (gx + 150, gy + 232), (gx - 140, gy + 232), (gx - 226, gy + 90)], 14)
capsule(d, (gx - 256, gy - 6), (gx - 178, gy + 128), 48)
capsule(d, (gx - 122, gy + 254), (gx + 130, gy + 254), 42)
for dx in (-120, 0, 117):
    capsule(l, (gx + dx, gy - 150), (gx + dx, gy - 96), 9)

outer = grown(inside, 26)
img = Image.new('RGB', (N * S, N * S), (255, 255, 255))
img.paste((16, 16, 18), mask=outer)
img.paste((255, 255, 255), mask=inside)
img.paste((16, 16, 18), mask=ImageChops.multiply(lines, inside))
img = img.resize((N, N), Image.LANCZOS)
img.save('template-back.png')
img.resize((1024, 1024), Image.LANCZOS).save('template-back-1k.png')
print('done', img.size)
