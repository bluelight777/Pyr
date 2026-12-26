from acts7 import *


# ---------------------------------------------------------------- salty
def salty(A, t):
    f, S = A.f, A.S
    # A salt shaker that's enjoying this: over he goes, three good shakes, back up, and a look.
    TIP = ((0.0, 0.0), (0.05, -7.0), (0.17, 128.0, back), (0.56, 122.0), (0.61, 126.0), (0.73, 0.0, back), (0.999, 0.0))
    UP = ((0.0, 0.0), (0.05, -0.02), (0.17, 0.62), (0.58, 0.62), (0.73, 0.0), (0.999, 0.0))
    tip = keys(t, *TIP)
    over = smooth(seg(tip, 20, 105))
    shake = wave(t, 11) * over * keys(t, (0.0, 1.0), (0.545, 1.0), (0.60, 0.15), (0.70, 0.15), (0.999, 1.0))
    up = keys(t, *UP)
    land = ((t - 0.73) % 1.0) * LONG
    ring = hit(land, 6, 3.1) if land < 1.2 else 0
    smug = keys(t, (0.0, 1.0), (0.10, 0.5), (0.20, 0.0), (0.72, 0.0), (0.80, 1.0), (0.999, 1.0))
    ax = math.sin(math.radians(tip))
    W = rigid(at=(-0.12 - 0.42 * over + 0.06 * shake * ax, 0, 0.36 + up + 0.13 * shake), turns=(('x', 5 * (1 - over)), ('z', 7 * wave(t, 1) * (1 - over)), ('y', tip + 5 * shake)), squash=1 - 0.10 * ring, foot=-1.35, size=1.0)
    S.warp = W
    # glass, the salt in it, a steel top with holes
    S.put('jar', lathe(rounded([(1e-4, -1.32), (0.80, -1.32), (0.74, 0.50), (1e-4, 0.50)], 0.17, 7), 56), A.p.jar)
    lvl = 0.10 - 0.42 * smooth(seg(t, 0.17, 0.60)) + 0.42 * smooth(seg(t, 0.88, 0.999))
    salt = lathe(rounded([(1e-4, -1.24), (0.72, -1.24), (0.685, lvl), (1e-4, lvl)], 0.10, 6), 48)
    if over > 0.02:
        # (it runs to the top as he goes over)
        q = lathe(rounded([(1e-4, -0.62 - 0.2 * lvl), (0.70, -0.62 - 0.2 * lvl), (0.67, 0.46), (1e-4, 0.46)], 0.10, 6), 48)
        salt.v = salt.v * (1 - over) + q.v * over
    S.put('salt', tint(salt, '#ffffff'), A.p.soft)
    cap = lathe(rounded([(1e-4, 0.44), (0.80, 0.44), (0.82, 0.78), (0.76, 0.98), (0.50, 1.24), (1e-4, 1.32)], 0.10, 6), 56)
    S.put('cap', outward(cap), A.p.steel)
    ridges = []
    a = np.linspace(0, TAU, 65)
    for z in (0.53, 0.70):
        ridges.append(tube(np.stack([0.815 * np.cos(a), 0.815 * np.sin(a), np.full(65, z)], 1), 0.030, 8))
    S.put('ridges', group(*ridges), A.p.steel)
    holes = []
    for r, n in ((0.0, 1), (0.24, 6), (0.44, 11)):
        for i in range(n):
            w = TAU * i / max(n, 1)
            z = float(np.interp(r, [0, 0.25, 0.50], [1.318, 1.285, 1.225]))
            holes.append(ball(0.050, 0.050, 0.024, 12, 7).at(r * math.cos(w), r * math.sin(w), z))
    S.put('holes', group(*holes), A.p.outline)
    # his face, on the front of the glass
    f.front = lambda x, z: -np.sqrt(np.maximum(0.795 ** 2 - np.minimum(np.abs(np.asarray(x, float)), 0.7) ** 2, 0.02))
    f.lids = A.p.steel2
    f.EX, f.EZ = 0.29, -0.28
    for sd in (-1, 1):
        wink = bump(t, 0.84, 0.10, 0.35) if sd > 0 else 0
        if wink > 0.5:
            f.shut(sd, up=0.09, w=0.17, thick=0.042)
        else:
            f.eye(sd, look=(0.15 * smug, -0.1), big=0.80, pupil=1.0, lid=0.42 * smug + 0.10 + 0.4 * wink, tilt=0.35, low=0.12 * smug + 0.10 * over)
        f.brows(sd, up=-0.58 + 0.10 * (smug if sd > 0 else 0) + 0.02 * shake, turn=-15 + (12 * smug if sd > 0 else 0), bow=0.03, w=0.16, thick=0.040, x=0.29)
    f.EX, f.EZ = fl.Flame.EX, fl.Flame.EZ
    f.lids = None
    if over > 0.4:
        o = mouth_line(0.26, 0.20 + 0.03 * shake, 0.12) + np.array([0.0, -0.66])
        q = np.concatenate([o, o[:2]])
        n = len(o)
        c = o.mean(0)
        rim = f.on(o[:, 0], o[:, 1], 0.004)
        mid = np.array([[c[0], float(f.front(c[0], c[1])) - 0.004, c[1]]])
        i = np.arange(n)
        S.put('grin', M(np.concatenate([rim, mid]), np.stack([i, (i + 1) % n, np.full(n, n)], 1)), f.inside)
        u = np.linspace(-1, 1, 21)
        S.put('teeth', tube(f.on(0.22 * u, -0.66 + 0.115 * u ** 2 - 0.015, 0.012), 0.032, 8), f.teeth)
        S.put('lip', tube(f.on(q[:, 0], q[:, 1], 0.010), 0.020, 8), f.line)
    else:
        f.smile(w=0.22, curve=0.05, x=0.03, z=-0.68, skew=0.055, thick=0.034)
    # the salt, out of the holes and down on a heap
    grains = None
    ground = -1.36
    for i in range(120):
        a = 0.175 + 0.40 * (i / 120)
        s = ((t - a) % 1.0) * LONG
        if s > 0.62:
            continue
        sh_a = wave(a, 11)
        W_a = rigid(at=(-0.54, 0, 0.36 + keys(a, *UP) + 0.13 * sh_a), turns=(('y', keys(a, *TIP) + 5 * sh_a),), foot=-1.35)
        o_ = W_a(np.array([[(h1(i, 1) * 2 - 1) * 0.42, -0.1, 1.30]]))[0]
        p = o_ + np.array([0.25 + 0.7 * (h1(i, 2) - 0.4), -0.3, -0.5]) * s + np.array([0, 0, -4.6]) * s * s
        if p[2] < ground:
            continue
        m = ball(0.028 + 0.020 * h1(i, 3), nu=8, nv=6).at(*p)
        grains = m if grains is None else grains + m
    if grains is not None:
        S.put('grains', tint(grains, '#ffffff'), A.p.paper, warp=False)
    pile = keys(t, (0.0, 0.0), (0.27, 0.0), (0.64, 1.0), (0.88, 1.0), (0.97, 0.0))
    if pile > 0.02:
        r = 0.80 * pile ** 0.5
        prof = np.array([(1e-4, 0.42 * pile), (0.12 * r, 0.40 * pile), (0.45 * r, 0.22 * pile), (0.82 * r, 0.05 * pile), (r, 0.0)])
        m = lathe(spline(prof, 18)[::-1], 40)
        S.put('pile', tint(outward(m), '#ffffff').at(0.98, -0.35, ground - 0.02), A.p.paper, warp=False)


