"""What each emote does, `t` from 0 to 1 round its loop (3.2 seconds, 192 pictures)."""
import math
import numpy as np
from kit import *
import flame as fl
from flame import warp, mouth_line, drop
import props as pr
from props import tint, group, copy

LONG = 3.2


class Act:
    def __init__(s, stage):
        s.S = stage
        s.f = fl.Flame(stage)
        s.p = pr.Paints(stage)

    def mouth(s, w, open_, curve, x=0.0, z=-0.26, **kw):
        o = mouth_line(w, open_, curve, **kw)
        return o + np.array([x, z])


def hit(s, d, f):
    """What a hit does `s` seconds after it: it gives (in three pictures, not in one), and rings as it dies down."""
    return smooth(s / 0.05) * math.exp(-d * s) * math.cos(TAU * f * s)


def fling(times, t, life, start, vel, g=9.0):
    """Things thrown at `times` in the loop, each in the air for `life` (seconds): which, where, which way, how far through."""
    out = []
    for i, a in enumerate(times):
        u = ((t - a) % 1.0) * LONG
        if u < life:
            p0, v0 = np.asarray(start(a, i), float), np.asarray(vel(i), float)
            p = p0 + v0 * u + np.array([0, 0, -g / 2]) * u * u
            v = v0 + np.array([0, 0, -g]) * u
            out.append((i, p, v, u / life))
    return out


def drops(A, name, flung, r, mat, stretch=0.10):
    """Drops in the air, each drawn out the way it flies."""
    out = None
    for i, p, v, u in flung:
        k = min(u / 0.12, 1.0) * (1 - smooth(seg(u, 0.75, 1.0)))
        if k < 0.03:
            continue
        sp = float(np.linalg.norm(v))
        d = drop(r(i) * k, 1.5 + stretch * sp)
        a = math.degrees(math.atan2(-v[0], -v[2]))
        d = d.rot('y', a).at(*p)
        out = d if out is None else out + d
    if out is not None:
        A.S.put(name, out, mat, warp=False)


# ---------------------------------------------------------------- crying laughing
def laugh(A, t):
    f, S = A.f, A.S
    # The story: he holds it in, it bursts out of him (head thrown back, tears flying), and he runs out of breath into the next one.
    big = keys(t, (0.0, 0.15), (0.10, 0.0), (0.20, 1.0, back), (0.62, 1.0), (0.86, 0.45))     # how hard he's laughing
    hold = keys(t, (0.0, 0.35), (0.10, 1.0), (0.17, 0.0), (0.86, 0.0))                        # holding it in

    def pose(t):
        big = keys(t, (0.0, 0.15), (0.10, 0.0), (0.20, 1.0, back), (0.62, 1.0), (0.86, 0.45))
        hold = keys(t, (0.0, 0.35), (0.10, 1.0), (0.17, 0.0), (0.86, 0.0))
        ha = wave(t, 10, 0.0)
        up = max(0.0, wave(t, 10, 0.20)) * big
        return dict(squash=1 + 0.075 * ha * big - 0.11 * hold + 0.05 * keys(t, (0.17, 0), (0.22, 1), (0.34, 0), (0.9, 0)),
                    lean=9 * wave(t, 2, 0.05) * big + 2.0 * wave(t, 20) * hold,
                    roll=5 * wave(t, 2, 0.12) * big,
                    pitch=-15 * big + 7 * hold,
                    yaw=9 * wave(t, 1, 0.1) * big,
                    z=0.10 * up)
    S.warp = warp(**pose(t))
    ha = wave(t, 10, -0.06)
    op = 0.10 + 0.46 * big + 0.09 * ha * big - 0.09 * hold
    w = 0.30 + 0.17 * big - 0.03 * ha * big - 0.05 * hold
    if op > 0.10:
        o = A.mouth(w, op, 0.10 + 0.07 * big, z=-0.24 + 0.05 * big)
        f.body(t, mouth=(o, 0.50), sway=1 + 0.25 * big, fire=1 + 0.10 * big, blush=0.6 + 0.4 * hold)
        f.inside_of(o, 0, 0, teeth=0.12, tongue=clamp((op - 0.12) * 3), wag=0.02 * ha)
    else:
        f.body(t, sway=1, blush=1.0)
        f.smile(w=0.27, curve=0.05 + 0.02 * wave(t, 20), z=-0.26)
    for sd in (-1, 1):
        f.shut(sd, up=0.15 + 0.03 * ha * big, w=0.21 + 0.015 * hold, turn=4 * big)
        f.brows(sd, up=0.02 + 0.07 * big + 0.03 * ha * big - 0.04 * hold, turn=10 + 6 * big, bow=0.07)
        # a tear at the corner of his eye, that swells and shakes
        k = 0.45 + 0.55 * big
        c = np.array([sd * 0.66, float(f.front(sd * 0.66, 0.10)) - 0.02, 0.11 + 0.02 * wave(t, 10, 0.3) * big])
        d = drop(0.155 * k * (1 + 0.08 * wave(t, 10, 0.4)), 2.1).rot('y', -sd * (52 + 8 * wave(t, 10, 0.3) * big)).scale(1, 0.7, 1).at(*c)
        S.put('tear' + str(sd), d, f.tear)
    # and off they fly
    at = [0.20 + 0.05 * i for i in range(10)] + [0.225 + 0.05 * i for i in range(9)]

    def start(a, i):
        sd = -1 if i % 2 else 1
        return warp(**pose(a))(np.array([[sd * 0.78, -0.75, 0.16]]))[0]

    def vel(i):
        sd = -1 if i % 2 else 1
        r = math.sin(i * 12.9898) * 43758.5453 % 1
        q = math.sin(i * 78.233) * 12543.531 % 1
        return (sd * (1.5 + 1.3 * r), -0.2, 1.9 + 1.7 * q)
    drops(A, 'spray', fling(at, t, 0.62, start, vel), lambda i: 0.055 + 0.035 * (math.sin(i * 3.7) * 0.5 + 0.5), f.tear)


