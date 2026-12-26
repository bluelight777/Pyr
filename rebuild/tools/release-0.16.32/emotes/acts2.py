from acts import *


def once(t, a, b):
    """From a to b, 0 to 1 (and 0 again once it's past)."""
    return seg(t, a, b) if a <= t <= b else 0.0


def bump(t, a, long, peak=0.3):
    """Up and down once, from `a`."""
    u = ((t - a) % 1.0) / long
    if u >= 1:
        return 0.0
    return smooth(u / peak) if u < peak else 1 - smooth((u - peak) / (1 - peak))


def arcstream(A, name, p0, v0, g, long, t, r=0.075, grow=1.0, fade=0.0, n=30, cyc=7, warp_=None):
    """Water squirting out of a point in an arc: `grow` how much of its way it's come, `fade` how much of its beginning has gone."""
    u = np.linspace(fade, grow, n)
    if grow - fade < 0.03:
        return
    s = u * long
    p = np.asarray(p0, float)[None] + np.asarray(v0, float)[None] * s[:, None] + np.array([0, 0, -g / 2])[None] * (s ** 2)[:, None]
    rr = r * (1 + 0.55 * u) * (1 + 0.26 * np.sin(TAU * (3.0 * u - cyc * t)) + 0.10 * np.sin(TAU * (7.0 * u - (2 * cyc + 1) * t)))
    rr *= np.minimum(1, (grow - u) / 0.10 + 0.25) * np.minimum(1, (u - fade) / 0.05 + 0.35)
    A.S.put(name, tube(p, np.maximum(rr, 0.004), 14), A.f.tear, warp=False)
    return p


# ---------------------------------------------------------------- crying
def cry(A, t):
    f, S = A.f, A.S
    # He holds on (a lip that shakes, eyes brimming), then it all comes out in two fountains; a sniff, and again.
    bawl = keys(t, (0.0, 0.0), (0.24, 0.0), (0.31, 1.0, back), (0.80, 1.0), (0.90, 0.0))
    gulp = keys(t, (0.0, 0.0), (0.16, 0.0), (0.25, 1.0), (0.31, 0.0), (0.86, 0.0), (0.93, 0.6), (0.999, 0.0))
    sob = wave(t, 9)

    def pose(t):
        return dict(squash=1 + 0.07 * gulp - 0.05 * bawl + 0.045 * wave(t, 9) * bawl, pitch=-13 * bawl + 6 * (1 - bawl), lean=3 * wave(t, 1) + 3 * bawl * wave(t, 3), roll=2.0 * bawl * wave(t, 3, 0.1), size=0.96,
                    z=0.03 * max(0, wave(t, 9, 0.2)) * bawl)
    S.warp = warp(**pose(t))
    if bawl > 0.12:
        o = A.mouth(0.30 + 0.12 * bawl, 0.10 + 0.40 * bawl + 0.05 * sob * bawl, -0.15, z=-0.20 + 0.03 * bawl, sharp=3.6, top=0.20)
        f.body(t, mouth=(o, 0.5), fire=0.80 - 0.10 * bawl, sway=0.8, blush=0.9)
        f.inside_of(o, 0, 0, tongue=1.1, wag=0.03 * wave(t, 18) * bawl)
    else:
        f.body(t, fire=0.80, sway=0.8, blush=0.6)
        sh = 0.018 * wave(t, 26) * keys(t, (0.0, 0.3), (0.2, 1.0), (0.9, 0.3))
        f.smile(w=0.20, curve=-0.085 + sh, z=-0.22 + 0.4 * sh, skew=0.5 * sh, thick=0.040)
    for sd in (-1, 1):
        if bawl > 0.5:
            f.shut(sd, up=-0.07, w=0.21, turn=-12, thick=0.055)
        else:
            f.eye(sd, look=(0.0, 0.35 - 0.6 * smooth(t / 0.2)), pupil=1.12, lid=0.10 + 0.25 * bawl, tilt=-0.7, low=0.10 + 0.55 * bawl)
        f.brows(sd, up=0.03 + 0.03 * bawl * sob, turn=26 + 4 * bawl, bow=0.03)
        W = warp(**pose(t))
        x, z = sd * (f.EX + (0.10 if bawl > 0.5 else 0.05)), f.EZ - (0.02 if bawl > 0.5 else 0.21)
        eye = np.array([[x, float(f.front(x, z)) - 0.05, z]])
        if bawl > 0.2:
            grow, fade = seg(t, 0.265, 0.37), seg(t, 0.82, 0.93)
            p = arcstream(A, 'jet' + str(sd), W(eye)[0], (sd * 1.28, -0.40, 2.15), 6.6, 0.98, t, r=0.075, grow=grow, fade=fade, cyc=11)
        else:
            # brimming over
            k = seg(t, 0.03, 0.24) if t < 0.5 else 0.0
            if k > 0.02:
                q = seg(t, 0.13, 0.25)
                d = drop(0.075 * smooth(k * 1.6), 1.7).scale(1, 0.6, 1)
                zz = z - 0.05 - 0.30 * q * q
                S.put('well' + str(sd), d.at(x, float(f.front(x, zz)) - 0.03, zz), f.tear)
    # where the fountains come down
    at = [0.40 + 0.022 * i for i in range(24)]

    def start(a, i):
        sd = -1 if i % 2 else 1
        return (sd * (1.66 + 0.10 * h1(i)), -0.5, -0.72)

    def vel(i):
        sd = -1 if i % 2 else 1
        return (sd * (0.9 * h1(i, 2) - 0.25), -0.3, 1.1 + 1.0 * h1(i, 3))
    drops(A, 'splash', fling(at, t, 0.42, start, vel, g=8), lambda i: 0.040 + 0.030 * h1(i, 4), f.tear)


