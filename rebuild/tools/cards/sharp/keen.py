# keen.py: looks for a deck that's read at a glance (Blue, Dec 25: "I want good looking cards, but easy to read as well as a poker player"),
# composed from the Four Houses' own paintings and the classic suits' outlines, on his own table at his screen's scale.
import sys, math, functools, re
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
D = "C:/Users/mikej/pyr-lab/cards31/"
R29 = "C:/Users/mikej/pyr-lab/cards29/raw/"
F = "C:/Users/mikej/Pyr/crates/app/assets/fonts/display/"
W, H = 640, 896
Image.MAX_IMAGE_PIXELS = None

src = open("C:/Users/mikej/Pyr/crates/app/src/poker/cards.rs", encoding="utf-8").read()
def outline(name):
    b = src[src.index(f"const {name}:"):]
    b = b[: b.index("\n];")]
    return [[(float(x), float(y)) for x, y in re.findall(r"\[(-?[\d.]+), (-?[\d.]+)\]", line)] for line in b.split("\n")[1:] if "&[[" in line]
def smooth(pts, n=8, sharp=38):
    m = len(pts)
    def turn(i):
        a, b, c = pts[i - 1], pts[i], pts[(i + 1) % m]
        u, v = (b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1])
        d = math.degrees(math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]))
        return abs(d)
    edge = [turn(i) > sharp for i in range(m)]
    out = []
    for i in range(m):
        p1, p2 = pts[i], pts[(i + 1) % m]
        p0 = pts[i - 1] if not edge[i] else (2 * p1[0] - p2[0], 2 * p1[1] - p2[1])
        p3 = pts[(i + 2) % m] if not edge[(i + 1) % m] else (2 * p2[0] - p1[0], 2 * p2[1] - p1[1])
        # (centripetal Catmull-Rom: no loops where the points are uneven)
        d = lambda a, b: max(math.hypot(a[0] - b[0], a[1] - b[1]) ** 0.5, 1e-6)
        t0, t1 = 0.0, d(p0, p1); t2 = t1 + d(p1, p2); t3 = t2 + d(p2, p3)
        for k in range(n):
            t = t1 + (t2 - t1) * k / n
            L_ = lambda a, b, ta, tb: tuple(((tb - t) * a[j] + (t - ta) * b[j]) / (tb - ta) for j in (0, 1))
            A1, A2, A3 = L_(p0, p1, t0, t1), L_(p1, p2, t1, t2), L_(p2, p3, t2, t3)
            B1, B2 = L_(A1, A2, t0, t2), L_(A2, A3, t1, t3)
            out.append(L_(B1, B2, t1, t2))
    return out
SHAPE = {"h": outline("HEART"), "d": outline("DIAMOND"), "s": outline("SPADE"), "c": outline("CLUB")}
SHAPE = {k: [smooth(q) for q in v] for k, v in SHAPE.items()}

# One colour a suit, the same on every card: its top and its foot.
TWO = {"s": ((38, 42, 54), (12, 14, 20)), "c": ((38, 42, 54), (12, 14, 20)), "h": ((232, 34, 52), (186, 10, 34)), "d": ((232, 34, 52), (186, 10, 34))}
FOUR = {**TWO, "c": ((20, 146, 72), (6, 102, 46)), "d": ((40, 116, 238), (14, 76, 192))}

def font(name, px): return ImageFont.truetype(F + name, int(px))

@functools.lru_cache(None)
def art(key):
    m = Image.open(R29 + f"{key}.png").convert("RGBA")
    return m.crop(m.getchannel("A").point(lambda v: 255 if v > 20 else 0).getbbox())

def suit_mask(s, px, flip=False):
    k = 4
    n = int(px * k)
    m = Image.new("L", (n, n), 0)
    d = ImageDraw.Draw(m)
    f = -1 if flip else 1
    for part in SHAPE[s]:
        d.polygon([((x + 0.5) * n, (y * f + 0.5) * n) for x, y in part], fill=255)
    return m.resize((int(px), int(px)), Image.LANCZOS)

def grad(size, a, b):
    w, h = size
    y = np.linspace(0, 1, h)[:, None, None]
    g = np.broadcast_to(np.array(a, np.float32) * (1 - y) + np.array(b, np.float32) * y, (h, w, 3))
    return Image.fromarray(g.astype(np.uint8), "RGB").convert("RGBA")