# ---------------------------------------------------------------- wake me up
def sleep(A, t):
    f, S = A.f, A.S
    # He breathes: the bubble at his nose grows and shrinks, and grows, and bursts. What? Where? And his eyes shut again.
    POP = 0.62
    breath = 0.5 - 0.5 * math.cos(TAU * (t / POP) * 2.5) if t < POP else 0.0
    grow = seg(t, 0.0, POP)
    awake = keys(t, (0.0, 0.0), (POP, 0.0), (POP + 0.022, 1.0), (0.78, 1.0), (0.93, 0.0), (0.999, 0.0))
    jump = bump(t, POP, 0.075, 0.35)
    droop = keys(t, (0.0, 1.0), (POP - 0.005, 1.0), (POP + 0.02, 0.0), (0.78, 0.0), (0.86, 0.45), (0.89, 0.25), (0.97, 1.0), (0.999, 1.0))
    look = keys(t, (0.0, 0.0), (POP + 0.03, 0.0), (POP + 0.065, -0.9), (POP + 0.10, -0.9), (POP + 0.135, 0.9), (0.78, 0.9), (0.83, 0.0), (0.999, 0.0))
    nod = keys(t, (0.0, 1.0), (POP, 1.0), (POP + 0.02, 0.0), (0.80, 0.0), (0.97, 1.0), (0.999, 1.0))
    W = warp(squash=1 + 0.055 * (breath - 0.5) * (1 - awake) + 0.15 * jump, pitch=10 * nod - 5 * awake, roll=8 * nod, lean=5 * nod + 1.5 * wave(t, 1), yaw=9 * look, z=0.20 * jump - 0.05, size=0.90)
    S.warp = W
    if awake > 0.4:
        o = A.mouth(0.13 + 0.05 * jump, 0.17 + 0.22 * jump, 0.0, z=-0.26, sharp=3.2, top=0.3)
        f.body(t, mouth=(o, 0.45), fire=1 + 0.30 * jump, licks=4, blush=0.3)
        f.inside_of(o, 0, 0, tongue=1.0)
    else:
        op = 0.07 + 0.10 * breath
        o = A.mouth(0.13, op, -0.02, x=0.02, z=-0.30, sharp=3.0, top=0.35)
        f.body(t, mouth=(o, 0.4), fire=0.88, sway=0.7, licks=4, blush=0.6)
        # (and he dribbles a little)
        S.put('drool', drop(0.055 + 0.02 * breath, 1.5).scale(1, 0.6, 1).at(0.15, float(f.front(0.15, -0.42)) - 0.03, -0.42 - 0.05 * grow), f.tear)
    for sd in (-1, 1):
        if droop > 0.9:
            f.shut(sd, up=-0.09, w=0.20, thick=0.050)
        else:
            f.eye(sd, look=(look, 0.05 + 0.5 * jump), big=1 + 0.22 * jump, pupil=1.0 - 0.45 * awake * (1 - seg(t, 0.74, 0.80)), lid=droop, low=0.25 * droop)
        f.brows(sd, up=0.02 + 0.20 * awake * (1 - 0.6 * droop), turn=8 - 4 * awake, bow=0.07)
    # his nightcap
    seat = rigid(at=(0.0, 0.0, 0.80 + 0.32 * jump), turns=(('y', -9), ('x', -4)), foot=0)
    for n, m in nightcap(t, jump):
        m.v = seat(m.v)
        S.put(n, m, A.p.soft)
    # the bubble
    if t < POP:
        r = 0.05 + 0.30 * (0.30 + 0.70 * grow) * (0.35 + 0.65 * breath) + 0.10 * seg(t, POP - 0.10, POP)
        r *= max(smooth(seg(t, 0.0, 0.06)), 0.01)
        wob = 0.03 * wave(t, 9)
        nz = np.array([0.08, float(f.front(0.08, -0.12)), -0.12])
        c = np.array([nz[0] + 0.55 * r, nz[1] - 0.85 * r, nz[2] - 0.25 * r])
        S.put('bubble', ball(r * (1 + wob), r, r * (1 - wob), 36, 24).at(*c), A.p.snot)
        S.put('bubshine', ball(r * 0.13, r * 0.06, r * 0.18, 14, 9).at(c[0] - 0.42 * r, c[1] - 0.84 * r, c[2] + 0.42 * r), A.p.glint)
    else:
        s = (t - POP) * LONG
        if s < 0.34:
            out = None
            c = W(np.array([[0.30, -1.25, -0.22]]))[0]
            for i in range(12):
                a = TAU * i / 12
                d = 0.42 + 1.5 * s * (1 - 0.8 * s)
                m = drop(0.055 * (1 - s / 0.34), 1.8, 12, 9).rot('y', 270 - math.degrees(a)).at(c[0] + d * math.cos(a), c[1], c[2] + d * math.sin(a))
                out = m if out is None else out + m
            S.put('burst', out, f.tear, warp=False)
    # Zs, till the bubble bursts, and again as he drops off
    for i in range(3):
        u = ((t if t < 0.8 else t - 1) / 0.62 * 1.5 + i / 3) % 1.0
        there = (1 - smooth(seg(t, POP - 0.01, POP + 0.02))) if t < 0.8 else smooth(seg(t, 0.93, 1.0))
        k = min(u / 0.2, 1) * (1 - smooth(seg(u, 0.75, 1.0))) * there
        if k > 0.03:
            s_ = (0.45 + 0.62 * u) * k
            p = (0.80 + 0.62 * u + 0.10 * math.sin(TAU * u * 1.5), -0.6, 1.05 + 1.15 * u)
            w = 12 * math.sin(TAU * u * 1.5)
            m = tint(pr.letters('Z', 'Chewy-Regular', 0.80, 0.05, 0.02), '#bfe3ff').scale(s_, s_, s_).rot('y', w).at(*p)
            e = pr.edging('Z', 'Chewy-Regular', 0.80, 0.045, 0.07).scale(s_, s_, s_).rot('y', w).at(p[0], p[1] + 0.05, p[2])
            S.put('z' + str(i), m, A.p.neon, warp=False)
            S.put('ze' + str(i), e, A.p.navy, warp=False)