def h1(i, k=1.0):
    """A number between 0 and 1 that's always the same for the same `i`."""
    return (math.sin(i * 12.9898 + k * 78.233) * 43758.5453) % 1.0


def twinkle(A, name, spots, t):
    """Four-pointed stars that open, turn a little and go: (x, y, z, how big, when, how long)."""
    out = None
    for x, y, z, r, a, long in spots:
        u = ((t - a) % 1.0) / long
        if u >= 1:
            continue
        k = math.sin(math.pi * u) ** 0.7
        m = pr.sparkle(r * k, 0.13 + 0.05 * k).rot('y', 40 * u).at(x, y, z)
        out = m if out is None else out + m
    if out is not None:
        A.S.put(name, out, A.p.glint, warp=False)


# ---------------------------------------------------------------- nice!
def nice(A, t):
    f, S = A.f, A.S
    # Two pumps of the thumb: he draws it back, it goes out at you and rings; a wink and a flash of the thumb with the first.
    def pump(t):
        a = keys(t, (0.0, 0.0), (0.10, -0.55), (0.17, 1.0, back), (0.46, 0.92), (0.53, 0.30), (0.585, 1.0, back), (0.88, 0.80))
        return a
    k = pump(t)
    late = pump(t - 0.015)
    wink = keys(t, (0.12, 0.0), (0.17, 1.0), (0.50, 1.0), (0.56, 0.0))
    S.warp = warp(squash=1 + 0.05 * wave(t, 2, 0.1) - 0.07 * (1 - k) * 0.6, lean=-7 * k + 3 * wave(t, 1), roll=-3 * k, yaw=-8 * late, pitch=-4 * k, x=-0.22, z=0.02 * wave(t, 2), size=0.96)
    op = 0.30 + 0.12 * k + 0.02 * wave(t, 4)
    o = A.mouth(0.40, op, 0.15, x=-0.02, z=-0.24, skew=0.05)
    f.body(t, mouth=(o, 0.48), blush=0.6)
    f.inside_of(o, 0, 0, teeth=0.11, tongue=1.0)
    f.eye(-1, look=(0.35, 0.05), lid=0.0)
    f.brows(-1, up=0.06 + 0.06 * k, turn=2, bow=0.08)
    if wink > 0.75:
        f.shut(1, up=0.13, w=0.20, turn=6)
    else:
        f.eye(1, look=(0.1, 0.05), lid=0.95 * wink / 0.75 if wink > 0 else 0, low=0.45 * wink)
    f.brows(1, up=0.02 - 0.05 * wink, turn=-3, bow=0.07)
    big = 0.80 + 0.13 * k
    at = np.array([0.97 + 0.03 * k, -1.15 - 0.45 * k, -0.42 + 0.30 * k])
    f.hand('hand', 'up', side=1, at=at, turn=(('y', 90), ('z', 8 - 10 * late), ('y', 10 - 16 * late), ('x', -8 * k)), size=big, arm=0.12)
    tip = at + np.array([-0.02, -0.1, 0.62])
    twinkle(A, 'twinkle', [(*tip, 0.36, 0.17, 0.20), (tip[0] + 0.33, tip[1], tip[2] - 0.12, 0.17, 0.21, 0.15), (tip[0] - 0.30, tip[1], tip[2] + 0.16, 0.13, 0.24, 0.14),
                           (tip[0] + 0.20, tip[1], tip[2] + 0.05, 0.22, 0.585, 0.15)], t)