def lay(im, mask, x, y, inks, enamel=0.0):
    x, y = round(x), round(y)
    pic = grad(mask.size, *inks)
    if enamel:
        # A soft light on its upper left, a darker edge: enamel, not a sticker.
        m = np.asarray(mask, np.float32) / 255
        inner = np.asarray(mask.filter(ImageFilter.GaussianBlur(mask.width * 0.035)), np.float32) / 255
        a = np.asarray(pic, np.float32).copy()
        up = np.roll(np.roll(inner, int(mask.width * 0.02), 0), int(mask.width * 0.02), 1)
        light = np.clip(inner - up, -1, 1)
        a[..., :3] = np.clip(a[..., :3] * (1 + 0.0 * light[..., None]) + 255 * 0.55 * enamel * np.clip(light, 0, 1)[..., None] - 255 * 0.35 * enamel * np.clip(-light, 0, 1)[..., None], 0, 255)
        pic = Image.fromarray(a.astype(np.uint8), "RGBA")
    im.paste(pic, (x, y), mask)

def enamel(im, s, px, x, y, inks, rim=0.010):
    q = suit_mask(s, px)
    e = Image.new("L", (W, H), 0); e.paste(q, (round(x), round(y)))
    k = max(3, int(rim * W) * 2 + 1)
    out = e.filter(ImageFilter.MaxFilter(k)).filter(ImageFilter.GaussianBlur(0.9))
    sh = out.filter(ImageFilter.GaussianBlur(9))
    im.paste(Image.new("RGBA", (W, H), (70, 44, 24, 255)), (0, 7), sh.point(lambda v: int(v * 0.36)))
    im.paste(Image.new("RGBA", (W, H), (120, 78, 22, 255)), (0, 0), out.filter(ImageFilter.MaxFilter(3)).point(lambda v: int(v * 0.55)))
    im.paste(GOLD, (0, 0), out)
    lay(im, q, x, y, inks, enamel=0.55)

def text_mask(text, face, px, squeeze=None, track=0):
    f = font(face, px)
    if track:
        ws = [f.getbbox(c) for c in text]
        w = sum(b[2] - b[0] for b in ws) + track * (len(text) - 1)
        h0 = min(b[1] for b in ws); h1 = max(b[3] for b in ws)
        m = Image.new("L", (int(w) + 8, h1 - h0 + 8), 0)
        d = ImageDraw.Draw(m); x = 4
        for c, b in zip(text, ws):
            d.text((x - b[0], 4 - h0), c, font=f, fill=255); x += b[2] - b[0] + track
    else:
        b = f.getbbox(text)
        m = Image.new("L", (b[2] - b[0] + 8, b[3] - b[1] + 8), 0)
        ImageDraw.Draw(m).text((4 - b[0], 4 - b[1]), text, font=f, fill=255)
    m = m.crop(m.getbbox())
    if squeeze and m.width > squeeze:
        m = m.resize((round(squeeze), m.height), Image.LANCZOS)
    return m

def stock():
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    v = y / H
    a = np.array([1.0, 0.998, 0.990]) * (1 - v[..., None]) + np.array([0.962, 0.950, 0.925]) * v[..., None]
    # (linen, so fine it's only felt)
    a = a * (1 + 0.006 * np.sin(x * 2 * math.pi / 5) + 0.006 * np.sin(y * 2 * math.pi / 5))[..., None]
    return Image.fromarray(np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8), "RGB").convert("RGBA")

def ring(o, w, r):
    a = Image.new("L", (W * 3, H * 3), 0)
    d = ImageDraw.Draw(a)
    o, w, r = o * 3, w * 3, r * 3
    d.rounded_rectangle((o, o, W * 3 - 1 - o, H * 3 - 1 - o), r, fill=255)
    d.rounded_rectangle((o + w, o + w, W * 3 - 1 - o - w, H * 3 - 1 - o - w), max(r - w, 0), fill=0)
    return a.resize((W, H), Image.LANCZOS)

