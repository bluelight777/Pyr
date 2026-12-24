# The four pointers every set has, plain, on one sheet (a picture to go by for whoever paints them):
# arrow, pointing hand / text bar, closed hand. template.py -> template.png (2048 square, black outline, white inside)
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

# ---- the pointing hand: a finger up, three folded beside it, a thumb. Its fingertip's at (C + 420, 150).
hx, hy = C + 420, 214
W = 62
capsule(d, (hx, hy), (hx, hy + 420), W)                           # the finger
capsule(d, (hx + 124, hy + 264), (hx + 124, hy + 430), 60)        # the next three
capsule(d, (hx + 242, hy + 290), (hx + 242, hy + 440), 58)
capsule(d, (hx + 352, hy + 326), (hx + 352, hy + 470), 54)
poly(d, [(hx - 40, hy + 400), (hx + 392, hy + 400), (hx + 398, hy + 520), (hx + 330, hy + 640), (hx + 40, hy + 640), (hx - 60, hy + 520)], 14)   # the palm
capsule(d, (hx - 128, hy + 380), (hx - 10, hy + 520), 56)         # the thumb
capsule(d, (hx + 52, hy + 660), (hx + 318, hy + 660), 40)         # the wrist
for x, a, b in ((hx + 62, hy + 300, hy + 420), (hx + 184, hy + 320, hy + 430), (hx + 299, hy + 350, hy + 440)):
    capsule(l, (x, a), (x, b), 9)

# ---- the text bar: a line with a serif at each end. Its middle's at (512, C + 512).
tx, ty = 512, C + 512
capsule(d, (tx, ty - 270), (tx, ty + 270), 30)
for s in (-1, 1):
    y = ty + s * 300
    capsule(d, (tx, y - s * 26), (tx - 118, y + s * 26), 28)
    capsule(d, (tx, y - s * 26), (tx + 118, y + s * 26), 28)

# ---- the closed hand: four knuckles, a thumb over them. Its middle's at (C + 512, C + 512).
gx, gy = C + 512, C + 512
for i, dx in enumerate((-186, -62, 62, 180)):
    capsule(d, (gx + dx, gy - 150 + (10 if i in (0, 3) else 0)), (gx + dx, gy + 40), 62 if i < 3 else 57)
poly(d, [(gx - 238, gy - 60), (gx + 228, gy - 60), (gx + 232, gy + 90), (gx + 150, gy + 236), (gx - 150, gy + 236), (gx - 236, gy + 90)], 14)
capsule(d, (gx - 262, gy + 4), (gx - 170, gy + 110), 54)
capsule(d, (gx - 130, gy + 262), (gx + 130, gy + 262), 40)
for dx in (-124, 0, 121):
    capsule(l, (gx + dx, gy - 130), (gx + dx, gy + 6), 9)

outer = grown(inside, 26)
img = Image.new('RGB', (N * S, N * S), (255, 255, 255))
img.paste((16, 16, 18), mask=outer)
img.paste((255, 255, 255), mask=inside)
img.paste((16, 16, 18), mask=ImageChops.multiply(lines, inside))
img = img.resize((N, N), Image.LANCZOS)
img.save('template.png')
img.resize((1024, 1024), Image.LANCZOS).save('template-1k.png')
print('done', img.size)
