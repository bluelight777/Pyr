# gems.py: the four suits cut like gems in a thin gold edge, worked out from their own outlines (the ones Pyr's cards have always had):
#   gems/<suit><which>.png, 768 square. which: a (the two-colour deck), b (the four-colour one: blue diamonds, green clubs), n (for a dark card)
import json, os, sys, re
import numpy as np
from PIL import Image
from scipy import ndimage

S = 768          # the picture
SS = 2           # worked out so many times bigger
N = S * SS
SRC = open("C:/Users/mikej/Pyr/crates/app/src/poker/cards.rs", encoding="utf-8").read()


def outline(name):
    s = SRC[SRC.index(f"const {name}:"):]
    s = s[s.index(" = &[") + 5 : s.index("];\n") + 1]
    parts = re.findall(r"&\[(\[.*?\])\]", s, re.S)
    out = []
    for p in parts:
        out.append(np.array([[float(a), float(b)] for a, b in re.findall(r"\[(-?[\d.]+), (-?[\d.]+)\]", p)]))
    return out


def smooth(p, n=8, sharp=60):
    """The outline's points joined by a smooth line, but where it turns sharply (its points stay points)."""
    m = len(p)
    d = np.roll(p, -1, 0) - p
    a = np.degrees(np.arctan2(d[:, 1], d[:, 0]))
    turn = np.abs((a - np.roll(a, 1) + 180) % 360 - 180)
    corner = turn > sharp
    out = []
    for i in range(m):
        p0, p1, p2, p3 = p[i - 1], p[i], p[(i + 1) % m], p[(i + 2) % m]
        if corner[i]:
            p0 = p1 - (p2 - p1) * 0.5
        if corner[(i + 1) % m]:
            p3 = p2 + (p2 - p1) * 0.5
        l1, l2, l3 = (max(np.linalg.norm(b - a) ** 0.5, 1e-4) for a, b in ((p0, p1), (p1, p2), (p2, p3)))
        # (centripetal Catmull-Rom)
        t = np.linspace(0, 1, n, endpoint=False)[:, None]
        m1 = (p1 - p0) / l1 - (p2 - p0) / (l1 + l2) + (p2 - p1) / l2
        m2 = (p2 - p1) / l2 - (p3 - p1) / (l2 + l3) + (p3 - p2) / l3
        m1, m2 = m1 * l2, m2 * l2
        out.append((2 * t**3 - 3 * t**2 + 1) * p1 + (t**3 - 2 * t**2 + t) * m1 + (-2 * t**3 + 3 * t**2) * p2 + (t**3 - t**2) * m2)
    return np.concatenate(out)


def inside(polys, X, Y):
    from PIL import ImageDraw
    im = Image.new("L", (N * 2, N * 2), 0)
    d = ImageDraw.Draw(im)
    for p in polys:
        d.polygon([((x + 0.5) * N * 2, (y + 0.5) * N * 2) for x, y in p * 0.94], fill=255)
    return np.asarray(im.resize((N, N), Image.BOX), dtype=np.float32) / 255.0


def lerp(a, b, t):
    return a + (b - a) * t


def ramp(t, stops):
    t = np.clip(t, 0, 1)[..., None]
    out = np.zeros(t.shape[:-1] + (3,), np.float32) + np.array(stops[0][1], np.float32)
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        k = np.clip((t - a) / max(b - a, 1e-6), 0, 1)
        out = out * (1 - k) + np.array(cb, np.float32) * k
    return out


def studio(n):
    """How bright the room is where a mirror with the normal `n` looks: a big soft light up and to the left, a strip to the right, a warm
    glow from the fire below."""
    r = 2 * n[..., 2:3] * n - np.array([0, 0, 1], np.float32)
    x, y, z = r[..., 0], -r[..., 1], r[..., 2]
    big = np.clip(1 - np.hypot((x + 0.42) / 0.40, (y - 0.55) / 0.34), 0, 1) ** 0.7
    strip = np.clip(1 - np.hypot((x - 0.72) / 0.13, (y - 0.05) / 0.60), 0, 1) ** 0.7
    sky = np.clip(0.5 + 0.5 * y, 0, 1)
    fire = np.clip(1 - np.hypot(x / 0.9, (y + 0.85) / 0.45), 0, 1)
    return big, strip, sky, fire