# ---------------------------------------------------------------- cool
def glasses(A, up=0.0, tilt=0.0, at=(0, 0, 0), size=1.0, name='shades', off=0.05):
    """Sunglasses on his nose; `up` pushed up his forehead."""
    f = A.f
    fr, le = pr.shades()
    y = float(f.front(0.0, 0.18 + up)) - 0.12 - off
    for n, m, mat in ((name, fr, A.p.outline), (name + 'lens', le, A.p.glass)):
        m.scale(size, size, size).rot('x', tilt).at(at[0], y + at[1], 0.20 + up + at[2])
        A.S.put(n, m, mat)
    return y


def cool(A, t):
    f, S = A.f, A.S
    # Down come the shades with one nod; a glint runs over them; he nods along to something only he hears.
    down = keys(t, (0.0, 1.0), (0.10, 1.12), (0.17, 0.0, lambda x: x ** 2.2), (0.90, 0.0), (0.97, 1.08, back), (0.999, 1.0))
    since = ((t - 0.17) % 1.0) * LONG
    jolt = hit(since, 6, 3.2) if since < 1.2 else 0
    beat = keys(t, (0.0, 0.0), (0.28, 0.0), (0.36, 1.0), (0.82, 1.0), (0.90, 0.0))
    nod = max(0.0, wave(t, 5, 0.05)) ** 1.3 * beat
    S.warp = warp(squash=1 - 0.05 * jolt - 0.035 * nod, pitch=9 * nod + 6 * jolt - 4, lean=5 * wave(t, 1, 0.1) + 3 * beat * wave(t, 2.5 * 2, 0.0), roll=-3 + 2 * wave(t, 1), yaw=10 * wave(t, 1, 0.25))
    grin = keys(t, (0.0, 0.0), (0.17, 0.0), (0.30, 1.0), (0.85, 1.0), (0.95, 0.0))
    if grin > 0.35:
        o = A.mouth(0.25 + 0.06 * grin, 0.17 * grin, 0.07, x=0.08, z=-0.29, skew=0.075, top=0.35, sharp=3)
        f.body(t, mouth=(o, 0.4), blush=0.3)
        f.inside_of(o, 0, 0, teeth=0.20 * grin)
    else:
        f.body(t, blush=0.3)
        f.smile(w=0.24 + 0.04 * grin, curve=0.05, x=0.06, z=-0.28, skew=0.06)
    up = 0.52 * down
    if down > 0.25:
        for sd in (-1, 1):
            f.eye(sd, look=(0.1, 0.35 if t < 0.17 and t > 0.05 else 0.0), lid=0.30, tilt=0.15)
    for sd in (-1, 1):
        f.brows(sd, up=-0.02 + 0.12 * (1 - down) + (0.10 * keys(t, (0.0, 0), (0.40, 0), (0.46, 1), (0.58, 1), (0.64, 0)) if sd > 0 else 0) + (0.14 if down > 0.3 else 0) * 0, turn=-6, bow=0.05) if down < 0.35 else None
    y = glasses(A, up=up, tilt=-34 * clamp(down), size=1.0)
    # the glint over the lenses
    for sd in (-1, 1):
        u = once(t, 0.24, 0.40)
        if 0 < u < 1:
            c = -0.30 + 0.60 * smooth(u)
            q = np.array([(c - 0.10, -0.24), (c + 0.02, -0.24), (c + 0.14, 0.22), (c + 0.02, 0.22)])
            q[:, 0] = np.clip(q[:, 0], -0.24, 0.24) + 0.385 * sd
            q[:, 1] = np.clip(q[:, 1], -0.17, 0.14)
            m = pr._bent(slab_(q, -0.075, -0.07)).at(0, y, 0.20)
            S.put('glint' + str(sd), m, A.p.glint)
    twinkle(A, 'twinkle', [(0.98, -1.1, 0.52, 0.34, 0.36, 0.17), (1.15, -1.1, 0.30, 0.14, 0.40, 0.12)], t)