def gold():
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    t = ((y / H) * 1.15 + (x / W) * 0.55) % 1.0
    stops = [(0.0, (0.99, 0.90, 0.62)), (0.16, (0.85, 0.62, 0.24)), (0.34, (0.98, 0.86, 0.52)), (0.52, (0.70, 0.46, 0.14)), (0.70, (0.96, 0.80, 0.42)), (0.86, (0.78, 0.55, 0.20)), (1.0, (0.99, 0.90, 0.62))]
    out = np.zeros(t.shape + (3,), np.float32) + np.array(stops[0][1], np.float32)
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        k = np.clip((t - a) / (b - a), 0, 1)[..., None]
        out = out * (1 - k) + np.array(cb, np.float32) * k
    return Image.fromarray((out * 255).astype(np.uint8), "RGB").convert("RGBA")
GOLD = gold()

def frame(im, wide=0.018, inset=0.018):
    R = 0.09 * W
    o, w = inset * W, wide * W
    im.paste(Image.new("RGBA", (W, H), (96, 62, 16, 255)), (0, 0), ring(o - 1, w + 2, R - o).point(lambda v: int(v * 0.6)))
    im.paste(GOLD, (0, 0), ring(o, w, R - o))
    return im

def rounded(im):
    k = 4
    m = Image.new("L", (W * k, H * k), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, W * k - 1, H * k - 1), 0.09 * W * k, fill=255)
    im.putalpha(m.resize((W, H), Image.LANCZOS))
    return im

# The rank's height, the most it's wide, where it is; the suit under it.
def corner(im, r, s, inks, big, face="ArchivoBlack-Regular.ttf", halo=False, x0=0.075, y0=0.060, cap=0.250, wide=0.335, pip=0.285, gap=0.030):
    text = "10" if r == "T" else r
    use = "Anton-Regular.ttf" if text == "10" else face
    f = font(use, 1000); b = f.getbbox("0" if text == "10" else "K"); px = cap * H * 1000 / (b[3] - b[1])
    m = text_mask(text, use, px, squeeze=wide * W * (1.04 if text == "10" else 1.0))
    # (every rank centred on one line down, as on a printed card)
    cx = (x0 + wide / 2) * W
    x, y = cx - m.width / 2, y0 * H
    q = suit_mask(s, pip * W)
    qx, qy = cx - q.width / 2, y0 * H + cap * H + gap * H - pip * W * 0.03
    if halo:
        e = Image.new("L", (W, H), 0)
        e.paste(m, (round(x), round(y))); e2 = Image.new("L", (W, H), 0); e2.paste(q, (round(qx), round(qy)))
        e = Image.fromarray(np.maximum(np.asarray(e), np.asarray(e2)))
        k = 9
        e = e.filter(ImageFilter.MaxFilter(k * 2 + 1)).filter(ImageFilter.GaussianBlur(3.0))
        im.paste(Image.new("RGBA", (W, H), (255, 253, 248, 255)), (0, 0), e.point(lambda v: int(v * 0.96)))
    lay(im, m, x, y, inks)
    lay(im, q, qx, qy, inks)

# How tall each royal's drawn (in card heights), where its right edge comes (in card widths) and how far down its top.
FRAMED = {"Ks": (0.86, 1.05, 0.150), "Qs": (0.86, 1.10, 0.140), "Js": (0.86, 1.08, 0.150), "Kh": (0.84, 1.10, 0.150), "Qh": (0.86, 1.06, 0.140), "Jh": (0.86, 1.05, 0.145),
          "Kd": (0.86, 1.07, 0.140), "Qd": (0.88, 1.04, 0.130), "Jd": (0.86, 1.03, 0.145), "Kc": (0.86, 1.13, 0.140), "Qc": (0.86, 1.09, 0.145), "Jc": (0.84, 1.09, 0.150)}

# Double-ended, between the two: how tall (in card heights), -, how far down its top, and where its middle is across.
DOUBLE = {"Ks": (0.66, 0, 0.070, 0.60), "Qs": (0.66, 0, 0.060, 0.62), "Js": (0.66, 0, 0.075, 0.62), "Kh": (0.66, 0, 0.065, 0.62), "Qh": (0.67, 0, 0.060, 0.62), "Jh": (0.67, 0, 0.065, 0.60),
          "Kd": (0.66, 0, 0.060, 0.62), "Qd": (0.68, 0, 0.055, 0.62), "Jd": (0.66, 0, 0.070, 0.63), "Kc": (0.66, 0, 0.060, 0.61), "Qc": (0.66, 0, 0.065, 0.62), "Jc": (0.65, 0, 0.070, 0.64)}