def gem(name, body, gold=True, rim=0.030, facets=True, dark=False):
    polys = [smooth(p) for p in outline(name)]
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float32)
    a = inside(polys, xs, ys)
    d = ndimage.distance_transform_edt(a > 0.5) / N
    # The metal round it, then the stone.
    w = rim if gold else 0.0
    # Which way's out, from the smoothed distance (no ridges in the metal).
    ds = ndimage.gaussian_filter(d, 0.004 * N)
    gy, gx = np.gradient(ds)
    g = np.hypot(gx, gy) + 1e-6
    ox, oy = -gx / g, -gy / g
    out = np.zeros((N, N, 3), np.float32)
    # The setting: a round wire.
    if gold:
        u = np.clip(d / w, 0, 1) * 2 - 1
        nz = np.sqrt(np.clip(1 - u * u * 0.92, 0.05, 1))
        n = np.stack([-ox * u, -oy * u, nz], -1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        big, strip, sky, fire = studio(n)
        lum = 0.10 + 0.52 * sky + 0.95 * big + 0.55 * strip + 0.42 * fire
        metal = ramp(lum / 1.35, [(0.0, (0.16, 0.07, 0.01)), (0.25, (0.50, 0.27, 0.05)), (0.55, (0.90, 0.62, 0.20)), (0.80, (1.0, 0.86, 0.48)), (1.0, (1.0, 0.98, 0.86))])
        out = metal
    # The stone, `t` from its girdle in.
    st = d - w
    inn = np.clip(st / 0.006, 0, 1)[..., None]
    deep = float(d.max() - w)
    t = np.clip(st / deep, 0, 1)
    if facets:
        # The outline in so many straight pieces: each point belongs to the nearest one, and leans its way. That's how a gem's cut.
        img = np.zeros((N, N), np.float32)
        cut = FACETS[name]
        lean = np.zeros((N, N, 2), np.float32)
        best = np.full((N, N), 9.0, np.float32)
        X, Y = (xs + 0.5) / N - 0.5, (ys + 0.5) / N - 0.5
        which = np.zeros((N, N), np.int16)
        k = 0
        for q in cut:
            q = np.array(q, np.float32) * 0.94
            for i in range(len(q)):
                p1, p2 = q[i], q[(i + 1) % len(q)]
                e = p2 - p1
                L = float(np.hypot(*e))
                h = np.clip(((X - p1[0]) * e[0] + (Y - p1[1]) * e[1]) / L**2, 0, 1)
                dist = np.hypot(X - p1[0] - h * e[0], Y - p1[1] - h * e[1])
                nn = np.array([e[1], -e[0]], np.float32) / L
                m = dist < best
                best = np.where(m, dist, best)
                lean[m] = nn
                which[m] = k
                k += 1
        # Two rows of them: steep at the edge, then shallow, then the flat table. (The upper row's turned half a step.)
        table, mid = 0.60, 0.30
        steep = np.where(t < mid, 0.78, np.where(t < table, 0.42, 0.0)).astype(np.float32)
        steep = ndimage.gaussian_filter(steep, 0.0016 * N)
        rnd = np.random.default_rng(7).uniform(-0.10, 0.10, (k + 1, 2)).astype(np.float32)
        jig = rnd[which] * (t > 0)[..., None] * np.where(t < table, 1.0, 0.0)[..., None]
        n = np.stack([lean[..., 0] * steep + jig[..., 0], lean[..., 1] * steep + jig[..., 1], np.sqrt(np.clip(1 - steep**2, 0.05, 1))], -1)
        n = ndimage.gaussian_filter(n, (0.0012 * N, 0.0012 * N, 0))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        # What's seen through the stone: its back is cut too, and each of its faces throws the light somewhere else.
        ang = np.arctan2(lean[..., 1], lean[..., 0])
        back = 0.5 + 0.5 * np.cos(ang * 3 + np.floor(t * 5.0) * 1.9 + which * 0.8)
        back = ndimage.gaussian_filter(back.astype(np.float32), 0.0016 * N)
    else:
        dome = np.sqrt(np.clip(1 - (1 - t) ** 2, 0, 1))
        lean_k = (1 - t) ** 1.2 * 0.86
        n = np.stack([ox * lean_k, oy * lean_k, np.sqrt(np.clip(1 - lean_k**2, 0.05, 1))], -1).astype(np.float32)
        n = ndimage.gaussian_filter(n, (0.006 * N, 0.006 * N, 0))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        back = 0.35 + 0.25 * dome
    big, strip, sky, fire = studio(n)
    y = ys / N
    # The light that goes in at the top comes out at the foot: a stone's brightest low down, across from its highlight.
    glow = np.clip(0.25 + 0.85 * np.clip((y - 0.18) / 0.66, 0, 1) ** 1.4, 0, 1)
    lum = 0.16 + 0.44 * back * glow + 0.26 * glow + 0.16 * sky
    stone = ramp(lum, body)
    shine = np.clip(0.92 * big + 0.50 * strip, 0, 1)[..., None]
    stone = stone * (1 - shine * 0.86) + np.array([1.0, 0.985, 0.96], np.float32) * shine * 0.86
    stone += (fire * 0.10)[..., None] * np.array([1.0, 0.62, 0.30], np.float32)
    # Darker where the stone goes under its setting.
    under = np.clip(st / 0.020, 0, 1)[..., None]
    stone *= 0.42 + 0.58 * under
    out = out * (1 - inn) + stone * inn if gold else stone
    rgb = np.clip(out, 0, 1)
    im = np.concatenate([rgb * a[..., None], a[..., None]], -1)
    im = im.reshape(S, SS, S, SS, 4).mean((1, 3))
    al = im[..., 3:4]
    rgb = np.where(al > 1e-4, im[..., :3] / np.maximum(al, 1e-4), 0)
    return Image.fromarray((np.concatenate([rgb, al], -1) * 255 + 0.5).astype(np.uint8), "RGBA")


def few(name, eps):
    """The outline with as few straight pieces as keep within `eps` of it: a stone's edge."""
    out = []
    for p in outline(name):
        p = smooth(p)
        def rdp(q):
            if len(q) < 3:
                return q
            a, b = q[0], q[-1]
            e = b - a
            L = np.hypot(*e) + 1e-9
            dist = np.abs(e[0] * (q[:, 1] - a[1]) - e[1] * (q[:, 0] - a[0])) / L if L > 1e-6 else np.hypot(*(q - a).T)
            i = int(np.argmax(dist))
            if dist[i] <= eps:
                return np.array([a, b])
            return np.concatenate([rdp(q[: i + 1])[:-1], rdp(q[i:])])
        top = int(np.argmin(p[:, 1]))
        p = np.roll(p, -top, 0)
        low = int(np.argmax(p[:, 1]))
        out.append(np.concatenate([rdp(p[: low + 1])[:-1], rdp(np.concatenate([p[low:], p[:1]]))[:-1]]))
    return out


FACETS = {"HEART": few("HEART", 0.018), "DIAMOND": few("DIAMOND", 0.006), "SPADE": few("SPADE", 0.016), "CLUB": few("CLUB", 0.014)}

RUBY = [(0.0, (0.20, 0.0, 0.02)), (0.30, (0.52, 0.0, 0.05)), (0.55, (0.83, 0.03, 0.10)), (0.80, (1.0, 0.20, 0.22)), (1.0, (1.0, 0.55, 0.45))]
FIRE = [(0.0, (0.30, 0.02, 0.0)), (0.30, (0.66, 0.05, 0.01)), (0.55, (0.93, 0.16, 0.04)), (0.80, (1.0, 0.40, 0.14)), (1.0, (1.0, 0.72, 0.42))]
ONYX = [(0.0, (0.01, 0.01, 0.02)), (0.35, (0.05, 0.06, 0.09)), (0.65, (0.13, 0.17, 0.26)), (0.85, (0.30, 0.40, 0.58)), (1.0, (0.62, 0.74, 0.92))]
MOSS = [(0.0, (0.0, 0.02, 0.01)), (0.35, (0.02, 0.08, 0.05)), (0.65, (0.05, 0.20, 0.12)), (0.85, (0.16, 0.42, 0.26)), (1.0, (0.52, 0.80, 0.58))]
SAPPHIRE = [(0.0, (0.0, 0.03, 0.22)), (0.30, (0.01, 0.12, 0.52)), (0.55, (0.05, 0.30, 0.86)), (0.80, (0.24, 0.56, 1.0)), (1.0, (0.62, 0.86, 1.0))]
EMERALD = [(0.0, (0.0, 0.10, 0.04)), (0.30, (0.0, 0.30, 0.13)), (0.55, (0.04, 0.54, 0.26)), (0.80, (0.22, 0.80, 0.44)), (1.0, (0.66, 1.0, 0.72))]
MOON = [(0.0, (0.22, 0.27, 0.38)), (0.30, (0.44, 0.53, 0.70)), (0.55, (0.70, 0.79, 0.93)), (0.80, (0.90, 0.95, 1.0)), (1.0, (1.0, 1.0, 1.0))]
JADE = [(0.0, (0.03, 0.22, 0.12)), (0.30, (0.10, 0.46, 0.27)), (0.55, (0.30, 0.74, 0.47)), (0.80, (0.62, 0.95, 0.70)), (1.0, (0.92, 1.0, 0.92))]

ALL = {"ha": ("HEART", RUBY), "da": ("DIAMOND", FIRE), "sa": ("SPADE", ONYX), "ca": ("CLUB", MOSS), "db": ("DIAMOND", SAPPHIRE), "cb": ("CLUB", EMERALD), "sn": ("SPADE", MOON), "cn": ("CLUB", JADE)}

if __name__ == "__main__":
    os.makedirs("C:/Users/mikej/pyr-lab/cards29/gems", exist_ok=True)
    want = sys.argv[1:] or list(ALL)
    for k in want:
        name, body = ALL[k]
        gem(name, body).save(f"C:/Users/mikej/pyr-lab/cards29/gems/{k}.png")
        gem(name, body, facets=False, rim=0.036).save(f"C:/Users/mikej/pyr-lab/cards29/gems/{k}-round.png")
        print(k, end=" ", flush=True)
    print()
