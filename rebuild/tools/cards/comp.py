# comp.py: looks for the new deck, composed from the same pieces, on the real table at his screen's scale.
import sys, math, functools
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops

D = "C:/Users/mikej/pyr-lab/cards29/"
F = "C:/Users/mikej/Pyr/crates/app/assets/fonts/display/"
W, H = 640, 896
Image.MAX_IMAGE_PIXELS = None

SUITS = "cdhs"
RANKS = "23456789TJQKA"
GLOW = {"h": (255, 92, 40), "d": (255, 190, 70), "s": (90, 150, 255), "c": (90, 220, 110)}


def font(name, px):
    return ImageFont.truetype(F + name, px)


@functools.lru_cache(None)
def art(key):
    m = Image.open(D + f"raw/{key}.png").convert("RGBA")
    return m.crop(m.getchannel("A").point(lambda v: 255 if v > 20 else 0).getbbox())


@functools.lru_cache(None)
def gem(key):
    m = Image.open(D + f"gems/{key}.png").convert("RGBA")
    return m.crop(m.getchannel("A").getbbox())


def mask_round(w, h, r):
    k = 4
    m = Image.new("L", (w * k, h * k), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, w * k - 1, h * k - 1), r * k, fill=255)
    return m.resize((w, h), Image.LANCZOS)


def grid():
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    return x / W, y / H


def img(a):
    return Image.fromarray(np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8), "RGB").convert("RGBA")


def gold(y, x=0.0):
    """Gold foil at a place: bands of light across it."""
    t = (y * 1.15 + x * 0.55) % 1.0
    stops = [(0.0, (0.99, 0.90, 0.62)), (0.16, (0.85, 0.62, 0.24)), (0.34, (0.98, 0.86, 0.52)), (0.52, (0.70, 0.46, 0.14)), (0.70, (0.96, 0.80, 0.42)), (0.86, (0.78, 0.55, 0.20)), (1.0, (0.99, 0.90, 0.62))]
    out = np.zeros(np.shape(t) + (3,), np.float32) + np.array(stops[0][1], np.float32)
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        k = np.clip((t - a) / (b - a), 0, 1)[..., None]
        out = out * (1 - k) + np.array(cb, np.float32) * k
    return out


def stock(kind, suit):
    x, y = grid()
    r = np.hypot((x - 0.5) / 0.62, (y - 0.47) / 0.66)
    if kind == "ivory":
        a = np.array([1.0, 0.992, 0.968], np.float32) * (1 - y[..., None]) + np.array([0.955, 0.922, 0.858], np.float32) * y[..., None]
        a *= (1 - 0.10 * np.clip(r - 0.55, 0, 1) ** 1.5)[..., None]
        px, py = x * W, y * H
        a *= (1 + 0.010 * np.sin(px * 2 * math.pi / 5) * 0.6 + 0.010 * np.sin(py * 2 * math.pi / 5) * 0.6)[..., None]
    else:
        g = np.array(GLOW[suit], np.float32) / 255
        a = np.array([0.100, 0.075, 0.090], np.float32) * (1 - y[..., None]) + np.array([0.036, 0.026, 0.034], np.float32) * y[..., None]
        a = a + g * (0.20 * np.clip(1 - r, 0, 1) ** 1.3)[..., None]
        # (a long soft light across the lacquer)
        s = np.clip(1 - np.abs((x + 0.62 * y) - 0.42) / 0.20, 0, 1) ** 2
        a = a + 0.035 * s[..., None]
    return img(a)


