from acts5 import *


# ---------------------------------------------------------------- crying a river
def pool(A, t, level, R=1.72, foot=-1.42):
    """The water he's made: a round pool that stands by itself, `level` high, with waves on it."""
    if level < foot + 0.10:
        return None
    prof = rounded([(1e-4, foot), (R, foot), (R * 1.03, level), (1e-4, level)], 0.16, 7)
    # (more rings across its top, for the waves)
    i = np.argmax(prof[:, 1] > level - 1e-6) if np.any(prof[:, 1] > level - 1e-6) else len(prof) - 2
    top = np.stack([np.linspace(prof[i, 0], 1e-3, 26), np.full(26, level)], 1)
    prof = np.concatenate([prof[:i], top])
    m = lathe(prof, 72)
    v = m.v
    r = np.hypot(v[:, 0], v[:, 1])
    a = np.arctan2(v[:, 1], v[:, 0])
    w = np.clip((v[:, 2] - (level - 0.30)) / 0.30, 0, 1)
    v[:, 2] += w * (0.045 * np.sin(3.2 * v[:, 0] + TAU * 4 * t) + 0.030 * np.sin(5.1 * v[:, 0] - TAU * 5 * t + 2 * v[:, 1]) + 0.022 * np.sin(4 * a + TAU * 3 * t))
    k = 1 + 0.018 * np.sin(5 * a + TAU * 2 * t) * np.clip((v[:, 2] - foot) / 0.4, 0, 1)
    v[:, 0] *= k
    v[:, 1] *= k * 0.62
    return outward(M(v, m.f))


