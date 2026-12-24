# look.py OUT a.png b.png ...: each sheet big on Pyr's dark, and its four pointers at real size (32, 48 px) on dark and light
import sys
from PIL import Image
import numpy as np
from scipy import ndimage as nd
def key(im):
    if im.mode == 'RGBA' and im.getextrema()[3][0] < 250: return im
    a = np.asarray(im.convert('RGB')).astype(np.float32)
    # a white ground, from the edges in
    near = (255 - a).max(-1) < 26
    lab, n = nd.label(near)
    edge = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))) - {0}
    bg = np.isin(lab, list(edge))
    al = 1 - nd.gaussian_filter(bg.astype(np.float32), 0.8)
    return Image.fromarray(np.dstack([a, al * 255]).astype(np.uint8), 'RGBA')
out, files = sys.argv[1], sys.argv[2:]
W = 620; H = W + 150
sheet = Image.new('RGB', (W * len(files), H), (38, 32, 28))
for i, f in enumerate(files):
    im = key(Image.open(f))
    big = im.resize((W, W), Image.LANCZOS)
    sheet.paste(big, (i * W, 0), big)
    n = im.size[0] // 2
    x = i * W + 14
    for bg, y in (((38, 32, 28), W + 10), ((245, 245, 245), W + 80)):
        sheet.paste(bg, (i * W, y - 6, (i + 1) * W, y + 64))
        x = i * W + 14
        for s in (32, 48):
            for k in range(4):
                c = im.crop(((k % 2) * n, (k // 2) * n, (k % 2 + 1) * n, (k // 2 + 1) * n))
                b = c.getchannel('A').point(lambda v: 255 if v > 40 else 0).getbbox()
                if not b: continue
                c = c.crop(b); m = max(c.size); c = c.resize((max(1, round(c.size[0] * s / m)), max(1, round(c.size[1] * s / m))), Image.LANCZOS)
                sheet.paste(c, (x, y), c); x += s + 18
sheet.save(out); print(sheet.size)