def slab_(o, a, b):
    return pr.slab(np.asarray(o, float), a, b)


# ---------------------------------------------------------------- wow
def wow(A, t):
    f, S = A.f, A.S
    # A look, a squash, and everything goes up: eyes out of his head, jaw to the floor, brows off the top of him.
    k = keys(t, (0.0, 0.0), (0.10, 0.0), (0.19, -0.6), (0.25, 1.0, lambda x: back(x, 2.6)), (0.80, 1.0), (0.90, -0.15), (0.96, 0.0))
    kk = clamp(k)
    tr = 0.012 * kk * wave(t, 34)
    S.warp = warp(squash=1 + 0.15 * k + 0.02 * kk * wave(t, 6), x=tr, pitch=-7 * kk, z=0.16 * bump(t, 0.20, 0.13, 0.4), lean=2 * wave(t, 2) * kk, size=0.86)
    blink = max(bump(t, 0.04, 0.05, 0.5), bump(t, 0.52, 0.045, 0.5), bump(t, 0.58, 0.045, 0.5), bump(t, 0.92, 0.05, 0.5))
    op = 0.05 + 0.62 * kk + 0.02 * wave(t, 8) * kk
    if op > 0.12:
        o = A.mouth(0.17 + 0.09 * kk, op, 0.0, z=-0.20, sharp=5.0, top=0.22)
        f.body(t, mouth=(o, 0.55), fire=1 + 0.42 * kk - 0.10 * min(k, 0), sway=1 - 0.35 * kk, licks=7, blush=0.3)
        f.inside_of(o, 0, 0, tongue=1.0, teeth=0.08 * kk)
    else:
        f.body(t, fire=1 + 0.1 * min(k, 0), licks=7, blush=0.3)
        f.smile(w=0.13, curve=-0.01, z=-0.26)
    for sd in (-1, 1):
        f.eye(sd, look=(0, 0.02), big=1 + 0.42 * k, pupil=1.0 - 0.50 * kk, lid=0.97 * blink, low=0.35 * blink, x=0.37 + 0.055 * kk, z=0.20 + 0.10 * kk)
        f.brows(sd, up=0.02 + 0.44 * k + 0.02 * wave(t, 6) * kk, turn=10 * kk, bow=0.07 + 0.03 * kk)
    # a ring of lines out of him, when it hits
    u = once(t, 0.225, 0.40)
    if u > 0:
        out = None
        for i in range(11):
            a = math.radians(-20 + 22 * i)
            r0, r1 = 1.35 + 0.75 * smooth(u), 1.35 + 0.75 * smooth(u) + 0.34 * math.sin(math.pi * min(u * 1.1, 1))
            if r1 - r0 < 0.02:
                continue
            c = np.array([(math.cos(a) * r * 0.98, 0.2, 0.42 + math.sin(a) * r * 1.05) for r in np.linspace(r0, r1, 8)])
            m = tube(c, np.linspace(0.02, 0.045, 8) * (1 - 0.6 * u), 8)
            out = m if out is None else out + m
        if out is not None:
            S.put('lines', out, A.p.spark, warp=False)