# ---------------------------------------------------------------- all in
BLAZE = [
    ((0.0, 0.2, -0.3), (-0.30, 0.2, 1.05), (0.12, 0.2, 2.45), 0.86, 1.0, 0.0),
    ((0.62, 0.1, -0.4), (0.95, 0.1, 0.75), (0.86, 0.1, 1.95), 0.66, 1.0, 0.31),
    ((-0.62, 0.1, -0.4), (-1.05, 0.1, 0.70), (-0.80, 0.1, 1.85), 0.66, 1.0, 0.62),
    ((1.12, 0.0, -0.5), (1.55, 0.0, 0.25), (1.50, 0.0, 1.10), 0.46, 0.9, 0.12),
    ((-1.12, 0.0, -0.5), (-1.60, 0.0, 0.20), (-1.44, 0.0, 1.00), 0.46, 0.9, 0.81),
    ((0.34, 0.45, 0.0), (0.52, 0.55, 1.2), (0.50, 0.5, 2.15), 0.50, 1.1, 0.50),
    ((-0.34, 0.45, 0.0), (-0.70, 0.55, 1.1), (-0.28, 0.5, 2.05), 0.50, 1.1, 0.18),
]


def blaze(A, t, fire=1.0, at=(0, 0.9, 0), size=1.0, wide=1.0, licks=5, mad=0.0, name='blaze', blue=0.0):
    """A great fire, behind everything."""
    def base(f):
        f.egg((0, 0.15, -0.55), (1.45, 0.7, 0.60), k=0.3)
    fd = Field((-2.1, -0.9, -1.2), (2.1, 1.2, 2.3 + 0.9 * fire), 0.045)
    base(fd)
    for i, (a, b, c, r, amp, ph) in enumerate(BLAZE):
        a, b, c = (np.asarray(q, float) for q in (a, b, c))
        k = fire * (1 + 0.12 * wave(t, licks, ph) + 0.06 * wave(t, 2 * licks + 1, ph * 2.3))
        c, b = a + (c - a) * np.array([1, 1, k]), a + (b - a) * np.array([1, 1, 0.5 + 0.5 * k])
        p = bezier(a, a + (b - a) * 0.6, b, c, n=16)
        s_ = np.linspace(0, 1, len(p))
        p[:, 0] += amp * (0.17 * s_ ** 1.5 * np.sin(TAU * (licks * t + ph - 0.62 * s_)) + 0.06 * s_ ** 2 * np.sin(TAU * ((licks + 2) * t + 1.7 * ph - 1.1 * s_)))
        fd.rope(p, r * (1 - s_) ** 1.05 * (1 + 0.42 * np.sin(np.pi * s_ ** 0.85)) + 0.014, k=0.13)
    m = fd.soften(2).mesh()
    z = np.clip((m.v[:, 2] + 0.3) / (2.2 * fire), 0, 1)
    A.f.hot(m, mad, 0.1, blue)
    m.att['heat'] = z.astype(F)
    m.v = m.v * np.array([wide, 1, 1], F) * size + np.asarray(at, F)
    A.S.put(name, m, A.f.fire, warp=False)
    q = fl.flakes(t, fire * 1.1)
    if q is not None:
        A.f.hot(q, mad, 0.5, blue)
        q.v = q.v * np.array([1.35 * wide, 1, 1.05], F) * size + np.asarray(at, F)
        A.S.put(name + 'flakes', q, A.f.fire, warp=False)


