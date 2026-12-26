# bake.py: Sharp's pieces for Pyr -> out/*.webp ("put": into crates/app/assets/cards/sharp as well)
#   blank: a card with nothing on it; ace-<suit>: one big suit (d4, c4: in a deck of four colours); <j|q|k><suit>: a royal, both ways up (jd4..: in blue);
#   ranks-<ink>: 2 to A side by side; suits: h d s c d4 c4 side by side; ranks-edge, suits-edge: what's white round a royal's corner (J Q K; h d s c)
import sys, os, shutil
what = sys.argv[1:]; sys.argv = ["x", "none"]
sys.path.insert(0, "C:/Users/mikej/pyr-lab/cards31")
import keen
from keen import W, H, FOUR, TWO, stock, frame, rounded, enamel, tint, picture, inside, suit_mask, text_mask, font, lay, D, DOUBLE, art
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
O = D + "out/"; os.makedirs(O, exist_ok=True)
K = 520 / W
def keep(im, name, q=90):
    im = im.resize((round(im.width * K), round(im.height * K)), Image.LANCZOS)
    im.save(O + name + ".webp", quality=q, method=6, alpha_quality=95); print(name, im.size, os.path.getsize(O + name + ".webp") // 1024, "KB", flush=True)
def blue(k):
    m = Image.open(D + "raw/" + k + "4.png").convert("RGBA")
    return m.crop(m.getchannel("A").point(lambda v: 255 if v > 20 else 0).getbbox())

keep(rounded(frame(stock())), "blank", 92)
for s, inks in [("h", TWO["h"]), ("d", TWO["d"]), ("s", TWO["s"]), ("c", TWO["c"]), ("d4", FOUR["d"]), ("c4", FOUR["c"])]:
    im = stock(); t = s[0]
    px = {"h": 0.60, "d": 0.70, "s": 0.62, "c": 0.62}[t] * W
    right = {"h": 0.985, "d": 0.865, "s": 0.965, "c": 0.950}[t]
    enamel(im, t, px, 0.930 * W - px * right, 0.950 * H - px * 0.975, inks)
    keep(rounded(frame(im)), "ace-" + s, 92)
# What a royal's white is warmed with: its house's own colour (a club's green, whatever the corner's ink).
HOUSE = {"h": TWO["h"], "d": ((214, 150, 40), (160, 100, 20)), "s": ((60, 78, 130), (30, 40, 70)), "c": FOUR["c"], "d4": FOUR["d"]}
for r in "jqk":
    for s in ("h", "d", "s", "c", "d4"):
        t = s[0]; ground = stock()
        tall, _, top, over = DOUBLE[r.upper() + t]
        p = blue(r + "d") if s == "d4" else art(r + t)
        h = tall * H
        tmp = tint(ground.copy(), HOUSE[s], 0.5, 0.5, 0.9, 0.24)
        picture(tmp, p, h, over * W, top * H + h / 2, shade=80)
        y, x = np.mgrid[0:H, 0:W].astype(np.float32)
        up = ((y / H - 0.5) < -(x / W - 0.5) * 0.20)
        a = np.asarray(tmp.convert("RGB")); b = a[::-1, ::-1]
        im = Image.fromarray(np.where(up[..., None], a, b), "RGB").convert("RGBA")
        big = im.resize((W * 2, H * 2), Image.LANCZOS)
        ImageDraw.Draw(big).line([(0, (0.5 + 0.10) * H * 2), (W * 2, (0.5 - 0.10) * H * 2)], fill=(201, 152, 62, 255), width=11)
        keep(rounded(frame(inside(big.resize((W, H), Image.LANCZOS), ground))), r + s, 90)

# The corner, as `keen.corner` has it (cap 0.236 of a card's height, 0.315 of its width across): each rank in a cell 0.36 of a width by 0.46, its top 0.025
# down; each suit in the middle of one 0.31 square, 0.268 across.
CW, CH, C2 = round(0.36 * W), round(0.46 * W), round(0.31 * W)
CAP, WIDE, PIP = 0.236 * H, 0.315 * W, 0.268 * W
def rank(text):
    use = "Anton-Regular.ttf" if text == "10" else "ArchivoBlack-Regular.ttf"
    f = font(use, 1000); b = f.getbbox("0" if text == "10" else "K"); px = CAP * 1000 / (b[3] - b[1])
    # (A Q's tail is under the line the others stand on: a little smaller, and it's clear of the suit.)
    if text == "Q": px *= 0.90
    return text_mask(text, use, px, squeeze=WIDE * (1.04 if text == "10" else 1.0))
def cells(masks, cw, ch, top, inks, edge=False):
    S = Image.new("RGBA", (cw * len(masks), ch), (0, 0, 0, 0))
    for i, m in enumerate(masks):
        a = Image.new("L", (cw, ch), 0)
        a.paste(m, (round(cw / 2 - m.width / 2), round(top if top is not None else ch / 2 - m.height / 2)))
        if edge:
            a = a.filter(ImageFilter.MaxFilter(19)).filter(ImageFilter.GaussianBlur(3.0)).point(lambda v: int(v * 0.96))
            c = Image.new("RGBA", (cw, ch), (255, 253, 248, 0)); c.putalpha(a)
        else:
            ink = inks[i] if isinstance(inks, list) else inks
            c = Image.new("RGBA", (cw, ch), ink[1] + (0,))
            y0 = round(top if top is not None else ch / 2 - m.height / 2)
            col = np.zeros((ch, cw, 3), np.float32); t = np.clip((np.arange(ch) - y0) / max(m.height, 1), 0, 1)[:, None, None]
            col[:] = np.array(ink[0], np.float32) * (1 - t) + np.array(ink[1], np.float32) * t
            c = Image.fromarray(col.astype(np.uint8), "RGB").convert("RGBA"); c.putalpha(a)
        S.paste(c, (i * cw, 0))
    return S
RANKS = [str(n) for n in range(2, 11)] + list("JQKA")
for name, inks in [("red", TWO["h"]), ("black", TWO["s"]), ("green", FOUR["c"]), ("blue", FOUR["d"])]:
    keep(cells([rank(t) for t in RANKS], CW, CH, 0.025 * W, inks), "ranks-" + name, 92)
keep(cells([rank(t) for t in "JQK"], CW, CH, 0.025 * W, None, True), "ranks-edge", 92)
q = lambda s: suit_mask(s, PIP)
keep(cells([q(s) for s in "hdscdc"], C2, C2, None, [TWO["h"], TWO["d"], TWO["s"], TWO["c"], FOUR["d"], FOUR["c"]]), "suits", 92)
keep(cells([q(s) for s in "hdsc"], C2, C2, None, None, True), "suits-edge", 92)
print(sum(os.path.getsize(O + f) for f in os.listdir(O)) // 1024, "KB in all")
if "put" in what:
    T = "C:/Users/mikej/Pyr/crates/app/assets/cards/sharp/"; os.makedirs(T, exist_ok=True)
    for f in os.listdir(O): shutil.copyfile(O + f, T + f)
    print("put")
