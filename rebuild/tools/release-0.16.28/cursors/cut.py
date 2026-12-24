# From the painted sheets (raw/<set>.png, two by two) to the pictures Pyr has: cut.py -> out/<set>/{normal,pointing,typing,dragging}.webp
# (128 square, clear round them) and sets.json (each one's click point). All four of a set at one scale.
import sys, json, os
import numpy as np
from PIL import Image
from scipy import ndimage as nd
KINDS = ['normal', 'pointing', 'typing', 'dragging']
SIDE = 128
PAD = 3
# A line of light round those too dark to see on a dark window: its colour, and how wide (in the sheet's thousandths).
# (The black ones lost their white line when their hands were turned round: it's put back, as wide as the arrow's.)
RIM = {'midnight-hands': ((255, 255, 255), 17), 'obsidian': ((232, 184, 84), 9), 'dragon': ((240, 176, 72), 7), 'aurora': ((132, 240, 196), 6), 'galaxy': ((196, 150, 255), 5), 'lava': ((255, 138, 40), 4)}
# Where the arrow's tip is on the plain sheet (the painted ones keep to it), and the fingertip.
TIP, FINGER = (0.1215, 0.0700), (0.7055, 0.0720)

def solid(a, t=0.55): return a > t

def rimmed(im, colour, wide):
    n = im.size[0]
    a = np.asarray(im)[..., 3] / 255.0
    r = wide / 1000 * n
    far = nd.distance_transform_edt(~solid(a, 0.5))
    ring = np.clip(r - far + 0.5, 0, 1)
    dark = np.clip(r * 1.9 - far + 0.5, 0, 1) * 0.85
    base = np.zeros((n, n, 4), np.float32)
    def over(b, rgb, al):
        out_a = al + b[..., 3] * (1 - al)
        rgb_ = (np.asarray(rgb, np.float32)[None, None] * al[..., None] + b[..., :3] * (b[..., 3] * (1 - al))[..., None]) / np.maximum(out_a, 1e-6)[..., None]
        return np.dstack([rgb_, out_a])
    base = over(base, (18, 12, 10), dark); base = over(base, colour, ring)
    top = np.asarray(im).astype(np.float32); ta = top[..., 3] / 255
    out_a = ta + base[..., 3] * (1 - ta)
    rgb = (top[..., :3] * ta[..., None] + base[..., :3] * (base[..., 3] * (1 - ta))[..., None]) / np.maximum(out_a, 1e-6)[..., None]
    return Image.fromarray(np.dstack([rgb, out_a * 255]).clip(0, 255).astype(np.uint8), 'RGBA')

def cells(im):
    n = im.size[0] // 2
    return [im.crop(((k % 2) * n, (k // 2) * n, (k % 2 + 1) * n, (k // 2 + 1) * n)) for k in range(4)]

def one(name):
    # (The arrow and the text bar as first painted, the hands as painted again, seen from the back.)
    first, hands = (Image.open(f'{d}/{name}.png').convert('RGBA') for d in ('raw', 'back'))
    if name in RIM: first, hands = rimmed(first, *RIM[name]), rimmed(hands, *RIM[name])
    if name + '-hands' in RIM: hands = rimmed(hands, *RIM[name + '-hands'])
    N = first.size[0]
    a, b = cells(first), cells(hands.resize((N, N), Image.LANCZOS) if hands.size[0] != N else hands)
    parts = [a[0], b[1], a[2], b[3]]; n = N // 2
    # (The dragon's arrow has a rim of its own since its tip was straightened: Blue, "the tip of this arrow is bent".)
    if name == 'dragon': parts[0] = cells(Image.open('raw/dragon.png').convert('RGBA'))[0]
    boxes, hots = [], []
    for k, c in enumerate(parts):
        a = np.asarray(c)[..., 3] / 255.0
        ys, xs = np.nonzero(a > 0.12)
        box = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)
        if k == 0:
            tx, ty = TIP[0] * N, TIP[1] * N
            s = solid(a); yy, xx = np.nonzero(s)
            near = (np.abs(xx - tx) < 0.045 * N) & (np.abs(yy - ty) < 0.045 * N)
            i = (xx + yy * 1.0)[near].argmin(); hot = (xx[near][i], yy[near][i])
            if name == 'wizard': hot = (tx, ty)
        elif k == 1:
            tx, ty = FINGER[0] * N - n, FINGER[1] * N
            s = solid(a); col = s[:, int(tx) - int(0.012 * N):int(tx) + int(0.012 * N)]
            rows = np.nonzero(col.any(1))[0]; hot = (tx, rows.min() + 0.008 * N)
        else:
            s = solid(a); yy, xx = np.nonzero(s); hot = ((xx.min() + xx.max()) / 2, (yy.min() + yy.max()) / 2)
        boxes.append(box); hots.append(hot)
    side = max(max(b[2] - b[0], b[3] - b[1]) for b in boxes)
    k = (SIDE - 2 * PAD) / side
    at = {}
    os.makedirs(f'out/{name}', exist_ok=True)
    for c, b, h, kind in zip(parts, boxes, hots, KINDS):
        p = c.crop(b); w, hh = max(1, round(p.size[0] * k)), max(1, round(p.size[1] * k))
        # (Made smaller with what's clear counted as nothing, not black.)
        q = np.asarray(p).astype(np.float32); al = q[..., 3:] / 255; q = np.concatenate([q[..., :3] * al, q[..., 3:]], -1)
        ch = [Image.fromarray(q[..., i]).resize((w, hh), Image.LANCZOS) for i in range(4)]
        q = np.dstack([np.asarray(x) for x in ch]); al = np.clip(q[..., 3:], 0, 255); rgb = np.where(al > 1, q[..., :3] / np.maximum(al / 255, 1e-3), 0)
        p = Image.fromarray(np.concatenate([rgb.clip(0, 255), al], -1).astype(np.uint8), 'RGBA')
        # (The arrow and its like in the top left; the others in the middle.)
        x, y = (PAD, PAD) if kind == 'normal' else ((SIDE - w) // 2, PAD if kind == 'pointing' else (SIDE - hh) // 2)
        out = Image.new('RGBA', (SIDE, SIDE), (0, 0, 0, 0)); out.paste(p, (x, y))
        out.save(f'out/{name}/{kind}.png'); out.save(f'out/{name}/{kind}.webp', quality=88, alpha_quality=95, method=6)
        at[kind] = [int(round(x + (h[0] - b[0]) * k)), int(round(y + (h[1] - b[1]) * k))]
    return at

if __name__ == '__main__':
    names = sys.argv[1:] or [f[:-4] for f in sorted(os.listdir('back')) if f.endswith('.png')]
    sets = json.load(open('sets.json')) if os.path.exists('sets.json') else {}
    for n in names:
        sets[n] = one(n); print(n, sets[n], sum(os.path.getsize(f'out/{n}/{k}.webp') for k in KINDS), 'bytes')
    json.dump(sets, open('sets.json', 'w'), indent=1)
