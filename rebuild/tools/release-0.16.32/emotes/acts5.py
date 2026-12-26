from acts4 import *


# ---------------------------------------------------------------- deal with it
def shades(A, t):
    f, S = A.f, A.S
    # Down they come from heaven, slowly; he waits for them; they're on; and that's that.
    LAND = 0.36
    fall = keys(t, (0.0, 1.0), (0.06, 1.0), (LAND, 0.0, lambda x: x * x * (3 - 2 * x)), (0.90, 0.0), (0.995, 1.0, lambda x: x * x))
    on = LAND <= t < 0.90
    q = ((t - LAND) % 1.0) * LONG
    tick = hit(q, 7, 3) if q < 1.0 else 0
    swag = keys(t, (0.0, 0.0), (LAND, 0.0), (LAND + 0.11, 1.0), (0.86, 1.0), (0.93, 0.0))
    slow = wave((t - LAND) / 0.5, 1.5, 0.0) * swag
    W = warp(squash=1 - 0.035 * tick - 0.02 * max(0, slow), pitch=-9 * swag + 5 * max(0, slow) + 5 * tick, roll=-7 * swag, yaw=10 * swag, lean=5 * swag + 2 * wave(t, 1), size=0.88, z=0.26)
    S.warp = W
    grin = keys(t, (0.0, 0.0), (LAND + 0.03, 0.0), (LAND + 0.14, 1.0), (0.88, 1.0), (0.96, 0.0))
    if grin > 0.35:
        o = A.mouth(0.25 + 0.07 * grin, 0.18 * grin, 0.07, x=0.08, z=-0.30, skew=0.085, top=0.35, sharp=3)
        f.body(t, mouth=(o, 0.4), blush=0.2)
        f.inside_of(o, 0, 0, teeth=0.22 * grin)
    else:
        f.body(t, blush=0.2)
        f.smile(w=0.22 + 0.05 * grin, curve=0.03, x=0.05, z=-0.28, skew=0.05)
    if not on or fall > 0.02:
        blink = bump(t, 0.03, 0.05, 0.5)
        for sd in (-1, 1):
            f.eye(sd, look=(0.0, 0.95 * keys(t, (0.0, 0.0), (0.07, 0.0), (0.12, 1.0), (LAND - 0.08, 0.75), (LAND, 0.1), (0.90, 0.3), (0.95, 1.0), (0.999, 0.0))), lid=max(0.16, 0.95 * blink), tilt=0.1)
    for sd in (-1, 1):
        f.brows(sd, up=0.02 + 0.09 * fall * (t < LAND) + (0.13 * swag if sd > 0 else 0.03 * swag), turn=-5, bow=0.05)
    # (blocks, like the ones in the picture everybody knows)
    blk, wht = pr.pixelshades(0.066, 0.13)
    home = np.array([0.0, float(f.front(0.0, 0.2)) - 0.16, 0.20])
    if fall < 0.004:
        for n, m, mat in (('px', blk, A.p.outline), ('pxw', wht, A.p.glint2)):
            m.v = m.v.copy()
            m.v[:, 1] += 0.16 * m.v[:, 0] ** 2
            S.put(n, m.at(*home), mat, smooth=False)
    else:
        a = W(home[None])[0]
        up = 2.75 * fall
        for n, m, mat in (('px', blk, A.p.outline), ('pxw', wht, A.p.glint2)):
            m.rot('y', 7 * math.sin(TAU * fall * 1.5) * min(1, fall * 4)).rot('z', 22 * math.sin(TAU * fall) * min(1, fall * 4)).at(a[0] + 0.22 * math.sin(TAU * fall * 1.5) * min(1, fall * 3), a[1] - 0.1 * min(1, fall * 5), a[2] + up)
            S.put(n, m, mat, warp=False, smooth=False)
    # and the words under him
    for i, (word, x, a0) in enumerate((('DEAL WITH IT', 0.0, LAND + 0.09),)):
        k = keys(t, (0.0, 0.0), (a0, 0.0), (a0 + 0.055, 1.0, lambda x: back(x, 2.4)), (0.885 + 0.01 * i, 1.0), (0.925 + 0.01 * i, 0.0))
        if k > 0.02:
            m = pr.letters(word, 'PassionOne-Bold', 0.60, 0.05, 0.012)
            e = pr.edging(word, 'PassionOne-Bold', 0.60, 0.045, 0.060)
            for n, w_, mat, b_ in (('w', m, A.p.white, 0.0), ('we', e, A.p.outline, 0.06)):
                w_.scale(k, 1, k).rot('x', -6).at(x, -1.35 + b_, -0.94)
                S.put(n + str(i), w_, mat, warp=False)
    twinkle(A, 'twinkle', [(0.86, -1.3, 0.62, 0.34, LAND + 0.02, 0.17), (-0.78, -1.3, 0.50, 0.20, LAND + 0.06, 0.13)], t)