def nightcap(t, jump):
    """Its end hangs over to the side, with a ball on it."""
    sw = 0.10 * wave(t, 2, 0.1) + 0.05 * wave(t, 4)
    c = spline([(0, 0, -0.05), (0.02, 0, 0.30), (0.12, 0, 0.62), (0.42 + 0.3 * sw, 0, 0.84), (0.78 + 0.6 * sw, -0.02, 0.66 + 0.5 * jump), (0.98 + sw, -0.04, 0.28 + 0.9 * jump)], 40)
    q = np.linspace(0, 1, 40)
    r = np.interp(q, [0, 0.12, 0.35, 0.6, 0.85, 1.0], [0.70, 0.66, 0.46, 0.27, 0.13, 0.06])
    # (its stripes: a ring of points belongs to one of them, so each has its own edge)
    parts = []
    for i in range(8):
        a, b = i * 5, min(i * 5 + 5, 39)
        fr = frames(c)
        th = np.linspace(0, TAU, 36, endpoint=False)
        rings = [c[j] + r[j] * (np.cos(th)[:, None] * fr[j][0] + np.sin(th)[:, None] * fr[j][1]) for j in range(a, b + 1)]
        parts.append(tint(M(np.concatenate(rings), grid_faces(b - a + 1, 36, wrap_v=True, flip=True)), '#2f55d8' if i % 2 == 0 else '#f4f7ff'))
    a = np.linspace(0, TAU, 49)
    band = tube(np.stack([0.70 * np.cos(a), 0.70 * np.sin(a), np.full(49, -0.02)], 1), 0.115, 12)
    pom = pr.cloud(0.19, seed=4).at(*(c[-1] + np.array([0.02, 0, -0.10])))
    return [('cap', group(*parts)), ('capband', tint(band, '#f4f7ff')), ('pom', tint(pom, '#ffffff'))]