def gold_words(A, name, text, size, at, k=(1, 1), turn=0.0, tilt=0.0, font='Chewy-Regular', deep=0.10, edge=0.075, space=1.0, fat=0.012, bevel=0.030):
    """Big gold letters with a black edge round them."""
    q = size / 1.06
    m = pr.shade(pr.letters(text, font, 1.06, deep, bevel, fat, space), *pr.GOLD).scale(k[0] * q, q, k[1] * q).rot('x', tilt).rot('y', turn).at(*at)
    e = pr.edging(text, font, 1.06, deep * 0.8, edge * 1.15, space).scale(k[0] * q, q, k[1] * q).rot('x', tilt).rot('y', turn).at(at[0], at[1] + 0.09, at[2])
    A.S.put(name, m, A.p.goldy, warp=False)
    A.S.put(name + 'edge', e, A.p.outline, warp=False)


def allin(A, t):
    S = A.S
    # The words are thrown up, come down like a hammer, and everything on the table jumps; the fire behind goes up with it.
    HIT = 0.26
    z = keys(t, (0.0, 0.0), (0.05, -0.07), (0.17, 0.78, lambda x: 1 - (1 - x) ** 2), (HIT, 0.0, lambda x: x ** 2.6), (0.999, 0.0))
    since = ((t - HIT) % 1.0) * LONG
    ring = hit(since, 5.5, 3.4) if since < 1.6 else 0.0
    flat = 1 - 0.34 * ring if since < 1.6 else 1 - 0.05 * keys(t, (0.0, 0), (0.05, 3.0), (0.10, -2.0), (0.17, 0))
    blow = math.exp(-1.7 * since) * min(since / 0.10, 1.0) if since < 2.4 else 0.0
    blaze(A, t, fire=0.86 + 0.42 * blow, at=(0, 1.0, -0.02), size=0.94, wide=1.0 + 0.05 * blow)

    def hop(i, far):
        a = since - 0.02 - 0.03 * far
        h = 0.0
        if a > 0:
            v = 2.5 - 0.5 * far + 0.25 * h1(i)
            up = v * a - 0.5 * 11 * a * a
            if up > 0:
                h = up
            else:
                b = a - 2 * v / 11
                v2 = v * 0.34
                h = max(0.0, v2 * b - 0.5 * 11 * b * b)
        return h
    for name, cols, x, y, n in (('mid', 'red', 0.0, -0.10, 9), ('left', 'blue', -0.80, -0.35, 6), ('right', 'green', 0.80, -0.35, 6)):
        far = 0.0 if name == 'mid' else 1.0
        top = hop(3 if name == 'mid' else 5 + x, far)
        m = pr.stack([cols] * n, r=0.40, h=0.125, seed=2 + x, lift=lambda i, top=top, n=n: top * ((i + 1) / n) ** 1.7 * 0.55)
        m.rot('x', 9).at(x, y, -0.62 + 0.10 * hop(9 + x, far))
        S.put(name, m, A.p.gloss, warp=False)
    gold_words(A, 'words', 'ALL IN', 1.06, (0, -1.35, -0.72 + z), k=(1 / math.sqrt(max(flat, 0.3)) if since < 1.6 else 1.0, flat), turn=5 * z * wave(t, 2), tilt=-6)
    # sparks out of it where it hit
    out = None
    for i in range(16):
        life = 0.55 + 0.25 * h1(i, 2)
        if since < life:
            u = since / life
            a = math.pi * (i + 0.5) / 16
            d = 0.75 + 1.5 * h1(i, 3)
            p = (math.cos(a) * (1.0 + d * (1 - (1 - u) ** 2)), -1.5, -0.95 + math.sin(a) * d * 0.75 * (1 - (1 - u) ** 2) - 0.35 * u * u)
            b = ball(0.045 * (1 - u) + 0.008, nu=12, nv=8).at(*p)
            out = b if out is None else out + b
    if out is not None:
        S.put('sparks', out, A.p.spark, warp=False)


# ---------------------------------------------------------------- rage: the table goes over
def table(A):
    if not hasattr(A, '_table'):
        r = 1.18
        top = tint(lathe([(1e-4, 0.0), (r * 0.86, 0.0)], 72), '#11804f')
        line = tint(lathe([(r * 0.66, 0.004), (r * 0.68, 0.008), (r * 0.70, 0.004)], 72), '#e9c86a')
        rim = tint(lathe(rounded([(r * 0.86, -0.02), (r * 0.86, 0.075), (r * 1.0, 0.085), (r * 1.02, -0.03), (r * 0.98, -0.13), (1e-4, -0.13)], 0.045, 5), 72), '#7a3b17')
        A._table = group(top, line, rim)
    return copy(A._table)