# ---------------------------------------------------------------- on fire
def onfire(A, t):
    f, S = A.f, A.S
    # He gathers it in, shaking, and lets it go: he burns blue, the hottest there is, and everything behind him with him.
    GO = 0.20
    gather = keys(t, (0.0, 0.1), (0.16, 1.0), (GO, 0.0), (0.92, 0.0), (0.999, 0.1))
    blue = keys(t, (0.0, 0.0), (GO - 0.005, 0.0), (GO + 0.045, 1.0), (0.78, 1.0), (0.90, 0.0))
    since = ((t - GO) % 1.0) * LONG
    kick = hit(since, 4.2, 2.6) if since < 1.8 else 0
    roar = keys(t, (0.0, 0.0), (GO, 0.0), (GO + 0.04, 1.0, back), (0.70, 1.0), (0.84, 0.0))
    pump = max(0, wave(t, 5, 0.1)) * roar
    sh = 0.018 * gather * wave(t, 40) + 0.010 * roar * wave(t, 34)
    S.warp = warp(squash=1 - 0.17 * gather + 0.10 * kick + 0.03 * pump, x=sh, pitch=8 * gather - 9 * roar, lean=2.5 * roar * wave(t, 2.5 * 2), size=0.78, z=-0.10 + 0.05 * pump)
    fire = 1 - 0.32 * gather + 0.55 * blue + 0.10 * pump
    rise = lambda v: np.clip(blue * 1.35 - 0.25 * (1 - blue) * (v[:, 2] + 1), 0, 1)
    if blue > 0.03:
        blaze(A, t, fire=0.55 + 0.72 * blue + 0.12 * pump, at=(0, 1.15, -0.16), size=0.72 + 0.12 * blue, wide=0.70 + 0.32 * blue, licks=7, blue=blue)
    if roar > 0.12:
        op = 0.10 + 0.40 * roar + 0.04 * wave(t, 14) * roar
        o = A.mouth(0.36 + 0.07 * roar, op, 0.13, z=-0.24 + 0.04 * roar, top=0.22, sharp=3.0)
        f.body(t, hot=rise, mouth=(o, 0.5), fire=fire, licks=8, sway=1 + 0.2 * blue, blush=0)
        f.inside_of(o, 0, 0, teeth=0.12, tongue=0.9 * roar)
    else:
        o = A.mouth(0.27 - 0.03 * gather, 0.13 + 0.04 * gather, 0.0, z=-0.28, sharp=6, top=0.5)
        f.body(t, hot=rise, mouth=(o, 0.3), fire=fire, licks=8, sway=1 - 0.4 * gather, blush=0.4 * gather)
        f.inside_of(o, 0, 0, teeth=0.12, low=0.10)
    f.lids = f.lidc['hot'] if blue > 0.5 else None
    for sd in (-1, 1):
        if gather > 0.55:
            f.shut(sd, up=-0.05, w=0.20, turn=16, thick=0.052)
        else:
            f.eye(sd, look=(0, 0), pupil=0.92 - 0.25 * roar, lid=0.16 * roar + 0.10, tilt=0.65 * (0.3 + 0.7 * roar), mad=0)
        f.brows(sd, up=-0.05 - 0.05 * gather + 0.02 * roar, turn=-20 * max(gather, roar), bow=0.02, thick=0.054)
        k = roar
        lo = np.array([sd * (0.84 - 0.11 * gather) + sh, -0.70, -0.52 - 0.09 * gather])
        hi = np.array([sd * 1.00 + sh, -0.58, 0.40 + 0.15 * pump])
        at = lo + (hi - lo) * k
        f.hand('hand' + str(sd), 'fist', side=sd, at=at, turn=(('x', 12 * (1 - k)), ('y', sd * (16 * k - 14 * (1 - k)))), size=0.55, blue=blue, arm=0.10)
    # sparks: drawn in, then thrown out
    out = None
    for i in range(26):
        a = TAU * h1(i)
        if t < GO:
            u = (t / GO * 1.6 + h1(i, 2)) % 1.0
            r = 2.0 * (1 - u) ** 1.4 + 0.7
            k = math.sin(math.pi * u) * seg(t, 0.0, 0.05) * (1 - seg(t, GO - 0.03, GO))
            p, s = (math.cos(a) * r, -0.3, 0.35 + math.sin(a) * r * 0.9), 0.040 * k
        elif since < 0.95:
            u = since / 0.95
            r = 0.8 + (1.0 + 0.9 * h1(i, 3)) * (1 - (1 - u) ** 2.2)
            p, s = (math.cos(a) * r, -0.6, 0.35 + math.sin(a) * r * 0.95), 0.060 * (1 - u) ** 1.2
        else:
            continue
        if s > 0.004:
            m = ball(s, nu=10, nv=7).at(*p)
            out = m if out is None else out + m
    if out is not None:
        S.put('sparks', out, A.p.spark if t < GO else A.p.sparkblue, warp=False)