def river(A, t):
    f, S = A.f, A.S
    # He starts it, and it won't stop: it's up to his chin, over his mouth, over his eyes, and on goes the snorkel. The river card goes by. Then somebody pulls the plug.
    level = keys(t, (0.0, -1.10), (0.06, -1.05), (0.50, -0.06), (0.80, 0.00), (0.93, -1.25), (0.999, -1.12), ease=lambda x: x * x * (3 - 2 * x) * 0.6 + 0.4 * x)
    under = keys(t, (0.0, 0.0), (0.44, 0.0), (0.485, 1.0, back), (0.80, 1.0), (0.845, 0.0))        # the mask's on
    flow = keys(t, (0.0, 1.0), (0.44, 1.0), (0.50, 0.0), (0.88, 0.0), (0.97, 1.0))
    sob = wave(t, 8)
    float_ = smooth(clamp((level + 1.0) / 0.9))
    W = warp(squash=1 + 0.045 * sob * flow, pitch=-8 * flow, lean=3 * wave(t, 2) * float_, roll=5 * wave(t, 2, 0.2) * float_, z=-0.30 + 0.38 * float_ + 0.05 * wave(t, 3) * float_, size=0.90, y=0.15)
    S.warp = W
    if flow > 0.10:
        o = A.mouth(0.30 + 0.10 * flow, 0.10 + 0.38 * flow + 0.05 * sob * flow, -0.14, z=-0.22, sharp=3.4, top=0.20)
        f.body(t, mouth=(o, 0.5), fire=0.86, sway=0.9, blush=0.9)
        f.inside_of(o, 0, 0, tongue=1.1, wag=0.03 * wave(t, 16))
    else:
        f.body(t, fire=0.86, sway=0.9, blush=0.9)
        f.smile(w=0.10, curve=0.0, z=-0.26)
    if under > 0.05:
        # mask and snorkel
        k = 0.4 + 0.6 * under
        y = float(np.min(f.front(np.array([-0.4, 0, 0.4]), np.array([0.2, 0.2, 0.2]))))
        rim = roundish(0.70 * k, 0.40 * k, 0.24 * k)
        gl = pr.slab(rim * np.array([0.90, 0.86]), 0.0, 0.03)
        for m, n, mat in ((group(tube3(rim, 0.075 * k), tube3(rim * np.array([0.93, 0.90]), 0.045 * k)), 'maskrim', A.p.rubber), (gl, 'maskglass', A.p.lens)):
            S.put(n, bent(m, 0.26).at(0, y - 0.19, 0.20), mat)
        pipe = spline([(0.20, y - 0.10, -0.30), (0.55, y - 0.24, -0.34), (0.86, y + 0.05, -0.10), (0.92, y + 0.30, 0.55), (0.92, y + 0.34, 1.30)], 40)
        S.put('pipe', tube(pipe, 0.072 * under, 14), A.p.rubber2)
        S.put('pipetop', tube(pipe[-7:], 0.082 * under, 14), A.p.rubber3)
        for sd in (-1, 1):
            blink = max(bump(t, 0.60, 0.04, 0.5), bump(t, 0.655, 0.04, 0.5))
            f.eye(sd, look=(keys(t, (0.0, 0.0), (0.52, 0.0), (0.58, -0.9), (0.76, 0.9), (0.82, 0.0)), 0.0), lid=max(0.05, 0.95 * blink), big=0.92)
        # what he breathes out
        out = None
        for i in range(9):
            u = ((t - 0.52) * 7 + h1(i, 1) * 1.2 - (i % 3) * 0.12) % 1.0
            if 0.52 < t < 0.83:
                tip = W(pipe[-1:])[0]
                r = (0.055 + 0.04 * h1(i, 2)) * math.sin(math.pi * u) ** 0.6
                if r > 0.008:
                    m = ball(r, nu=14, nv=9).at(tip[0] + 0.10 * math.sin(TAU * u + i), tip[1], tip[2] + 0.06 + 0.60 * u)
                    out = m if out is None else out + m
        if out is not None:
            S.put('bubbles', out, A.p.bubble, warp=False)
    else:
        for sd in (-1, 1):
            f.shut(sd, up=-0.07, w=0.21, turn=-12, thick=0.055)
    for sd in (-1, 1):
        if under < 0.4:
            f.brows(sd, up=0.03 + 0.03 * sob, turn=28, bow=0.03)
    # the falls
    if flow > 0.04:
        for sd in (-1, 1):
            zz = np.linspace(0.13, -0.98, 26)
            xx = sd * (0.40 + 0.10 * smoothv((0.13 - zz) / 0.7))
            yy = f.front(xx, zz) - 0.05
            rr = flow * 0.125 * (1 + 0.16 * np.sin(TAU * (2.2 * (0.13 - zz) - 9 * t)) + 0.06 * np.sin(TAU * (5 * (0.13 - zz) - 13 * t))) * np.minimum(1, (0.16 - zz) / 0.10)
            S.put('fall' + str(sd), tube(np.stack([xx, yy, zz], 1), np.maximum(rr, 0.01), 16, ry=0.55), f.tear)
    p = pool(A, t, level)
    if p is not None:
        S.put('pool', p, A.p.pool, warp=False)
    # the river card, going by on it
    u = seg(t, 0.50, 0.82)
    if 0 < u < 1:
        x = 1.75 - 3.5 * u
        k = min(u / 0.12, 1) * min((1 - u) / 0.12, 1)
        c = pr.card('2', 'c', back='#b3122a').scale(0.50 * k, 0.50 * k, 0.50 * k).rot('x', -48).rot('y', 14 * wave(t, 6)).rot('z', 40 * u - 20).at(x, -1.02, level + 0.10 + 0.05 * wave(t, 5))
        S.put('card', c, A.p.gloss, warp=False)
    at = [0.02 + 0.021 * i for i in range(21)]

    def start(a, i):
        sd = -1 if i % 2 else 1
        lv = keys(a, (0.0, -1.10), (0.06, -1.05), (0.50, -0.06), (0.999, -0.06))
        return (sd * 0.52, -1.05, lv + 0.02)

    def vel(i):
        sd = -1 if i % 2 else 1
        return (sd * (0.2 + 1.2 * h1(i)), -0.4, 1.2 + 1.1 * h1(i, 2))
    drops(A, 'splash', fling(at, t, 0.36, start, vel), lambda i: 0.04 + 0.03 * h1(i, 3), f.tear)