L, C, R_, T, B, M = 0.395, 0.5, 0.605, 0.128, 0.872, 0.5
U = T + (B - T) / 3; DN = 1 - U; UP = (T + M) / 2; TU = (T + U) / 2
PIPS = {2: [(C, T), (C, B)], 3: [(C, T), (C, M), (C, B)], 4: [(L, T), (R_, T), (L, B), (R_, B)], 5: [(L, T), (R_, T), (C, M), (L, B), (R_, B)],
        6: [(L, T), (R_, T), (L, M), (R_, M), (L, B), (R_, B)], 7: [(L, T), (R_, T), (C, UP), (L, M), (R_, M), (L, B), (R_, B)],
        8: [(L, T), (R_, T), (C, UP), (L, M), (R_, M), (C, 1 - UP), (L, B), (R_, B)], 9: [(L, T), (R_, T), (L, U), (R_, U), (C, M), (L, DN), (R_, DN), (L, B), (R_, B)],
        10: [(L, T), (R_, T), (C, TU), (L, U), (R_, U), (L, DN), (R_, DN), (C, 1 - TU), (L, B), (R_, B)]}

def tint(im, inks, cx, cy, far, k):
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    d = np.hypot((x / W - cx), (y / H - cy) * H / W)
    a = (np.clip(1 - d / far, 0, 1) ** 1.4 * k)[..., None]
    base = np.asarray(im.convert("RGB"), np.float32)
    c = np.array(inks[0], np.float32)
    return Image.fromarray(np.clip(base * (1 - a) + (base * c / 255) * a, 0, 255).astype(np.uint8), "RGB").convert("RGBA")

def inside(im, ground, inset=0.036):
    k = 3
    m = Image.new("L", (W * k, H * k), 0)
    o = inset * W * k
    ImageDraw.Draw(m).rounded_rectangle((o, o, W * k - 1 - o, H * k - 1 - o), (0.09 - inset) * W * k, fill=255)
    return Image.composite(im, ground, m.resize((W, H), Image.LANCZOS))