# ---------------------------------------------------------------- chicken
def chicken(A, t):
    f, S = A.f, A.S
    # Bawk... bawk... BAWK! Wings, feathers, off the ground; and she's left something behind.
    CRY = 0.44
    panic = keys(t, (0.0, 0.0), (CRY - 0.05, 0.0), (CRY + 0.02, 1.0, back), (0.78, 1.0), (0.86, 0.0), (0.999, 0.0))
    crouch = bump(t, CRY - 0.085, 0.09, 0.7)
    peck = keys(t, (0.0, 0.0), (0.05, 0.0), (0.085, 1.0, back), (0.13, 0.0), (0.18, 0.0), (0.215, 1.0, back), (0.26, 0.0), (0.999, 0.0))
    look = keys(t, (0.0, -1.0), (0.13, -1.0), (0.17, 1.0), (0.30, 1.0), (0.35, 0.0), (0.84, 0.0), (0.90, -1.0), (0.999, -1.0))
    flap = wave(t, 16)
    fly = 0.46 * keys(t, (0.0, 0.0), (CRY, 0.0), (CRY + 0.09, 1.0), (0.66, 0.85), (0.79, 0.0), (0.999, 0.0)) + 0.05 * panic * wave(t, 16, 0.25)
    land = ((t - 0.79) % 1.0) * LONG
    ring = hit(land, 6, 3) if land < 1.2 else 0
    white, cream = '#fffaf0', '#ffe9c0'
    sway = 5 * wave(t, 2) * (1 - panic) + 9 * wave(t, 4) * panic
    W = rigid(at=(0.0, 0.05, 0.02 + fly), turns=(('z', 10 * look), ('x', 4 * peck), ('y', sway)), squash=1 - 0.16 * crouch - 0.12 * ring + 0.03 * panic * flap, foot=-0.80, size=1.06)
    S.warp = W
    hx, hz = 0.10 * look, 0.12 * panic - 0.05 * crouch
    hy = -0.32 * peck
    fd = Field((-1.35, -1.55, -1.05), (1.35, 1.1, 1.85), 0.042)
    fd.egg((0, 0.05, -0.18), (0.88, 0.80, 0.74))
    fd.egg((0, 0.0, 0.18), (0.66, 0.60, 0.56), k=0.25)
    neck = bezier((0, -0.02, 0.35), (hx * 0.4, hy * 0.3, 0.70), (hx, -0.08 + hy, 0.98 + hz), n=8)
    fd.rope(neck, np.linspace(0.52, 0.42, 8), k=0.18)
    fd.egg((hx, -0.10 + hy, 1.05 + hz), (0.46, 0.44, 0.45), k=0.12)
    # a ruff, and a tail
    for i in range(9):
        a = math.radians(-160 + 40 * i)
        p = np.array([hx * 0.5 + 0.44 * math.sin(a), 0.0 - 0.42 * math.cos(a), 0.66 + 0.5 * hz])
        q = p + np.array([0.20 * math.sin(a), -0.20 * math.cos(a), -0.26 - 0.04 * panic * flap])
        fd.rope(np.array([p, (p + q) / 2, q]), [0.13, 0.12, 0.05], k=0.05)
    for i, (a, l) in enumerate(((-38, 0.66), (-14, 0.82), (12, 0.80), (36, 0.62))):
        a = math.radians(a + 6 * wave(t, 8, i * 0.2) * panic)
        p = np.array([0.42 * math.sin(a), 0.66, 0.12])
        q = p + np.array([l * math.sin(a), 0.34, l * math.cos(a)])
        fd.rope(bezier(p, (p + q) / 2 + np.array([0, 0.16, 0]), q, n=8), np.linspace(0.19, 0.08, 8), k=0.08)
    m = fd.soften(1).mesh()
    z = m.v[:, 2]
    k = np.clip((0.0 - z) / 0.8, 0, 1)[:, None]
    c = np.array(lin(white)) * (1 - k) + np.array(lin(cream)) * k
    tail = (np.clip((m.v[:, 1] - 0.72) / 0.12, 0, 1) * np.clip((z - 0.35) / 0.2, 0, 1))[:, None]
    c = c * (1 - tail) + np.array(lin('#e0392e')) * tail
    m.att['col'] = np.concatenate([c, np.ones((len(c), 1))], 1).astype(F)
    S.put('hen', m, A.p.feather)
    head = np.array([hx, -0.10 + hy, 1.05 + hz])
    red = '#e3202c'
    # (her comb, seen from the front: its three points beside each other)
    comb = group(*[ball(0.10 * s_, 0.10, 0.185 * s_, 18, 12).rot('y', dx * 60).at(dx + 0.02 * wave(t, 16, dx) * panic, -0.06, dz) for dx, dz, s_ in ((-0.17, 0.44, 0.92), (0.0, 0.53, 1.15), (0.17, 0.44, 0.92))])
    S.put('comb', tint(comb, red).at(*head), A.p.gloss)
    beak = keys(t, (0.0, 0.0), (0.07, 0.0), (0.085, 0.8), (0.12, 0.0), (0.20, 0.0), (0.215, 0.8), (0.25, 0.0), (CRY - 0.02, 0.0), (CRY + 0.02, 1.0), (0.76, 1.0), (0.80, 0.0), (0.999, 0.0)) * (0.75 + 0.25 * wave(t, 14) if panic > 0.5 else 1)
    for n, s_, a in (('beakT', 1, 9 * beak), ('beakB', -1, -30 * beak)):
        c = np.linspace(0, 1, 9)
        b = tube(np.stack([0 * c, -0.34 * c, 0 * c], 1), 0.155 * (1 - c) ** 0.75 + 0.012, 20)
        b.v = b.v.copy()
        b.v[:, 2] *= 0.62
        b.v[:, 2] = np.maximum(b.v[:, 2], -0.004) if s_ > 0 else np.minimum(b.v[:, 2], 0.004)
        b.rot('x', -a).at(head[0], head[1] - 0.36, head[2] - 0.05)
        S.put(n, tint(b, '#ff9a14' if s_ > 0 else '#f07c08'), A.p.gloss)
    if beak > 0.1:
        S.put('throat', tint(ball(0.10, 0.06, 0.07 * beak, 16, 10).at(head[0], head[1] - 0.40, head[2] - 0.09), '#7a1018'), A.p.gloss)
    S.put('wattle', tint(group(*[ball(0.075, 0.06, 0.135, 16, 10).at(dx, 0, 0) for dx in (-0.07, 0.07)]).rot('y', 8 * wave(t, 6)).at(head[0], head[1] - 0.42, head[2] - 0.29 - 0.03 * beak), red), A.p.gloss)
    for sd in (-1, 1):
        ex, ey, ez = head[0] + sd * 0.215, head[1] - 0.33, head[2] + 0.10
        r = 0.135 * (1 + 0.34 * panic)
        S.put('hw' + str(sd), ball(r, r * 0.72, r * 1.12, 26, 16).at(ex, ey, ez), f.white)
        a = np.linspace(0, TAU, 33)
        S.put('hr' + str(sd), tube(np.stack([ex + r * np.cos(a), np.full(33, ey - 0.02), ez + 1.12 * r * np.sin(a)], 1), 0.012, 6), f.rim)
        px, pz = 0.42 * r * look * (1 - panic) + 0.25 * r * wave(t, 9, 0.2 * sd) * panic, -0.25 * r * peck
        rr = r * (0.62 - 0.30 * panic)
        S.put('hp' + str(sd), ball(rr, rr * 0.6, rr * 1.05, 20, 12).at(ex + px, ey - r * 0.52, ez + pz), f.black)
        S.put('hs' + str(sd), ball(rr * 0.32, nu=10, nv=7).at(ex + px - rr * 0.35, ey - r * 0.52 - rr * 0.50, ez + pz + rr * 0.40), f.shine)
        u = np.linspace(-1, 1, 11)
        tilt = math.radians((16 * panic - 12 * (1 - panic)) * -sd)
        bx, bz = 0.11 * u, 0.02 * (1 - u * u)
        S.put('hb' + str(sd), tube(np.stack([ex + bx * math.cos(tilt) - bz * math.sin(tilt), np.full(11, ey - 0.04), ez + 0.23 + 0.10 * panic + bx * math.sin(tilt) + bz * math.cos(tilt)], 1), 0.026 * (1 - 0.4 * np.abs(u) ** 3), 8), f.brow)
    # wings
    for sd in (-1, 1):
        lift = lerp(-62 + 5 * wave(t, 4), 26 + 44 * flap, panic)
        w = None
        for l, dz in ((0.86, 0.10), (0.82, -0.04), (0.70, -0.18), (0.54, -0.30)):
            c_ = bezier((0, 0, dz * 0.5), (l * 0.5, -0.05, dz + 0.07), (l, 0.02, dz * 1.35 - 0.02), n=9)
            p = tube(c_, np.linspace(0.155, 0.085, 9), 14, ry=0.62)
            w = p if w is None else w + p
        w = tint(w, white)
        if sd < 0:
            w.v = w.v * np.array([-1, 1, 1], F)
            w.f = [x[:, ::-1] for x in w.f]
        w.rot('y', -sd * lift).rot('z', -sd * (18 - 30 * panic)).at(sd * 0.66, -0.10, 0.22)
        S.put('wing' + str(sd), w, A.p.feather)
    # legs: they stand, or they run on the air
    for sd in (-1, 1):
        hip = W(np.array([[sd * 0.30, 0.0, -0.80]]))[0]
        run = wave(t, 9, 0.0 if sd > 0 else 0.5) * smooth(seg(fly, 0.06, 0.25))
        foot = np.array([sd * 0.37 + 0.16 * run, -0.05 + 0.26 * run, max(-1.38, hip[2] - 0.55 + 0.12 * abs(run))])
        parts = [tube(spline([hip + np.array([0, 0, 0.10]), (hip + foot) / 2 + np.array([0.03 * sd, 0.05, 0]), foot], 10), 0.055, 12)]
        for a in (-34, 0, 34, 180):
            r = math.radians(a)
            l = 0.26 if a != 180 else 0.14
            d = np.array([math.sin(r), -math.cos(r), -0.06 - 0.5 * abs(run)])
            parts.append(tube(np.array([foot, foot + d * l * 0.5 + np.array([0, 0, 0.02]), foot + d * l]), np.array([0.050, 0.044, 0.030]), 10))
        S.put('leg' + str(sd), tint(group(*parts), '#ff9a14'), A.p.gloss, warp=False)
    # feathers
    out = None
    long = 1.25
    for i in range(16):
        s = ((t - (CRY + 0.012 * i + 0.05 * h1(i, 9))) % 1.0) * LONG
        if s > long:
            continue
        sd = -1 if i % 2 else 1
        e = (1 - math.exp(-2.6 * s)) / 2.6
        p = np.array([sd * 0.9, -0.4, 0.5]) + np.array([sd * (1.0 + 2.2 * h1(i, 1)), -0.6 * h1(i, 2), 1.0 + 3.0 * h1(i, 3)]) * e + np.array([0.16 * math.sin(6 * s + i), 0, -1.15 * (s - e)])
        p[0] = max(-1.90, min(1.90, p[0]))
        k_ = max(min(s / 0.06, 1) * (1 - smooth(seg(s, long - 0.3, long))) * (0.7 + 0.5 * h1(i, 4)), 0.02)
        o = np.array([(0, -0.24), (0.075, -0.06), (0.080, 0.10), (0.0, 0.24), (-0.080, 0.10), (-0.075, -0.06)])
        g_ = pr.puffy(spline(o, 24, closed=True) * k_, 0.022 * k_, 5).rot('x', 50 * math.sin(5 * s + i)).rot('y', 60 * math.sin(3.4 * s + 2 * i) + 40 * i).at(*p)
        out = g_ if out is None else out + g_
    if out is not None:
        S.put('feathers', tint(out, white), A.p.feather, warp=False)
    # the egg that was under her (a golden one)
    k_ = keys(t, (0.0, 0.0), (CRY + 0.05, 0.0), (CRY + 0.10, 1.0, back), (0.93, 1.0), (0.985, 0.0), (0.999, 0.0))
    if k_ > 0.02:
        q = ((t - CRY - 0.07) % 1.0) * LONG
        rock = 16 * math.exp(-1.6 * q) * math.sin(TAU * 1.9 * q)
        e_ = ball(0.27 * k_, 0.27 * k_, 0.35 * k_, 30, 20)
        e_.v = e_.v.copy()
        e_.v[:, 0] *= 1 - 0.22 * np.clip(e_.v[:, 2] / 0.35, 0, 1)
        S.put('egg', e_.rot('y', rock).at(0.0, -0.62, -1.44 + 0.35 * k_), A.p.gold2, warp=False)


ACTS = {'salty': salty, 'sleep': sleep, 'chicken': chicken}
