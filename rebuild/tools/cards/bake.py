# bake.py: the deck's pieces for Pyr -> out/*.webp (and copied into crates/app/assets/cards/deck with "put")
#   face-<rank><suit>: a royal or an ace, all but its corner; num-<suit>: a number card's, all but its corner; ranks-<ink>: the ranks, side by
#   side (2 to 10 on ivory; J Q K A on dark); suits: the corner's suits, side by side (on ivory: h d s c d4 c4; on dark: h d s c d4)
import sys, os, shutil
sys.argv = ["x", "none"] + sys.argv[1:]
sys.path.insert(0, "C:/Users/mikej/pyr-lab/cards29")
import comp
from comp import W, H, INK, letters, big, gem, paste, GEM
from PIL import Image

O = comp.D + "out/"
os.makedirs(O, exist_ok=True)
K = 520 / W            # the cards' width in the picture kept: 520 by 728
size = lambda n: round(n * K)


def keep(im, name, q=90):
    im = im.resize((size(im.width), size(im.height)), Image.LANCZOS)
    im.save(O + name + ".webp", quality=q, method=6, alpha_quality=95)
    print(name, im.size, os.path.getsize(O + name + ".webp") // 1024, "KB")


for r in "JQKA":
    for s in "hdsc":
        keep(comp.card(r + s, "full", index=False), f"face-{r.lower()}{s}", 88)
for s in ("h", "d", "s", "c", "d4", "c4"):
    keep(comp.card("5" + s, "full", index=False), "num-" + s, 90)

# A rank's cell: 0.27 of a card across, 0.31 of one's width down (a Q has a tail); its glyph's top 0.012 down in it, its middle in the middle.
CW, CH = round(0.27 * W), round(0.31 * W)
def ranks(texts, inks, edge):
    S = Image.new("RGBA", (CW * len(texts), CH), (0, 0, 0, 0))
    for i, t in enumerate(texts):
        c = Image.new("RGBA", (CW, CH), (0, 0, 0, 0))
        base = Image.new("RGBA", (CW, CH), inks[1] + (0,))
        c = base
        # (letters() pastes over what's there: on nothing, so its own mask is its alpha)
        lay = Image.new("RGBA", (CW, CH), (0, 0, 0, 0))
        put(lay, t, inks, edge)
        S.paste(lay, (i * CW, 0))
    return S


def put(im, text, inks, edge):
    from PIL import ImageDraw, ImageFilter
    import numpy as np
    f = comp.font("Anton-Regular.ttf", int(0.300 * W))
    b = f.getbbox(text)
    w, h = b[2] - b[0], b[3] - b[1]
    m = Image.new("L", (w + 40, h + 40), 0)
    ImageDraw.Draw(m).text((20 - b[0], 20 - b[1]), text, font=f, fill=255)
    if w > 0.215 * W:
        m = m.resize((round((w + 40) * 0.215 * W / w), h + 40), Image.LANCZOS)
    x, y = round(CW / 2 - m.width / 2), round(0.012 * W) - 20
    if edge:
        e = m.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(0.8)).point(lambda v: v * 230 // 255)
        lay = Image.new("RGBA", im.size, (0, 0, 0, 0))
        a = Image.new("L", im.size, 0)
        a.paste(e, (x, y))
        lay.putalpha(a)
        im.alpha_composite(lay)
    yy = np.linspace(0, 1, m.height)[:, None, None]
    g = np.broadcast_to(np.array(inks[0], np.float32) * (1 - yy) + np.array(inks[1], np.float32) * yy, (m.height, m.width, 3)).astype(np.uint8)
    lay = Image.new("RGBA", im.size, tuple(inks[1]) + (0,))
    lay.paste(Image.fromarray(g, "RGB").convert("RGBA"), (x, y))
    a = Image.new("L", im.size, 0)
    a.paste(m, (x, y))
    lay.putalpha(a)
    im.alpha_composite(lay)


NUM = [str(n) for n in range(2, 11)]
for s in "hdsc":
    keep(ranks(NUM, INK["ivory"][s], False), "ranks-" + s, 92)
    keep(ranks("JQKA", INK["night"][s], True), "ranks-dark-" + s, 92)
for s in "dc":
    keep(ranks(NUM, INK["four"][s], False), f"ranks-{s}4", 92)
keep(ranks("JQKA", ((150, 200, 255), (60, 130, 250)), True), "ranks-dark-d4", 92)

# A suit's cell: 0.23 of a card's width each way, it 0.185 high in its middle.
C2 = round(0.23 * W)
def suits(pics, dark):
    S = Image.new("RGBA", (C2 * len(pics), C2), (0, 0, 0, 0))
    for i, q in enumerate(pics):
        c = Image.new("RGBA", (C2, C2), (0, 0, 0, 0))
        paste(c, q, C2 / 2, C2 / 2 - 0.004 * W, h=0.185 * W, shade=(3, 4, (0, 0, 0, 120 if dark else 60)))
        S.paste(c, (i * C2, 0))
    return S


keep(suits([big(k) for k in ("h", "d", "s", "c", "d4", "c4")], False), "suits", 92)
keep(suits([gem(GEM["night"][s]) for s in "hdsc"] + [gem("db")], True), "suits-dark", 92)
print(sum(os.path.getsize(O + f) for f in os.listdir(O)) // 1024, "KB in all")
if "put" in sys.argv:
    T = "C:/Users/mikej/Pyr/crates/app/assets/cards/deck/"
    os.makedirs(T, exist_ok=True)
    for f in os.listdir(O):
        shutil.copyfile(O + f, T + f)
    print("put")