def rage(A, t):
    f, S, P = A.f, A.S, A.p
    FLIP = 0.36
    mad = keys(t, (0.0, 0.10), (0.30, 1.0), (0.78, 1.0), (0.93, 0.10))
    boil = keys(t, (0.04, 0.0), (0.30, 1.0), (0.355, 0.0), (0.999, 0.0))          # shaking with it
    crouch = keys(t, (0.0, 0.0), (0.27, 0.0), (0.335, 1.0), (FLIP + 0.035, -0.9, back), (0.50, 0.0))
    roar = keys(t, (0.0, 0.0), (0.335, 0.0), (0.385, 1.0, back), (0.74, 1.0), (0.86, 0.0))
    sh = 0.022 * boil * wave(t, 44)
    pant = roar * wave(t, 7)
    S.warp = warp(squash=1 - 0.17 * crouch + 0.05 * pant, lean=4 * roar * wave(t, 3), roll=2.5 * boil * wave(t, 22, 0.2), pitch=9 * crouch - 13 * roar, x=sh, y=0.55, z=0.10, size=0.90)
    fire = 1 + 0.12 * boil + 0.42 * roar + 0.06 * pant
    if roar > 0.05 or t > 0.30 and t < 0.36:
        op = 0.12 + 0.50 * roar + 0.05 * pant
        o = A.mouth(0.34 + 0.10 * roar, op, -0.07 - 0.03 * roar, z=-0.20 + 0.06 * roar, sharp=4.5, top=0.45)
        f.body(t, mad=mad, mouth=(o, 0.5), fire=fire, sway=1 + 0.35 * roar, licks=6, blush=0)
        f.inside_of(o, 0, 0, teeth=0.12, low=0.10 if op > 0.3 else 0.0, tongue=0.9 * roar)
    else:
        # his teeth, clenched
        o = A.mouth(0.32, 0.19, -0.05, z=-0.27, sharp=6, top=0.5)
        f.body(t, mad=mad, mouth=(o, 0.3), fire=fire, licks=6, blush=0)
        f.inside_of(o, 0, 0, teeth=0.125, low=0.12)
    for sd in (-1, 1):
        f.eye(sd, look=(-0.22 * sd, -0.45 * (1 - roar) * (1 - seg(t, 0.8, 0.95))), pupil=0.95 - 0.35 * mad, lid=0.16 + 0.16 * mad * (1 - 0.6 * roar), tilt=mad, mad=mad)
        f.brows(sd, up=-0.09 * mad + 0.04 * roar, turn=-25 * mad, bow=0.02 * (1 - mad), thick=0.056)
    # the table: gripped, thrown, and another one comes
    u = ((t - FLIP) % 1.0) * LONG
    gone = 0.86 - FLIP
    if u < 1.60:
        a = 118 * u + 330 * u * u * 0.55
        p = np.array([0.30 * u + 1.35 * u * u, -0.75 - 1.1 * u, -0.72 + 3.9 * u - 1.6 * u * u])
        m = table(A).rot('x', 14).rot('x', -min(a, 420)).rot('z', 26 * u).at(*p)
        S.put('table', m, P.gloss, warp=False)
    elif u > gone * LONG:
        k = seg(t, 0.86, 0.965)
        k = back(k, 1.6)
        m = table(A).rot('x', 14).at(0, -0.75, -0.72 - 1.5 * (1 - k))
        S.put('table', m, P.gloss, warp=False)
    if t < FLIP:
        m = table(A).rot('x', 14 + 1.2 * boil * wave(t, 33) - 5 * max(crouch, 0)).at(sh * 1.4, -0.75, -0.72 + 0.012 * boil * wave(t, 38) - 0.05 * max(crouch, 0))
        S.put('table', m, P.gloss, warp=False)
    # what was on it
    things = []
    cols = ['red', 'blue', 'green', 'black', 'gold']
    for i in range(15):
        g = i // 5
        x0, y0, z0 = (-0.52 + 0.46 * g) + 0.02 * h1(i), -1.18 + 0.16 * (g == 1), -0.60 + 0.085 * (i % 5)
        rest = pr.chip(cols[g] if g != 1 else 'red', 0.21, 0.075, mark=False).rot('z', 60 * h1(i)).rot('x', 14)
        if t < FLIP:
            j = 0.05 * boil * abs(wave(t, 19 + i % 4, h1(i, 5))) * (i % 5) / 4
            things.append(rest.at(x0 + sh, y0, z0 + j))
        elif u < 1.60:
            v = np.array([(x0 * 2.4 + 2.2 * (h1(i, 2) - 0.5)), -1.2 - 1.3 * h1(i, 3), 4.6 + 2.2 * h1(i, 4)])
            p = np.array([x0, y0, z0]) + v * u + np.array([0, 0, -4.6]) * u * u
            things.append(pr.chip(cols[g] if g != 1 else 'red', 0.21, 0.075, mark=False).rot('x', 14 + 500 * u * (0.5 + h1(i, 6))).rot('z', 300 * u * h1(i, 7)).at(*p))
        elif t > 0.87:
            k = seg(t, 0.885 + 0.010 * (i % 5) + 0.012 * g, 0.960 + 0.006 * (i % 5))
            things.append(rest.at(x0, y0, z0 + 2.6 * (1 - k) ** 1 * (1 if k < 1 else 0) if k < 1 else z0))
    if things:
        S.put('chips', group(*things), P.gloss, warp=False)
    cards = []
    for i, (r_, s_) in enumerate((('A', 's'), ('K', 'h'))):
        c = pr.card(r_, s_).scale(0.42, 0.42, 0.42)
        if t < FLIP:
            cards.append(c.rot('x', -76).rot('z', -12 + 22 * i).at(0.52 + 0.20 * i + sh, -1.22 - 0.02 * i, -0.585 + 0.012 * i))
        elif u < 1.60:
            v = np.array([1.1 - 2.0 * i, -1.5, 4.9 + 0.6 * i])
            p = np.array([0.52 + 0.2 * i, -1.22, -0.58]) + v * u + np.array([0, 0, -4.2]) * u * u
            cards.append(c.rot('x', -76 + 260 * u).rot('y', 420 * u * (1 - 2 * i)).at(*p))
        elif t > 0.90:
            k = smooth(seg(t, 0.90 + 0.02 * i, 0.985))
            cards.append(c.rot('x', -76).rot('z', -12 + 22 * i + 160 * (1 - k)).at(0.52 + 0.20 * i + 2.4 * (1 - k), -1.22 - 0.02 * i, -0.585 + 0.012 * i + 0.25 * (1 - k)))
    if cards:
        S.put('cards', group(*cards), P.gloss, warp=False)
    # his hands: on the table's edge, then up in the air
    for sd in (-1, 1):
        grip = np.array([sd * 0.92 + sh, -0.98, -0.52 - 0.05 * max(crouch, 0)])
        up = np.array([sd * (1.24 + 0.05 * wave(t, 7, 0.1)), -0.55, 0.72 + 0.12 * wave(t, 7, 0.25)])
        k = keys(t, (0.0, 0.0), (0.335, 0.0), (0.40, 1.0, back), (0.76, 1.0), (0.92, 0.0))
        at = grip + (up - grip) * k
        f.hand('hand' + str(sd), 'fist', side=sd, at=at, turn=(('x', 20 * (1 - k)), ('y', sd * (22 * k - 10 * (1 - k)))), size=0.60 + 0.08 * k, mad=mad, arm=0.10)
    # steam from his ears while it builds
    puffs = None
    for sd in (-1, 1):
        for j in range(5):
            a = (t - 0.10 - 0.045 * j) % 1.0
            q = a / 0.13
            if q < 1 and 0.08 < t < 0.42:
                m = pr.cloud(0.20 * (0.35 + 0.9 * q) * (1 - smooth(seg(q, 0.55, 1.0))) + 0.004, seed=j).at(sd * (0.95 + 0.75 * q), 0.35, 0.62 + 0.42 * q)
                puffs = m if puffs is None else puffs + m
    if puffs is not None:
        S.put('steam', puffs, P.steam, warp=False)


ACTS = {'laugh': laugh, 'nice': nice, 'allin': allin, 'rage': rage}