def frame(im, kind, band=0.026, inset=0.022):
    """The gold round a card: a band, a dark line on each side of it, a fine line inside with a stud at each corner."""
    x, y = grid()
    foil = img(gold(y, x))
    def ring(o, w, r):
        a = Image.new("L", (W * 3, H * 3), 0)
        d = ImageDraw.Draw(a)
        o, w, r = o * 3, w * 3, r * 3
        d.rounded_rectangle((o, o, W * 3 - 1 - o, H * 3 - 1 - o), r, fill=255)
        d.rounded_rectangle((o + w, o + w, W * 3 - 1 - o - w, H * 3 - 1 - o - w), max(r - w, 0), fill=0)
        return a.resize((W, H), Image.LANCZOS)
    R = 0.09 * W
    o, w = inset * W, band * W
    dark = Image.new("RGBA", (W, H), (60, 34, 8, 255))
    im.paste(dark, (0, 0), ring(o - 1.5, w + 3, R - o).point(lambda v: int(v * (0.55 if kind == "ivory" else 0.9))))
    im.paste(foil, (0, 0), ring(o, w, R - o))
    # (light along its outer edge, dark along its inner one: it stands up)
    im.paste(Image.new("RGBA", (W, H), (255, 250, 225, 255)), (0, 0), ring(o, max(w * 0.16, 1.2), R - o).point(lambda v: int(v * 0.65)))
    im.paste(Image.new("RGBA", (W, H), (90, 50, 8, 255)), (0, 0), ring(o + w * 0.84, max(w * 0.16, 1.2), max(R - o - w * 0.84, 1)).point(lambda v: int(v * 0.55)))
    return im