# ---------------------------------------------------------------- victory dance
def shoe(A, name, at, turn=0.0, tip=0.0, side=1):
    m = tint(ball(0.175, 0.26, 0.115, 26, 14).at(0, -0.08, 0.0), '#e02838')
    s = tint(ball(0.182, 0.268, 0.055, 26, 10).at(0, -0.08, -0.07), '#ffffff')
    c = tint(ball(0.10, 0.10, 0.085, 18, 10).at(0, -0.265, 0.012), '#ffffff')
    g = group(m, s, c).rot('x', tip).rot('z', turn).at(*at)
    A.S.put(name, g, A.p.gloss, warp=False)


def dance(A, t):
    f, S = A.f, A.S
    # Eight beats: four from side to side with his arms going, a spin on five and six, and a dab on each side.
    b = t * 8
    sway = keys(t, (0.0, -1.0), (0.125, 1.0), (0.25, -1.0), (0.375, 1.0), (0.5, 0.0), (0.72, 0.0), (0.90, 0.0), (0.93, -0.4), ease=smoother)
    dabL = keys(t, (0.0, 0.0), (0.715, 0.0), (0.755, 1.0, back), (0.82, 1.0), (0.855, 0.0))
    dabR = keys(t, (0.0, 0.0), (0.84, 0.0), (0.88, 1.0, back), (0.945, 1.0), (0.99, 0.0))
    dab = dabR - dabL
    d = abs(dab)
    spin = 360 * smoother(seg(t, 0.49, 0.70))
    hop = 0.34 * math.sin(math.pi * seg(t, 0.51, 0.68)) if 0.51 < t < 0.68 else 0
    dip = (0.5 + 0.5 * math.cos(TAU * b)) * (1 - seg(t, 0.47, 0.52) + seg(t, 0.68, 0.72))
    sq = 1 - 0.085 * dip + 0.06 * math.sin(math.pi * seg(t, 0.51, 0.68)) - 0.10 * bump(t, 0.455, 0.065, 0.6) - 0.10 * bump(t, 0.675, 0.05, 0.3)
    lean = -13 * sway + 24 * dab
    W = warp(squash=sq, lean=lean, roll=-5 * sway + 6 * dab, yaw=spin - 10 * sway - 16 * dab, pitch=11 * d - 3, x=0.20 * sway - 0.10 * dab, z=0.26 + hop, size=0.72)
    S.warp = W
    o = A.mouth(0.42, 0.33 + 0.05 * wave(t, 8), 0.16, z=-0.24)
    f.body(t, mouth=(o, 0.48), blush=0.7, sway=1.2, wind=-0.10 * sway)
    f.inside_of(o, 0, 0, teeth=0.11, tongue=1.0)
    for sd in (-1, 1):
        f.shut(sd, up=0.14, w=0.20)
        f.brows(sd, up=0.05 + 0.03 * wave(t, 8), turn=6, bow=0.08)
    hip = W(np.array([[-0.42, 0.0, -0.80], [0.42, 0.0, -0.80]]))
    for i, sd in enumerate((-1, 1)):
        lift = 0.0
        if t < 0.47:
            lift = 0.16 * max(0.0, -sd * wave(t, 4, 0.0))
        c, s_ = math.cos(math.radians(spin)), math.sin(math.radians(spin))
        x, y = sd * 0.40, 0.0
        foot = np.array([x * c + 0.06 * sway - 0.04 * dab, x * s_ - 0.05, -0.99 + lift + hop * 0.9])
        S.put
        shoe(A, 'shoe' + str(sd), foot + np.array([0, -0.02, 0.0]), turn=spin + sd * 16, tip=-20 * (lift > 0.02) * lift / 0.16)
        knee = (hip[i] + foot) / 2 + np.array([sd * 0.05 * c, -0.10, 0.0])
        f.limb('leg' + str(sd), [hip[i], knee, foot + np.array([0, 0.03, 0.06])], 0.085)
    # arms: up and down in turn; then flung out and across for the dab
    sh = W(np.array([[-0.86, -0.20, 0.02], [0.86, -0.20, 0.02]]))
    for i, sd in enumerate((-1, 1)):
        up = 0.5 + 0.5 * wave(t, 4, 0.0 if sd > 0 else 0.5)
        a = np.array([sd * (1.08 - 0.05 * up), -0.45, 0.18 + 1.02 * up])
        b_ = np.array([sd * 1.16, -0.35, 0.72])
        k = smooth(seg(t, 0.45, 0.52)) * (1 - smooth(seg(t, 0.93, 1.0)))
        h = a + (b_ - a) * k
        if t > 0.5 and t < 0.71:
            c, s_ = math.cos(math.radians(spin)), math.sin(math.radians(spin))
            r = np.array([sd * 0.95, -0.20])
            h = np.array([r[0] * c - r[1] * s_, r[0] * s_ + r[1] * c - 0.1, 0.42 + hop])
        for amt, way in ((dabL, -1), (dabR, 1)):
            if amt > 0.01:
                # (`way`: the side he throws his arm out to)
                far = np.array([way * 1.62, -0.30, 1.36])
                near = np.array([way * 0.62, -0.98, 0.72])
                h = h + ((far if sd == way else near) - h) * clamp(amt)
        el = (sh[i] + h) / 2 + np.array([sd * 0.13 * (1 - d), -0.10, -0.12 * (1 - d) + 0.06 * d])
        f.limb('arm' + str(sd), [sh[i], el, h], 0.082)
        dr = h - el
        ang = math.degrees(math.atan2(dr[0], dr[2]))
        f.hand('hand' + str(sd), 'fist' if d < 0.5 else 'flat', side=sd, at=h + 0.10 * dr / (np.linalg.norm(dr) + 1e-6), turn=(('y', ang),), size=0.42, arm=0.0)
    # notes going up
    out = None
    for i in range(6):
        u = (t * (1 + i % 2) + h1(i, 1)) % 1.0
        r = 0.42 * min(u / 0.15, 1) * (1 - smooth(seg(u, 0.7, 1.0)))
        if r < 0.03:
            continue
        x = (-1 if i % 2 else 1) * (1.25 + 0.45 * h1(i, 2)) + 0.12 * math.sin(TAU * 2 * u)
        head = ball(0.20, 0.10, 0.15, 18, 10).rot('y', -20)
        st_ = tube(np.array([(0.17, 0, 0.02), (0.17, 0, 0.42), (0.17, 0, 0.80)]), 0.035, 8)
        fl_ = tube(spline([(0.17, 0, 0.80), (0.30, 0, 0.62), (0.40, 0, 0.42)], 8), np.linspace(0.05, 0.02, 8), 8)
        m = group(head, st_, fl_).scale(r, r, r).rot('y', 16 * math.sin(TAU * (2 * u + h1(i, 3)))).at(x, -0.2, 0.10 + 2.0 * u)
        m = tint(m, ['#ff5fa8', '#5fd0ff', '#ffd23a', '#8dff7a', '#c48bff', '#ff9a4a'][i])
        out = m if out is None else out + m
    if out is not None:
        S.put('notes', out, A.p.neon, warp=False)