def smoothv(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def roundish(w, h, r):
    return pr.roundrect(w, h, r, 10)


def tube3(o, r):
    c = np.stack([o[:, 0], np.zeros(len(o)), o[:, 1]], 1)
    return tube(np.concatenate([c, c[:2]]), r, 10)


def bent(m, k):
    m.v = m.v.copy()
    m.v[:, 1] += k * m.v[:, 0] ** 2
    return m


# ---------------------------------------------------------------- mind blown
def mindblown(A, t):
    f, S = A.f, A.S
    # It's dawning on him; it's too big for his head; and there it goes, up in a cloud. What's left of him smokes, then catches again.
    BOOM = 0.24
    since = ((t - BOOM) % 1.0) * LONG
    swell = keys(t, (0.0, 0.0), (0.06, 0.0), (0.225, 1.0, lambda x: x * x), (BOOM + 0.012, 0.0), (0.999, 0.0))
    open_ = keys(t, (0.0, 0.0), (BOOM - 0.004, 0.0), (BOOM + 0.02, 1.0), (0.78, 1.0), (0.845, 0.0))
    kick = hit(since, 5, 2.8) if since < 1.4 else 0
    sh = 0.024 * swell * wave(t, 42)
    dazed = keys(t, (0.0, 0.0), (0.34, 0.0), (0.44, 1.0), (0.78, 1.0), (0.86, 0.0))
    W = warp(squash=1 - 0.20 * kick + 0.05 * swell, x=sh, pitch=-6 * swell + 3 * dazed, lean=4 * dazed * wave(t, 3), roll=4 * dazed * wave(t, 3, 0.2), size=0.80, z=-0.10)
    S.warp = W
    grow = keys(t, (0.0, 1.0), (BOOM - 0.004, 1.0), (BOOM + 0.012, 0.0), (0.80, 0.0), (0.875, 1.12, back), (0.95, 1.0))
    fire = 0.10 + 0.90 * grow

    def bulge(fd):
        if swell > 0.02:
            q = 0.5 + 0.5 * wave(t, 21)
            fd.egg((0.30 * wave(t, 5), 0, 0.78), (0.62 * swell + 0.08 * q * swell, 0.5 * swell, 0.40 * swell), k=0.25)
            fd.egg((-0.62, 0, 0.42), (0.34 * swell, 0.30, 0.30 * swell * (0.8 + 0.3 * q)), k=0.2)
            fd.egg((0.62, 0, 0.46), (0.34 * swell, 0.30, 0.30 * swell * (1.1 - 0.3 * q)), k=0.2)
        if open_ > 0.02:
            # the top of his head's off: a crater
            bx = fd.box((-1, -1, 0.35), (1, 1, 1.5))
            x, y, z = fd.pts(bx)
            fd.cut(bx, 0.62 - z + 0.05 * np.sin(9 * x) * np.cos(8 * y) + (1 - open_) * 2, k=0.06) if False else None
            c = np.sqrt((x / 0.52) ** 2 + (y / 0.46) ** 2 + ((z - 0.98) / 0.40) ** 2) - 1
            fd.cut(bx, (c * 0.40) + (1 - open_) * 1.5, k=0.08)
    op = 0.13 + 0.10 * swell + 0.40 * keys(t, (0.0, 0.0), (BOOM - 0.02, 0.2), (BOOM + 0.02, 1.0, back), (0.36, 0.9), (0.46, 0.1), (0.80, 0.1), (0.86, 0.45), (0.95, 0.0))
    o = A.mouth(0.16 + 0.08 * clamp(op * 1.6), op, -0.02 + 0.012 * wave(t, 6) * dazed, z=-0.24, sharp=4.0, top=0.22, skew=0.03 * wave(t, 3) * dazed)
    f.body(t, mouth=(o, 0.5), fire=fire, sway=0.5 + 0.5 * grow, extra=bulge, flecks=grow > 0.6, mad=lambda v: np.clip((v[:, 2] - 0.45) * 1.3, 0, 0.5) * swell, blush=0.3)
    f.inside_of(o, 0, 0, tongue=0.9)
    turn = TAU * t * 5
    for sd in (-1, 1):
        lk = (0.55 * math.cos(turn + sd) * dazed, 0.55 * math.sin(turn + sd) * dazed + 0.75 * swell)
        blink = max(bump(t, 0.80, 0.05, 0.5), bump(t, 0.86, 0.045, 0.5))
        f.eye(sd, look=lk, big=1 + 0.18 * swell + 0.20 * max(0, kick), pupil=1.0 - 0.25 * swell - 0.35 * dazed, lid=max(0.30 * dazed, 0.95 * blink), low=0.12 * dazed)
        f.brows(sd, up=0.08 + 0.12 * swell + 0.10 * max(kick, 0) - 0.05 * dazed, turn=10 + 10 * dazed, bow=0.08)
    # the cloud: a ball of fire that rolls up on its stalk, goes grey and thins out
    u = since / 1.85
    if u < 1 and t > BOOM:
        k = (1 - (1 - min(u / 0.42, 1)) ** 2.6)
        gone = smooth(seg(u, 0.62, 1.0))
        base = W(np.array([[0, 0, 0.62]]))[0]
        h = 0.20 + 0.95 * k + 0.18 * u
        fd = Field((-1.75, -1.1, base[2] - 0.25), (1.75, 1.1, base[2] + 2.05), 0.045)
        R = (0.30 + 0.62 * k)
        n = 9
        for i in range(n):
            a = TAU * i / n + 0.3
            s_ = (0.17 + 0.23 * k) * (1 + 0.13 * math.sin(3 * i + TAU * u * 2)) * (1 - gone) ** 0.7
            if s_ > 0.03:
                fd.egg((R * math.cos(a), 0.55 * R * math.sin(a), base[2] + h + 0.05 * math.sin(i * 2.2 + 5 * u)), (s_, s_, s_ * 0.92), k=0.13)
        for i in range(6):
            a = TAU * i / 6
            s_ = (0.20 + 0.24 * k) * (1 - gone) ** 0.7
            if s_ > 0.03:
                fd.egg((0.42 * R * math.cos(a), 0.3 * R * math.sin(a), base[2] + h + (0.20 + 0.16 * k) + 0.04 * math.sin(4 * i)), (s_, s_, s_), k=0.13)
        st_ = (0.24 - 0.06 * u) * (1 - smooth(seg(u, 0.45, 0.85)))
        if st_ > 0.03:
            z = np.linspace(base[2] - 0.10, base[2] + h, 9)
            q = np.linspace(0, 1, 9)
            fd.rope(np.stack([0.04 * np.sin(TAU * (q * 1.5 - 3 * u)), 0 * q, z], 1), st_ * (1.25 - 0.9 * np.sin(np.pi * q) * 0.45 + 0.1 * np.sin(TAU * (2 * q - 5 * u))), k=0.10)
            s2 = 0.13 * (1 - smooth(seg(u, 0.4, 0.8)))
            for i in range(8):
                a = TAU * i / 8
                r2 = (0.42 + 0.10 * k)
                if s2 > 0.03:
                    fd.egg((r2 * math.cos(a), 0.6 * r2 * math.sin(a), base[2] + 0.48 * h), (s2 * 1.2, s2, s2 * 0.7), k=0.08)
        m = fd.soften(1).mesh()
        if len(m.v):
            grey = smooth(seg(u, 0.16, 0.62))
            hh = np.clip((m.v[:, 2] - base[2]) / 1.5, 0, 1)
            under = np.clip((base[2] + h - m.v[:, 2]) / 0.35, 0, 1)
            hotc, midc, coal = np.array(lin('#ffd23a')), np.array(lin('#ff6a12')), np.array(lin('#5b5560'))
            a = np.clip(under * 0.8 + 0.55 * (1 - u) - 0.25 * hh, 0, 1)[:, None]
            col = midc + (hotc - midc) * a
            g = np.clip(grey * (1.25 - 0.8 * under), 0, 1)[:, None]
            col = col + (coal - col) * g
            m.att['col'] = np.concatenate([col, np.ones((len(col), 1))], 1).astype(F)
            m.att['glow'] = (1.0 - g[:, 0]).astype(F)
            S.put('cloud', m, A.p.blast, warp=False)
    # bits
    out = None
    if since < 0.95 and t > BOOM:
        base = W(np.array([[0, 0, 0.75]]))[0]
        for i in range(22):
            v = np.array([(h1(i, 1) * 2 - 1) * 2.7, -0.8 * h1(i, 2), 2.0 + 3.0 * h1(i, 3)])
            p = base + v * since + np.array([0, 0, -4.0]) * since * since
            r = 0.075 * (0.5 + 0.8 * h1(i, 4)) * (1 - since / 0.95)
            if r > 0.006:
                m = drop(r, 1.9, 12, 10).rot('y', math.degrees(math.atan2(-v[0], -(v[2] - 8 * since)))).at(*p)
                out = m if out is None else out + m
    if out is not None:
        S.put('bits', f.hot(out, 0.0, 0.35), f.fire, warp=False)
    # smoke out of what's left
    puffs = None
    for j in range(6):
        q = ((t - 0.50 - 0.05 * j) % 1.0) / 0.20
        if 0 < q < 1 and 0.48 < t < 0.95:
            r = 0.17 * (0.35 + 0.9 * q) * (1 - smooth(seg(q, 0.45, 1.0)))
            if r > 0.02:
                top = W(np.array([[0.25 * math.sin(2.4 * j), 0, 0.70]]))[0]
                m = pr.cloud(r, seed=30 + j).at(top[0] + 0.1 * math.sin(4 * q + j), top[1] - 0.2, top[2] + 0.95 * q)
                puffs = m if puffs is None else puffs + m
    if puffs is not None:
        S.put('smoke', puffs, A.p.smoke, warp=False)


# ---------------------------------------------------------------- making it rain
def rain(A, t):
    f, S = A.f, A.S
    # A stack in one hand; the other sends them off the top of it, one after another, eight a go, and it all comes down round him.
    N = 8
    ph = (t * N) % 1.0
    flick = keys(ph, (0.0, 0.0), (0.18, -0.25), (0.42, 1.0, lambda x: 1 - (1 - x) ** 2.5), (0.80, 0.1))
    beat = 0.5 + 0.5 * math.cos(TAU * (t * 4))
    W = warp(squash=1 - 0.045 * beat, lean=5 * wave(t, 2, 0.05), roll=-4 + 3 * wave(t, 2, 0.1), yaw=-10 + 8 * wave(t, 1), pitch=-5 + 4 * beat, x=0.22, z=0.02, size=0.86, y=0.30)
    S.warp = W
    o = A.mouth(0.36, 0.24 + 0.04 * wave(t, 4), 0.14, x=-0.03, z=-0.27, skew=-0.05, top=0.28, sharp=2.8)
    f.body(t, mouth=(o, 0.42), blush=0.5)
    f.inside_of(o, 0, 0, teeth=0.15, tongue=0.7)
    wink = keys(t, (0.0, 0.0), (0.44, 0.0), (0.49, 1.0), (0.66, 1.0), (0.71, 0.0))
    f.eye(-1, look=(-0.45, 0.10), lid=0.22, tilt=0.1)
    if wink > 0.7:
        f.shut(1, up=0.12, w=0.20)
    else:
        f.eye(1, look=(-0.45, 0.10), lid=max(0.22, 0.95 * wink), tilt=0.1, low=0.4 * wink)
    f.brows(-1, up=0.12 + 0.04 * beat, turn=-4, bow=0.08)
    f.brows(1, up=0.01, turn=-9, bow=0.05)
    # the stack, on an open hand
    base = np.array([-0.98, -1.05, -0.58 + 0.02 * beat])
    f.hand('palm', dict(curl=[(10, 12, 10)] * 4, apart=5, thumb=((-0.85, 0.45, 0.25), (-0.60, 0.75, 0.25))), side=-1, at=base + np.array([0.22, 0.05, -0.10]), turn=(('x', -86), ('z', -62), ('y', 6)), size=0.74, arm=0.02)
    pile = []
    for i in range(9):
        b = pr.bill(0.42, 0.20, bend=0.012, ph=i).rot('x', -90).rot('z', 28 + 5 * math.sin(i * 2.1)).at(0, 0, 0.034 * i)
        pile.append(b)
    S.put('pile', group(*pile).at(base[0], base[1] - 0.02, base[2] + 0.04), A.p.note, warp=False)
    # the hand that sends them
    k = flick
    at = base + np.array([0.16 - 0.52 * k, -0.10, 0.47 + 0.20 * max(k, 0)])
    f.hand('flick', dict(curl=[(24 - 14 * k, 24 - 14 * k, 14)] * 4, apart=2, thumb=((-0.75, 0.60, 0.25), (-0.35, 0.92, 0.20))), side=1, at=at + np.array([0.24, 0, 0.0]), turn=(('x', -74 + 30 * max(k, 0)), ('z', 66 + 20 * k), ('y', -12 * k)), size=0.62, arm=0.02)
    notes = []
    for i in range(N * 2):
        a = (i + 0.36) / N if i < N else (i - N + 0.36) / N
        s = ((t - a) % 1.0) * LONG
        long = 1.45 if i < N else 0.0
        if s > long:
            continue
        u = s / long
        q = i * 3.1
        v = np.array([-0.9 + 1.5 * h1(i, 1), -0.9 + 0.3 * h1(i, 2), 3.9 + 0.8 * h1(i, 3)])
        d = 1.9
        e = (1 - math.exp(-d * s)) / d
        p = base + np.array([-0.25, -0.12, 0.42]) + v * e * np.array([1, 0.5, 1]) + np.array([0.16 * math.sin(5 * s + q) * min(1, s), 0, -1.35 * (s - e)])
        kk = min(s / 0.05, 1) * (1 - smooth(seg(u, 0.86, 1.0)))
        notes.append(pr.bill(0.37 * kk, 0.175 * kk, bend=0.05 * math.sin(9 * s + q), ph=7 * s, curl=0.05 * math.cos(6 * s + q)).rot('x', -50 + 200 * s * (0.6 + 0.5 * h1(i, 4)) * min(1, s * 2)).rot('y', 30 * math.sin(4 * s + q)).rot('z', 140 * s * (h1(i, 5) - 0.5)).at(*p))
    # and those that come down from above, in front and behind
    for i in range(12):
        n = 1
        u = (t * n + h1(i, 11)) % 1.0
        x = (h1(i, 12) * 2 - 1) * 1.38
        y = -1.25 if i % 3 == 0 else 1.1
        z = 2.42 - 3.6 * u
        kk = smooth(seg(u, 0.0, 0.08)) * (1 - smooth(seg(u, 0.90, 1.0))) * (0.82 if y > 0 else 1.0)
        if kk < 0.03:
            continue
        w = TAU * (2 * u + h1(i, 13))
        notes.append(pr.bill(0.36 * kk, 0.17 * kk, bend=0.05 * math.sin(w), ph=w, curl=0.05 * math.cos(w)).rot('x', 58 * math.sin(w)).rot('y', 34 * math.cos(w)).rot('z', 360 * u * (1 if i % 2 else -1)).at(x + 0.24 * math.sin(w), y, z))
    S.put('notes', group(*notes), A.p.note, warp=False)


ACTS = {'river': river, 'mindblown': mindblown, 'rain': rain}