# ---------------------------------------------------------------- steaming
def angry(A, t):
    f, S, P = A.f, A.S, A.p
    # He fills up with red from the feet like a thermometer; at the top the whistle goes, steam out of both ears; it drains, and again.
    level = keys(t, (0.0, -0.35), (0.40, 1.55), (0.74, 1.55), (0.999, -0.35))
    blow = keys(t, (0.0, 0.0), (0.38, 0.0), (0.44, 1.0), (0.70, 1.0), (0.80, 0.0))
    boil = keys(t, (0.0, 0.1), (0.38, 1.0), (0.72, 1.0), (0.9, 0.1))
    sh = 0.020 * boil * wave(t, 40)
    S.warp = warp(squash=1 + 0.05 * keys(t, (0.0, 0), (0.36, -1.6), (0.43, 1.2, back), (0.72, 0.7), (0.9, 0)) + 0.018 * blow * wave(t, 20), x=sh, roll=1.6 * boil * wave(t, 23), lean=2 * wave(t, 1), pitch=5 - 4 * blow, size=0.94)
    red = lambda v: np.clip((level * 1.0 - (v[:, 2] + 0.08 * np.sin(5 * v[:, 0] + TAU * 3 * t))) / 0.28 + 0.5, 0, 1)
    o = A.mouth(0.34, 0.17 + 0.05 * blow + 0.012 * wave(t, 40) * boil, -0.055, z=-0.27, sharp=6, top=0.55)
    f.body(t, mad=red, mouth=(o, 0.3), fire=1 + 0.18 * boil, licks=7, blush=0)
    f.inside_of(o, 0, 0, teeth=0.13 + 0.02 * blow, low=0.12 + 0.02 * blow)
    em = clamp((level - 0.2) / 0.3)
    for sd in (-1, 1):
        tw = 0.10 * boil * wave(t, 9) if sd > 0 else 0
        f.eye(sd, look=(-0.18 * sd, -0.10), pupil=0.92 - 0.30 * em, lid=0.30 + tw * 0.5 - 0.05 * blow, tilt=0.9, low=0.10 + tw, mad=em)
        f.brows(sd, up=-0.10 - 0.02 * em + 0.02 * blow, turn=-25, bow=0.0, thick=0.058)
    puffs = None
    for sd in (-1, 1):
        for j in range(9):
            a = ((t - 0.40 - 0.040 * j) % 1.0) / 0.17
            if a < 1:
                r = 0.27 * (0.30 + 0.95 * a ** 0.7) * (1 - smooth(seg(a, 0.55, 1.0)))
                if r < 0.01:
                    continue
                m = pr.cloud(r, seed=j * 3 + (sd > 0)).rot('y', 90 * a * sd).at(sd * (0.90 + 0.78 * a ** 0.8), 0.10, 0.70 + 0.55 * a ** 1.3 + 0.05 * math.sin(j * 2.1))
                puffs = m if puffs is None else puffs + m
    if puffs is not None:
        S.put('steam', puffs, P.steam, warp=False)