def paste(im, pic, cx, cy, w=None, h=None, flip=False, rot=False, shade=None, opacity=1.0):
    k = (w / pic.width) if w else (h / pic.height)
    p = pic.resize((max(1, round(pic.width * k)), max(1, round(pic.height * k))), Image.LANCZOS)
    if flip:
        p = p.transpose(Image.FLIP_LEFT_RIGHT)
    if rot:
        p = p.transpose(Image.ROTATE_180)
    if opacity < 1:
        p.putalpha(p.getchannel("A").point(lambda v: int(v * opacity)))
    x, y = round(cx - p.width / 2), round(cy - p.height / 2)
    lay = Image.new("RGBA", im.size, (0, 0, 0, 0))
    if shade:
        dx, blur, col = shade
        s = Image.new("RGBA", im.size, (0, 0, 0, 0))
        s.paste(Image.new("RGBA", p.size, col), (x, y + dx), p.getchannel("A").point(lambda v: v * col[3] // 255))
        im.alpha_composite(s.filter(ImageFilter.GaussianBlur(blur)))
    lay.paste(p, (x, y))
    im.alpha_composite(lay)


INK = {"four": {"d": ((44, 112, 236), (10, 48, 150)), "c": ((18, 120, 54), (4, 70, 28))}, "ivory": {"h": ((222, 28, 52), (142, 4, 26)), "d": ((222, 48, 20), (158, 18, 4)), "s": ((44, 50, 66), (8, 10, 16)), "c": ((26, 72, 48), (6, 26, 16))},
       "night": {"h": ((255, 158, 148), (255, 62, 70)), "d": ((255, 190, 112), (248, 104, 30)), "s": ((255, 255, 255), (176, 196, 232)), "c": ((214, 255, 216), (104, 208, 130))}}
GEM = {"ivory": {"h": "ha", "d": "da", "s": "sa", "c": "ca"}, "night": {"h": "ha", "d": "da", "s": "sn", "c": "cn"}}


def letters(im, text, cx, top, px, inks, face="Anton-Regular.ttf", edge=None, squeeze=None):
    f = font(face, int(px))
    b = f.getbbox(text)
    w, h = b[2] - b[0], b[3] - b[1]
    m = Image.new("L", (w + 40, h + 40), 0)
    ImageDraw.Draw(m).text((20 - b[0], 20 - b[1]), text, font=f, fill=255)
    if squeeze and w > squeeze:
        m = m.resize((round((w + 40) * squeeze / w), h + 40), Image.LANCZOS)
    x, y = round(cx - m.width / 2), round(top - 20)
    if edge:
        col, wide = edge
        e = m.filter(ImageFilter.MaxFilter(wide * 2 + 1)).filter(ImageFilter.GaussianBlur(0.8))
        im.paste(Image.new("RGBA", m.size, col), (x, y), e.point(lambda v: v * col[3] // 255))
    a, b2 = inks
    yy = np.linspace(0, 1, m.height)[:, None, None]
    g = np.broadcast_to(np.array(a, np.float32) * (1 - yy) + np.array(b2, np.float32) * yy, (m.height, m.width, 3))
    im.paste(Image.fromarray(g.astype(np.uint8), "RGB").convert("RGBA"), (x, y), m)
    return h


@functools.lru_cache(None)
def big(k):
    m = Image.open(D + f"raw/g{'d4' if k == 'd' else 'c4' if k == 'c' else k}.png").convert("RGBA")
    m = m.crop(m.getchannel("A").point(lambda v: 255 if v > 20 else 0).getbbox())
    if k == "d":
        a = np.asarray(m, np.float32) / 255
        r, g, b = a[..., 0].copy(), a[..., 1].copy(), a[..., 2].copy()
        blue = np.clip((b - r) * 5.0 + 0.4, 0, 1)
        blue = np.asarray(Image.fromarray((blue * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(9)).filter(ImageFilter.GaussianBlur(3)), np.float32) / 255
        red = np.stack([np.clip(b * 1.06, 0, 1), np.clip(g * 0.44 + 0.02 * b, 0, 1), np.clip(r * 0.55 + 0.02 * b, 0, 1)], -1)
        a[..., :3] = a[..., :3] * (1 - blue[..., None]) + red * blue[..., None]
        m = Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8), "RGBA")
    if k == "c":
        # (Black, for a deck of two colours: its green put out, its gold left.)
        a = np.asarray(m, np.float32) / 255
        r, g, b = a[..., 0], a[..., 1], a[..., 2]
        green = np.clip((g - np.maximum(r, b)) * 4.0, 0, 1)
        green = np.asarray(Image.fromarray((green * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(6)), np.float32) / 255
        warm = np.clip((r - b) * 3.2, 0, 1)
        k2 = np.clip(1 - warm, 0, 1)
        l = (0.3 * r + 0.59 * g + 0.11 * b)
        dark = np.stack([l * 0.50, l * 0.62, l * 0.56], -1) + np.clip(l - 0.62, 0, 1)[..., None] * 1.1
        a[..., :3] = a[..., :3] * (1 - k2[..., None]) + dark * k2[..., None]
        m = Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8), "RGBA")
    return m


# Where the suit is in its house's crest: its middle (across, down) and the crest's height in card widths.
CREST = {"h": (0.5, 0.600, 1.10), "d": (0.5, 0.560, 1.18), "s": (0.5, 0.600, 1.12), "c": (0.5, 0.640, 1.12)}


def crest(im, s, four=False):
    fx, fy, h = CREST[s]
    m = Image.open(D + f"crest/{s}.png")
    k = h * W / m.height
    m = m.resize((round(m.width * k), round(m.height * k)), Image.LANCZOS)
    ink = {"h": (196, 120, 84), "d": (188, 142, 66), "s": (128, 134, 158), "c": (126, 142, 100)}[s]
    x, y = round(0.555 * W - fx * m.width), round(0.625 * H - fy * m.height)
    lay = Image.new("RGBA", im.size, ink + (0,))
    al = Image.new("L", im.size, 0)
    al.paste(m.getchannel("A").point(lambda v: int(v * 0.62)), (x, y))
    # (nothing of it under the rank)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    clear = np.clip((np.hypot((xx / W - 0.15) / 0.24, (yy / H - 0.17) / 0.26) - 0.85) / 0.5, 0, 1)
    al = Image.fromarray((np.asarray(al, np.float32) * clear).astype(np.uint8))
    lay.putalpha(al)
    im.alpha_composite(lay)


PIPS = {}
L, C, R_, T, B, M = 0.345, 0.5, 0.655, 0.2155, 0.7845, 0.5
U = T + (B - T) / 3
DN = 1 - U
UP = (T + M) / 2
TU = (T + U) / 2
PIPS = {2: [(C, T), (C, B)], 3: [(C, T), (C, M), (C, B)], 4: [(L, T), (R_, T), (L, B), (R_, B)], 5: [(L, T), (R_, T), (C, M), (L, B), (R_, B)],
        6: [(L, T), (R_, T), (L, M), (R_, M), (L, B), (R_, B)], 7: [(L, T), (R_, T), (C, UP), (L, M), (R_, M), (L, B), (R_, B)],
        8: [(L, T), (R_, T), (C, UP), (L, M), (R_, M), (C, 1 - UP), (L, B), (R_, B)], 9: [(L, T), (R_, T), (L, U), (R_, U), (C, M), (L, DN), (R_, DN), (L, B), (R_, B)],
        10: [(L, T), (R_, T), (C, TU), (L, U), (R_, U), (L, DN), (R_, DN), (C, 1 - TU), (L, B), (R_, B)]}

# How tall each royal's picture is drawn (in card heights), and where its right edge comes (in card widths).
FRAMED = {"Ks": (0.955, 0.985), "Qs": (0.955, 1.045), "Js": (0.945, 0.985), "Kh": (0.930, 0.985), "Qh": (0.955, 0.965), "Jh": (0.950, 0.960),
          "Kd": (0.945, 0.965), "Qd": (0.965, 0.955), "Jd": (0.950, 0.955), "Kc": (0.945, 0.985), "Qc": (0.955, 0.985), "Jc": (0.925, 0.985)}


def card(code, look, index=True):
    """`code`: "Kh", "Tc"...; `look`: ivory, night, or full (the royals and aces painted to the edge, the rest ivory)."""
    r, s = code[0], code[1]
    kind = {"ivory": "ivory", "night": "night", "full": "ivory"}[look]
    painted = look == "full" and r in "JQKA"
    ground = "night" if painted else kind
    im = stock(ground, s)
    x, y = grid()
    g = np.array(GLOW[s], np.float32) / 255
    lead = (0, 0, 0, 0)
    if r in "JQK" or (r == "A"):
        # A light behind them, and rays in it.
        cx, cy = (0.56, 0.40) if r != "A" else (0.5, 0.52)
        ang = np.arctan2((y - cy) * H, (x - cx) * W)
        far = np.hypot((x - cx) * W, (y - cy) * H) / W
        rays = 0.5 + 0.5 * np.cos(ang * 14)
        if ground == "night":
            a = np.clip(1 - far / 0.95, 0, 1) ** 1.6 * (0.44 + 0.20 * rays)
            base = np.asarray(im.convert("RGB"), np.float32) / 255
            im = img(base + g * a[..., None])
        else:
            a = np.clip(1 - far / 0.80, 0, 1) ** 1.2 * (0.46 + 0.16 * rays)
            base = np.asarray(im.convert("RGB"), np.float32) / 255
            soft = 1 - (1 - g) * 0.72
            im = img(base * (1 - a[..., None]) + base * soft * a[..., None])
    if r in "JQK":
        p = art((r + s).lower())
        # (turned round: what they hold is on the right, whole, and the corner with the rank is clear)
        tall, right = FRAMED[r + s]
        h = tall * H
        w = h * p.width / p.height
        cx = right * W - w / 2
        paste(im, p, cx, 0.065 * H + h / 2, h=h, flip=True, shade=(6, 12, (0, 0, 0, 120 if ground == "ivory" else 200)))
    elif r == "A":
        p = art("a" + s)
        paste(im, p, 0.52 * W, 0.555 * H, h=0.74 * H if s != "d" else 0.70 * H, shade=(8, 12, (0, 0, 0, 110)))
    else:
        n = 10 if r == "T" else int(r)
        if look == "full":
            # One big suit in the middle of its house's crest, that printed fine and pale.
            four = len(code) > 2
            crest(im, s, four)
            q = big(s + ("4" if four and s in "dc" else ""))
            h = {"h": 0.50, "d": 0.66, "s": 0.56, "c": 0.56}[s] * W
            paste(im, q, 0.555 * W, 0.625 * H, h=h, shade=(7, 9, (50, 28, 12, 130)))
        else:
            size = 0.205 if n < 9 else 0.185
            for px, py in PIPS[n]:
                q = gem(GEM[kind][s] + ("-round" if len(sys.argv) > 9 else ""))
                paste(im, q, (0.5 + (px - 0.5) * 1.12 + 0.045) * W, (0.5 + (py - 0.5) * 1.03 + 0.0) * H, h=size * W, rot=py > 0.5, shade=(4, 5, (40, 20, 10, 100)))
    # (what's painted stays inside the gold)
    if r in "JQKA" or look == "full":
        ground_im = stock(ground, s)
        edge = mask_round(W - 2 * round(0.044 * W), H - 2 * round(0.044 * W), round(0.05 * W))
        m = Image.new("L", (W, H), 0)
        m.paste(edge, (round(0.044 * W), round(0.044 * W)))
        im = Image.composite(im, ground_im, m)
    if not index:
        im = frame(im, "night" if painted else kind)
        im.putalpha(mask_round(W, H, round(0.09 * W)))
        return im
    # The rank and its suit, top left.
    text = "10" if r == "T" else r
    inks = INK["night" if painted or kind == "night" else "ivory"][s]
    four = len(code) > 2 and s in "dc"
    if four:
        inks = INK["four"][s] if not (painted or kind == "night") else {"d": ((150, 200, 255), (60, 130, 250)), "c": INK["night"]["c"]}[s]
    dark = painted or kind == "night"
    letters(im, text, 0.170 * W, 0.058 * H, 0.300 * W, inks, edge=((0, 0, 0, 230), 4) if dark else ((255, 253, 246, 235), 5) if r in "JQKA" else None, squeeze=0.215 * W)
    q = gem({"d": "db", "c": "cn" if dark else "cb"}[s] if four else GEM["night" if dark else "ivory"][s])
    if not dark:
        q = big(s + ("4" if four else ""))
    paste(im, q, 0.170 * W, 0.338 * H, h=0.185 * W, shade=(3, 4, (0, 0, 0, 120 if dark else 60)))
    im = frame(im, "night" if painted else kind)
    im.putalpha(mask_round(W, H, round(0.09 * W)))
    return im


def on_table(look, codes, out=None):
    t = Image.open(D + "table-crop.png").convert("RGBA")
    for i, c in enumerate(codes):
        put(t, card(c, look), 357 + 179.25 * i, 477, 157)
    return t


def put(t, c, x, y, w, turn=0.0):
    h = round(w * H / W)
    p = c.resize((w, h), Image.LANCZOS)
    s = Image.new("RGBA", t.size, (0, 0, 0, 0))
    s.paste(Image.new("RGBA", p.size, (0, 0, 0, 120)), (round(x), round(y) + 5), p.getchannel("A").point(lambda v: v * 120 // 255))
    t.alpha_composite(s.filter(ImageFilter.GaussianBlur(5)))
    t.alpha_composite(p, (round(x), round(y)))


if __name__ == "__main__":
    what = sys.argv[1]
    if what == "sheet":
        look, out, w = sys.argv[2], sys.argv[3], int(sys.argv[4])
        codes = sys.argv[5].split(",")
        cols = int(sys.argv[6]) if len(sys.argv) > 6 else 6
        h = round(w * H / W)
        rows = (len(codes) + cols - 1) // cols
        S = Image.new("RGBA", (cols * (w + 16) + 16, rows * (h + 16) + 16), (16, 84, 52, 255))
        for i, c in enumerate(codes):
            put(S, card(c, look), 16 + (i % cols) * (w + 16), 16 + (i // cols) * (h + 16), w)
        S.convert("RGB").save(D + out)
        print(S.size)
    elif what == "table":
        look, out = sys.argv[2], sys.argv[3]
        on_table(look, sys.argv[4].split(",")).convert("RGB").save(D + out)