def picture(im, p, h, cx, cy, shade=110, flip=True):
    w = h * p.width / p.height
    q = p.resize((round(w), round(h)), Image.LANCZOS)
    if flip: q = q.transpose(Image.FLIP_LEFT_RIGHT)
    x, y = round(cx - w / 2), round(cy - h / 2)
    s = Image.new("RGBA", im.size, (0, 0, 0, 0))
    s.paste(Image.new("RGBA", q.size, (60, 40, 30, shade)), (x, y + 6), q.getchannel("A").point(lambda v: v * shade // 255))
    im.alpha_composite(s.filter(ImageFilter.GaussianBlur(10)))
    l = Image.new("RGBA", im.size, (0, 0, 0, 0)); l.paste(q, (x, y)); im.alpha_composite(l)

def card(code, look, four=True):
    r, s = code[0], code[1]
    inks = (FOUR if four else TWO)[s]
    im = stock(); ground = im.copy()
    if look == "a":
        # One big flat suit, the rank fat beside it; a royal stands where the suit would, on the same white.
        if r in "JQK":
            im = tint(im, inks, 0.62, 0.52, 0.75, 0.34)
            tall, right, top = FRAMED[r + s]
            p = art((r + s).lower()); h = tall * H; w = h * p.width / p.height
            picture(im, p, h, right * W - w / 2, top * H + h / 2)
            im = inside(im, ground)
            corner(im, r, s, inks, True, halo=True)
        else:
            px = {"h": 0.60, "d": 0.70, "s": 0.62, "c": 0.62}[s] * W
            right = {"h": 0.985, "d": 0.865, "s": 0.965, "c": 0.950}[s]
            enamel(im, s, px, 0.930 * W - px * right, 0.950 * H - px * 0.975, inks)
            corner(im, r, s, inks, True)
    elif look in ("c", "d"):
        # Between the two: A's fat corner; B's pips (c), or A's one big suit (d); and B's royals, both ways up, each half moved
        # over to its own side so that the corners are clear.
        k = dict(cap=0.236, wide=0.315, pip=0.268, x0=0.066, y0=0.056, gap=0.026)
        if r in "JQK":
            p = art((r + s).lower())
            tall, right, top, over = DOUBLE[r + s]
            h = tall * H
            tmp = tint(im, inks, 0.5, 0.5, 0.9, 0.24)
            picture(tmp, p, h, over * W, top * H + h / 2, shade=80)
            y, x = np.mgrid[0:H, 0:W].astype(np.float32)
            up = ((y / H - 0.5) < -(x / W - 0.5) * 0.20)
            a = np.asarray(tmp.convert("RGB")); b = a[::-1, ::-1]
            im = Image.fromarray(np.where(up[..., None], a, b), "RGB").convert("RGBA")
            big_ = im.resize((W * 2, H * 2), Image.LANCZOS)
            ImageDraw.Draw(big_).line([(0, (0.5 + 0.10) * H * 2), (W * 2, (0.5 - 0.10) * H * 2)], fill=(201, 152, 62, 255), width=11)
            im = big_.resize((W, H), Image.LANCZOS)
            im = inside(im, ground)
            corner(im, r, s, inks, True, halo=True, **k)
            # (the other corner, turned round, as a printed card has it)
            c = stock(); cc = c.copy(); corner(cc, r, s, inks, True, halo=False, **k)
            diff = np.abs(np.asarray(cc.convert("RGB"), np.int16) - np.asarray(c.convert("RGB"), np.int16)).max(-1)
            m = Image.fromarray(np.clip(diff * 6, 0, 255).astype(np.uint8)).transpose(Image.ROTATE_180)
            e = m.filter(ImageFilter.MaxFilter(19)).filter(ImageFilter.GaussianBlur(3))
            im.paste(Image.new("RGBA", (W, H), (255, 253, 248, 255)), (0, 0), e.point(lambda v: int(v * 0.96)))
            im.paste(cc.transpose(Image.ROTATE_180), (0, 0), m)
        elif look == "d" or r == "A":
            px = {"h": 0.60, "d": 0.70, "s": 0.62, "c": 0.62}[s] * W
            right = {"h": 0.985, "d": 0.865, "s": 0.965, "c": 0.950}[s]
            enamel(im, s, px, 0.930 * W - px * right, 0.950 * H - px * 0.975, inks)
            corner(im, r, s, inks, True, **k)
        else:
            n = 10 if r == "T" else int(r)
            z = (0.192 if n < 9 else 0.178) * W
            lx, mx, rx = 0.545, 0.690, 0.835
            t_, b_ = 0.145, 0.855
            u_ = t_ + (b_ - t_) / 3
            at_ = {"L": lx, "C": mx, "R": rx}
            for px_, py in PIPS[n]:
                q = suit_mask(s, z, flip=py > 0.5)
                cx = lx if px_ < 0.45 else rx if px_ > 0.55 else mx
                cy = 0.5 + (py - 0.5) * (b_ - t_) / (0.872 - 0.128)
                lay(im, q, cx * W - z / 2, cy * H - z / 2, inks)
            corner(im, r, s, inks, True, **k)
    elif look == "b":
        # A casino's jumbo cards: rank and suit in two corners, the pips or a royal, both ways up, between them.
        k = dict(cap=0.208, wide=0.245, pip=0.212, x0=0.056, y0=0.050, gap=0.020)
        if r in "JQK":
            p = art((r + s).lower())
            half = Image.new("RGBA", (W, H), (0, 0, 0, 0))
            tall, right, top = FRAMED[r + s]
            h = 0.66 * H; w = h * p.width / p.height
            tmp = tint(im, inks, 0.5, 0.5, 0.9, 0.26)
            picture(tmp, p, h, 0.5 * W, 0.075 * H + h / 2, shade=80)
            y, x = np.mgrid[0:H, 0:W].astype(np.float32)
            up = ((y / H - 0.5) < -(x / W - 0.5) * 0.16)
            a = np.asarray(tmp.convert("RGB")); b = a[::-1, ::-1]
            im = Image.fromarray(np.where(up[..., None], a, b), "RGB").convert("RGBA")
            ImageDraw.Draw(im).line([(0.0 * W, (0.5 + 0.08) * H), (1.0 * W, (0.5 - 0.08) * H)], fill=(201, 152, 62, 255), width=6)
            im = inside(im, ground)
        else:
            if r == "A":
                enamel(im, s, 0.50 * W, 0.25 * W, 0.5 * H - 0.25 * W, inks)
            else:
                n = 10 if r == "T" else int(r)
                z = 0.155 * W
                for px_, py in PIPS[n]:
                    q = suit_mask(s, z, flip=py > 0.5)
                    lay(im, q, px_ * W - z / 2, py * H - z / 2, inks)
        corner(im, r, s, inks, True, halo=r in "JQK", **k)
        t = im.transpose(Image.ROTATE_180)
        lo = Image.new("L", (W, H), 0)
        ImageDraw.Draw(lo).rectangle((0.66 * W, 0.62 * H, W, H), fill=255)
        if r in "JQKA" or True:
            c = stock(); cc = c.copy(); corner(cc, r, s, inks, True, halo=False, **k)
            diff = np.abs(np.asarray(cc.convert("RGB"), np.int16) - np.asarray(c.convert("RGB"), np.int16)).max(-1)
            m = Image.fromarray(np.clip(diff * 6, 0, 255).astype(np.uint8)).transpose(Image.ROTATE_180)
            if r in "JQK":
                e = m.filter(ImageFilter.MaxFilter(19)).filter(ImageFilter.GaussianBlur(3))
                im.paste(Image.new("RGBA", (W, H), (255, 253, 248, 255)), (0, 0), e.point(lambda v: int(v * 0.96)))
            im.paste(cc.transpose(Image.ROTATE_180), (0, 0), m)
    return rounded(frame(im))

def put(t, c, x, y, w):
    h = round(w * H / W)
    p = c.resize((round(w), h), Image.LANCZOS)
    s = Image.new("RGBA", t.size, (0, 0, 0, 0))
    s.paste(Image.new("RGBA", p.size, (0, 0, 0, 130)), (round(x), round(y) + 5), p.getchannel("A").point(lambda v: v * 130 // 255))
    t.alpha_composite(s.filter(ImageFilter.GaussianBlur(5)))
    t.alpha_composite(p, (round(x), round(y)))

if __name__ == "__main__":
    what = sys.argv[1]
    if what == "sheet":
        look, out, w = sys.argv[2], sys.argv[3], int(sys.argv[4])
        codes = sys.argv[5].split(","); cols = int(sys.argv[6]) if len(sys.argv) > 6 else 6
        h = round(w * H / W); rows = (len(codes) + cols - 1) // cols
        S = Image.new("RGBA", (cols * (w + 16) + 16, rows * (h + 16) + 16), (16, 60, 130, 255))
        for i, c in enumerate(codes):
            put(S, card(c, look, "2" not in sys.argv[7:]), 16 + (i % cols) * (w + 16), 16 + (i // cols) * (h + 16), w)
        S.convert("RGB").save(D + out); print(S.size)
    if what == "his":
        # His own hand, on his own picture: each card where it is there.
        look, out = sys.argv[2], sys.argv[3]
        t = Image.open(D + "his.png").convert("RGBA")
        for code, x, y, w in [("7h", 141.5, 320, 220), ("Ah", 391, 320, 220), ("8h", 641, 320, 220), ("Jc", 879, 714, 242), ("6c", 1052, 714, 243)]:
            put(t, card(code, look), x, y, w)
        t.convert("RGB").save(D + out)
    if what == "small":
        # The small ones: what a bot turns over in its seat, and a board, on the other picture of a table.
        look, out = sys.argv[2], sys.argv[3]
        t = Image.open("C:/Users/mikej/pyr-lab/cards29/table-crop.png").convert("RGBA")
        for i, c in enumerate("Tc,Jd,9h,Qc,As".split(",")):
            put(t, card(c, look), 357 + 179.25 * i, 477, 157)
        for c, x, y, w in [("7d", 860, 120, 71), ("7s", 904.5, 120, 71), ("Kh", 678, 820, 109), ("Kc", 796, 820, 109)]:
            put(t, card(c, look), x, y, w)
        t.convert("RGB").save(D + out)