# ---------------------------------------------------------------- hmm
def think(A, t):
    f, S = A.f, A.S
    # He strokes his chin; looks for it up on one side, up on the other; then one brow goes up at you.
    lx = keys(t, (0.0, 0.10), (0.10, 0.10), (0.17, -0.85), (0.38, -0.80), (0.46, 0.80), (0.66, 0.75), (0.74, 0.05), (0.98, 0.10))
    lz = keys(t, (0.0, -0.05), (0.10, -0.05), (0.17, 0.75), (0.28, 0.80), (0.38, 0.60), (0.42, 0.35), (0.46, 0.75), (0.66, 0.75), (0.74, -0.05), (0.98, -0.05))
    sly = keys(t, (0.0, 0.8), (0.12, 0.0), (0.70, 0.0), (0.78, 1.0, back), (0.97, 0.9))
    S.warp = warp(lean=-5 * lx * 0.6 + 2 * wave(t, 1), yaw=9 * lx, roll=5 * wave(t, 1, 0.55), pitch=-5 * lz, squash=1 + 0.015 * wave(t, 3))
    f.body(t, blush=0.2, licks=4)
    f.smile(w=0.20, curve=-0.02 - 0.02 * sly, x=0.02 + 0.03 * lx, z=-0.25, skew=-0.045 - 0.03 * sly, thick=0.040)
    blink = max(bump(t, 0.13, 0.05, 0.5), bump(t, 0.42, 0.05, 0.5), bump(t, 0.71, 0.05, 0.5))
    f.eye(-1, look=(lx, lz), lid=max(0.06, 0.95 * blink), low=0.3 * blink)
    f.eye(1, look=(lx, lz), lid=max(0.10 + 0.20 * sly, 0.95 * blink), low=0.10 * sly + 0.3 * blink)
    f.brows(-1, up=0.07 + 0.13 * sly + 0.03 * lz, turn=-4 + 8 * sly, bow=0.08)
    f.brows(1, up=-0.06 - 0.07 * sly + 0.03 * lz, turn=-13, bow=0.03)
    # the hand at his chin: a finger along the cheek, the thumb under
    rub = wave(t, 4, 0.1)
    f.hand('hand', dict(curl=[(26 + 5 * rub, 26, 14), (82, 90, 58), (84, 92, 60), (82, 92, 60)], apart=2, thumb=((-0.72, 0.66, 0.42), (-0.30, 0.94, 0.30))), side=-1, at=(-0.16 + 0.045 * rub, -1.25, -0.78 + 0.012 * rub),
           turn=(('z', 30), ('y', 30 + 3 * rub), ('x', -6)), size=0.98, warp=True, arm=0.06)
    # and a question mark comes and goes
    q = keys(t, (0.0, 0.0), (0.13, 0.0), (0.21, 1.0, lambda x: back(x, 2.6)), (0.68, 1.0), (0.74, 0.0))
    if q > 0.02:
        gold_words(A, 'ask', '?', 1.0, (1.32, -0.1, 1.30 + 0.05 * wave(t, 3)), k=(q, q), turn=12 + 9 * wave(t, 3, 0.2))


# ---------------------------------------------------------------- love it
def love(A, t):
    f, S = A.f, A.S
    beat = lambda t: max(math.exp(-9 * ((t * 5) % 1.0)) , 0.75 * math.exp(-9 * ((t * 5 - 0.24) % 1.0)))
    b = beat(t)
    S.warp = warp(lean=9 * wave(t, 1), roll=6 * wave(t, 1, 0.08), yaw=10 * wave(t, 1, 0.3), squash=1 + 0.035 * wave(t, 5, 0.1), z=0.03 * abs(wave(t, 2.5 * 2 / 2, 0)))
    o = A.mouth(0.42, 0.34 + 0.05 * b + 0.03 * wave(t, 2), 0.15, z=-0.26)
    f.body(t, mouth=(o, 0.48), blush=1.0)
    f.inside_of(o, 0, 0, teeth=0.11, tongue=1.0)
    for sd in (-1, 1):
        r = 0.315 * (1 + 0.20 * b)
        x, z = sd * 0.385, 0.20
        y = float(np.min(f.front([x, x, x], [z, z - 0.2, z + 0.1])))
        h = pr.puffy(pr.heart(r), 0.17 * (1 + 0.3 * b), 9).rot('y', -7 * sd)
        S.put('heart' + str(sd), h.at(x, y - 0.03, z), f.heart)
        f.brows(sd, up=0.10 + 0.05 * b, turn=8, bow=0.08)
    out = None
    for i in range(9):
        u = (2 * t + h1(i, 1)) % 1.0 if i % 3 else (t + h1(i, 2)) % 1.0
        r = 0.20 * (0.7 + 0.6 * h1(i, 3)) * min(u / 0.12, 1) * (1 - smooth(seg(u, 0.62, 1.0)))
        if r < 0.01:
            continue
        x = (h1(i, 4) * 2 - 1) * 1.15 + 0.14 * math.sin(TAU * (u * 1.5 + h1(i, 5)))
        m = pr.puffy(pr.heart(r, 40), r * 0.5, 6).rot('z', 40 * math.sin(TAU * (u + h1(i, 6)))).rot('y', 16 * math.sin(TAU * (u * 1.5 + h1(i, 5)))).at(x, 0.35 if i % 2 else -0.7, 0.75 + 1.75 * u)
        out = m if out is None else out + m
    if out is not None:
        S.put('hearts', out, f.heart, warp=False)


ACTS = {'cry': cry, 'cool': cool, 'wow': wow, 'angry': angry, 'think': think, 'love': love}