# ---------------------------------------------------------------- rolling on the floor
def rofl(A, t):
    f, S = A.f, A.S
    # On his back, side to side, feet in the air, a fist on the floor, and he can't stop.
    rock = wave(t, 2, 0.0)
    ha = wave(t, 11)
    roll = 74 + 26 * rock
    mid = np.array([-0.18 + 0.30 * rock, 0.0, -0.34 + 0.05 * abs(wave(t, 11, 0.1))])
    sq = 1 + 0.055 * ha
    k = 1 / math.sqrt(sq)
    R = rotm('y', roll).T
    Y = rotm('z', 16 * rock).T
    size = 0.84

    def W(v):
        v = np.asarray(v, float).copy()
        v[:, 2] = v[:, 2] * sq
        v[:, 0] *= k
        v[:, 1] *= k
        # (his fire goes up, however he lies)
        h = np.clip((v[:, 2] - 0.55) / 1.7, 0, 1.3)
        v = v @ Y
        v = v @ R
        v[:, 2] += 0.85 * h ** 1.7
        v[:, 0] -= 0.32 * h ** 1.5
        return v * size + mid
    S.warp = W
    o = A.mouth(0.50, 0.50 + 0.08 * ha, 0.17, z=-0.20)
    f.body(t, mouth=(o, 0.50), blush=0.9, sway=1.1, fire=0.88)
    f.inside_of(o, 0, 0, teeth=0.12, tongue=1.0, wag=0.03 * ha)
    for sd in (-1, 1):
        f.shut(sd, up=0.15 + 0.03 * ha, w=0.21, turn=5)
        f.brows(sd, up=0.06 + 0.03 * ha, turn=14, bow=0.07)
        d = drop(0.14 * (1 + 0.08 * wave(t, 11, 0.3)), 2.1).rot('y', -sd * (52 + 8 * ha)).scale(1, 0.7, 1).at(sd * 0.66, float(f.front(sd * 0.66, 0.10)) - 0.02, 0.11)
        S.put('tear' + str(sd), d, f.tear)
    # feet kicking
    base = W(np.array([[-0.38, -0.10, -0.86], [0.38, -0.10, -0.86]]))
    for i, sd in enumerate((-1, 1)):
        kick = wave(t, 5, 0.0 if sd > 0 else 0.5)
        dv = np.array([-0.52 - 0.06 * kick, -0.12, 0.10 + 0.36 * kick])
        foot = base[i] + dv
        f.limb('leg' + str(sd), [base[i], base[i] + dv * 0.5 + np.array([0, -0.04, 0.07]), foot], 0.10)
        m = tint(ball(0.13, 0.17, 0.22, 24, 14).at(0, 0, 0.05), '#e02838')
        s2 = tint(ball(0.06, 0.175, 0.23, 24, 12).at(-0.10, 0, 0.05), '#ffffff')
        S.put('shoe' + str(sd), group(m, s2).rot('y', -14 + 26 * kick).at(*(foot + np.array([-0.06, 0, 0.06]))), A.p.gloss, warp=False)
    # the fist on the floor, the other hand on his belly
    hit = max(0.0, wave(t, 6, 0.0)) ** 0.7
    at = np.array([0.72 + 0.20 * rock, -1.18, -1.10 + 0.52 * hit])
    top = W(np.array([[0.62, -0.62, 0.10]]))[0]
    f.limb('arm1', [top, (top + at) / 2 + np.array([0.18, -0.10, 0.10]), at + np.array([0, 0.05, 0.10])], 0.095)
    f.hand('fist', 'fist', side=1, at=at, turn=(('x', 14), ('y', 178)), size=0.50, arm=0.0)
    u = ((t * 6 - 0.52) % 1.0) / 0.40
    if u < 1:
        out = None
        for a in (-62, -30, 30, 62):
            r0, r1 = 0.20 + 0.20 * u, 0.32 + 0.30 * u
            c = np.array([(math.sin(math.radians(a)) * r, 0, math.cos(math.radians(a)) * r * 0.6) for r in (r0, (r0 + r1) / 2, r1)])
            m = tube(c, 0.022 * (1 - u) + 0.003, 8)
            out = m if out is None else out + m
        S.put('thud', out.at(at[0], -1.35, -1.24), A.p.spark, warp=False)
    fl_ = [0.02 + 0.045 * i for i in range(21)]

    def start(a, i):
        sd = -1 if i % 2 else 1
        return (0.35 + 0.30 * wave(a, 2), -0.95, 0.02 + sd * 0.42)

    def vel(i):
        return (0.5 + 1.6 * h1(i), -0.2, 1.6 + 1.6 * h1(i, 2)) if i % 2 == 0 else (-0.4 - 1.2 * h1(i), -0.3, 1.9 + 1.4 * h1(i, 2))
    drops(A, 'spray', fling(fl_, t, 0.52, start, vel), lambda i: 0.05 + 0.03 * h1(i, 3), f.tear)


ACTS = {'shades': shades, 'fire': onfire, 'dance': dance, 'rofl': rofl}
