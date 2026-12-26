from acts6 import *


def smooth3(x):
    for _ in range(3):
        x = (np.roll(x, 1) + 2 * x + np.roll(x, -1)) / 4
    return x


def finer(m):
    """Each triangle into four."""
    t = np.concatenate([x if x.shape[1] == 3 else np.concatenate([x[:, (0, 1, 2)], x[:, (0, 2, 3)]]) for x in m.f])
    e = np.sort(np.concatenate([t[:, (0, 1)], t[:, (1, 2)], t[:, (2, 0)]]), 1)
    u, inv = np.unique(e, axis=0, return_inverse=True)
    inv = inv.ravel()
    mid = (m.v[u[:, 0]] + m.v[u[:, 1]]) / 2
    n, k = len(m.v), len(t)
    ab, bc, ca = inv[:k] + n, inv[k:2 * k] + n, inv[2 * k:] + n
    return M(np.concatenate([m.v, mid]), np.concatenate([np.stack([t[:, 0], ab, ca], 1), np.stack([ab, t[:, 1], bc], 1), np.stack([ca, bc, t[:, 2]], 1), np.stack([ab, bc, ca], 1)]))


def onface(f, o, hole, off):
    """A flat shape laid on his face (with a hole in it)."""
    if hole is not None:
        m = pr.holed(o, hole, 0.0)
        # (finer, so it follows him round)
        m = finer(finer(m))
    else:
        n = len(o)
        c = o.mean(0)
        p = np.concatenate([c + (o - c) * k for k in (1.0, 0.75, 0.5, 0.25, 0.02)])
        m = M(np.stack([p[:, 0], 0 * p[:, 0], p[:, 1]], 1), grid_faces(5, n, wrap_v=True))
    m.v = m.v.copy()
    m.v[:, 1] = f.front(m.v[:, 0], m.v[:, 2]) - off
    return m


# ---------------------------------------------------------------- clown
RAINBOW = ['#e5232e', '#ff7a14', '#ffd21e', '#2fbf4a', '#1f86ff', '#7a3fe0']


def clown(A, t):
    f, S = A.f, A.S
    # HONK. (Twice.) His nose goes flat, his hair stands out, and he thinks it's the funniest thing there is.
    a1, a2 = 0.20, 0.335
    sq = max(keys(t, (0.0, 0.0), (a1 - 0.045, 0.0), (a1, 1.0, lambda x: x * x), (a1 + 0.035, 0.0), (0.999, 0.0)), keys(t, (0.0, 0.0), (a2 - 0.045, 0.0), (a2, 1.0, lambda x: x * x), (a2 + 0.035, 0.0), (0.999, 0.0)))
    q = min(((t - a1) % 1.0), ((t - a2) % 1.0)) * LONG
    boing = hit(q, 4.5, 4.2) if q < 1.6 else 0.0
    fun = keys(t, (0.0, 0.25), (0.12, 0.0), (0.38, 0.0), (0.46, 1.0, back), (0.88, 1.0), (0.999, 0.25))
    ha = wave(t, 10) * fun
    W = warp(squash=1 + 0.05 * ha - 0.05 * sq, lean=5 * wave(t, 2, 0.1) * fun, roll=5 * wave(t, 2) * fun, pitch=-9 * fun + 5 * sq, yaw=8 * wave(t, 1, 0.3) * fun, size=1.02, z=0.06 + 0.05 * max(0, ha))
    S.warp = W
    op = 0.24 + 0.24 * fun + 0.05 * ha
    o = A.mouth(0.42 + 0.03 * fun, op, 0.16, z=-0.30)
    f.body(t, mouth=(o, 0.48), fire=0.42, sway=0.6, blush=0.0, flecks=False)
    f.inside_of(o, 0, 0, teeth=0.11, tongue=1.0)
    # his make-up: white round his mouth, with red on it, and blue over and under his eyes
    c = o.mean(0)
    n = len(o)
    big = c + (o - c) * np.array([1.30, 1.0]) + np.stack([np.zeros(n), np.where(o[:, 1] > c[1], 0.10, -0.13)], 1)
    big = np.stack([smooth3(big[:, 0]), smooth3(big[:, 1])], 1)
    S.put('white', onface(f, big, o, 0.012), A.p.greaseW)
    qo = np.concatenate([o, o[:2]])
    S.put('lip', tube(f.on(qo[:, 0], qo[:, 1], 0.016), 0.055, 10), A.p.greaseR)
    for sd in (-1, 1):
        x = sd * f.EX
        if fun > 0.55:
            f.shut(sd, up=0.14 + 0.03 * ha, w=0.19, thick=0.046)
        else:
            f.eye(sd, look=(-0.55 * sd * (0.4 + 0.6 * sq), -0.62), big=0.96 + 0.16 * sq, pupil=1.0 - 0.25 * sq, lid=0.02)
        for up in (1, -1):
            d = np.array([(0, up * 0.30), (0.085, up * 0.10), (0, up * 0.04), (-0.085, up * 0.10)])
            d = spline(d, 28, closed=True) + np.array([x, f.EZ + up * (0.24 if fun < 0.55 or up > 0 else 0.06)])
            S.put(f'blue{sd}{up}', onface(f, d, None, 0.016), A.p.greaseB)
        f.brows(sd, up=0.24 + 0.04 * sq + 0.03 * ha, turn=6, bow=0.10, w=0.15, thick=0.036)
    # the nose
    nz = np.array([0.0, float(f.front(0.0, -0.06)) - 0.10, -0.06])
    k = 1 + 0.10 * boing
    S.put('nose', ball(0.205 * (k + 0.28 * sq), 0.19 * (1 - 0.42 * sq), 0.205 * (k - 0.10 * sq), 30, 18).at(*nz), A.p.nose)
    # his hair: three heaps of curls in every colour, that jump when he's honked
    curls = {c_: None for c_ in RAINBOW}
    for side in (-1, 1):
        for i in range(15):
            a = 2.399 * i
            r = 0.40 * math.sqrt((i + 0.5) / 15)
            x = side * (1.02 + 0.10 * boing + r * math.cos(a) * 0.80)
            z = 0.50 + r * math.sin(a) * 1.25
            y = 0.05 + 0.28 * math.sin(a * 1.7)
            col = RAINBOW[int(clamp((z - 0.02) / 1.0) * 5.99)]
            s_ = 0.205 * (1 + 0.10 * boing * h1(i, 2)) * (0.9 + 0.25 * h1(i, 3))
            jig = 0.03 * wave(t, 5, h1(i + 20 * side))
            b = ball(s_, nu=16, nv=10).at(x + jig, y, z + 0.6 * jig)
            curls[col] = b if curls[col] is None else curls[col] + b
    for i in range(22):
        a = math.pi * (i + 0.5) / 22
        r = 0.86 + 0.10 * boing + 0.10 * h1(i, 5)
        x, z = r * math.cos(a), 0.66 + 0.52 * math.sin(a) * (1 + 0.10 * boing)
        for d in (0, 1):
            col = RAINBOW[int(clamp(1 - (0.5 + 0.5 * math.cos(a))) * 5.99)]
            jig = 0.03 * wave(t, 5, h1(i, 7) + d * 0.4)
            b = ball(0.20 * (0.9 + 0.25 * h1(i, 6 + d)), nu=16, nv=10).at(x * (1 - 0.10 * d) + jig, 0.10 + 0.34 * d, z + 0.10 * d + jig)
            curls[col] = b if curls[col] is None else curls[col] + b
    for i, (c_, m) in enumerate(curls.items()):
        if m is not None:
            S.put('curl' + str(i), tint(m, c_), A.p.soft)
    # the hand
    out_ = keys(t, (0.0, 1.0), (0.08, 0.9), (a1 - 0.05, 0.22), (a1, 0.0), (a1 + 0.05, 0.26), (a2 - 0.045, 0.22), (a2, 0.0), (a2 + 0.05, 0.4), (0.46, 1.0), (0.999, 1.0))
    if out_ < 0.97:
        home = W(nz[None])[0]
        at = home + np.array([0.42 + 1.35 * out_, -0.46 - 0.2 * out_, -0.46 - 0.80 * out_])
        k = clamp(1 - out_ * 3)
        pose = fl.blend_pose(dict(curl=[(30, 34, 20), (36, 40, 24), (44, 50, 30), (52, 60, 36)], apart=4, thumb=((-0.72, 0.52, 0.52), (-0.22, 0.90, 0.35))), 'pinch', k)
        m = fl.hand(pose, arm=0.16)
        m.v = m.v * 0.92 * min(1, (1 - out_) / 0.12)
        m.rot('z', 10).rot('y', -46).rot('x', 4).at(*at)
        S.put('glove', m, A.p.glove, warp=False)
    k = keys(t, (0.0, 0.0), (a1 - 0.01, 0.0), (a1 + 0.03, 1.0, lambda x: back(x, 2.8)), (a2 - 0.03, 0.86), (a2 + 0.03, 1.12, lambda x: back(x, 2.6)), (0.50, 1.0), (0.55, 0.0), (0.999, 0.0))
    if k > 0.03:
        gold_words(A, 'honk', 'HONK!', 0.72, (-0.42, -1.25, 1.98), k=(k, k), turn=-14 + 5 * wave(t, 7), tilt=-4, font='PassionOne-Bold', space=1.16, fat=0.0, bevel=0.018, edge=0.06)


# ---------------------------------------------------------------- fish
def fish(A, t):
    f, S = A.f, A.S
    # Out of the water and nobody's told him: flop, flop, a great leap with a turn in it, splat; a blink at you; again.
    hops = ((0.02, 0.105, 0.42, -1), (0.155, 0.105, 0.48, 1), (0.30, 0.235, 1.22, -1))
    up, spin, bend = 0.0, 0.0, 0.0
    for i, (a, air, h, sd) in enumerate(hops):
        u = (t - a) / air
        if 0 < u < 1:
            up = h * 4 * u * (1 - u)
            bend = sd * 62 * math.cos(math.pi * u * (1 if i < 2 else 2))
            if i == 2:
                spin = 360 * smooth(u)
    # (between two hops he's bent the way he'll spring from)
    if 0.125 <= t <= 0.155:
        bend = 62
    if 0.26 <= t <= 0.30:
        bend = -62
    land = ((t - 0.535) % 1.0) * LONG
    splat = hit(land, 5.0, 2.9) if land < 1.5 else 0
    rest = keys(t, (0.0, 0.3), (0.02, 0.0), (0.53, 0.0), (0.60, 1.0), (0.92, 1.0), (0.999, 0.3))
    if t >= 0.535:
        bend = -62 * (1 - smooth(seg(t, 0.535, 0.57))) + rest * (12 * wave(t, 3) + 26 * bump(t, 0.80, 0.09, 0.4) - 20 * bump(t, 0.87, 0.08, 0.4))
        bend = lerp(bend, -62, smooth(seg(t, 0.94, 1.0)))
    if t < 0.02:
        bend = -62
    gulp = 0.5 + 0.5 * wave(t, 6)
    # He's made straight, head to the left, then bent.
    n, ns = 40, 32
    x = np.linspace(-1.05, 1.02, n)
    u = (x + 1.05) / 2.07
    top = 0.62 * np.sin(np.pi * u ** 0.62) ** 0.80 * (1 - 0.35 * u) + 0.10 * u ** 2
    deep = 0.60 * top
    a = np.linspace(0, TAU, ns, endpoint=False)
    Xx, Aa = np.meshgrid(x, a, indexing='ij')
    v = np.stack([Xx, -np.cos(Aa) * deep[:, None], np.sin(Aa) * top[:, None]], -1).reshape(-1, 3)
    body = M(v, grid_faces(n, ns, wrap_v=True))
    zz = np.sin(Aa).ravel()
    back_, side, belly = np.array(lin('#0d7fb8')), np.array(lin('#27c3d8')), np.array(lin('#fff2c0'))
    k1 = np.clip((zz - 0.05) / 0.75, 0, 1)[:, None]
    k2 = np.clip((-zz - 0.10) / 0.45, 0, 1)[:, None]
    col = side + (back_ - side) * k1
    col = col + (belly - col) * k2
    # (bars down his back)
    bar = (np.clip(np.sin(9.5 * Xx.ravel() + 0.6 * zz) - 0.35, 0, 1) * np.clip(zz + 0.15, 0, 1) * (Xx.ravel() > -0.35))[:, None]
    col = col * (1 - 0.45 * np.clip(bar * 1.6, 0, 1))
    body.att['col'] = np.concatenate([col, np.ones((len(col), 1))], 1).astype(F)
    body = outward(body)
    flap = wave(t, 10)

    def fin(pts, y, col, thick=0.03, n=40):
        return tint(pr.slab(spline(np.array(pts), n, closed=True), y - thick, y + thick), col)
    tail = fin([(0.86, 0.10), (1.22, 0.44), (1.58, 0.66), (1.44, 0.20), (1.38, 0.0), (1.44, -0.20), (1.58, -0.62), (1.22, -0.42), (0.86, -0.10)], 0.0, '#ffb01e', 0.035, 60)
    dors = fin([(-0.30, 0.50), (-0.12, 0.92), (0.22, 0.88), (0.50, 0.56), (0.62, 0.36), (0.20, 0.42)], 0.0, '#ffb01e')
    anal = fin([(0.18, -0.38), (0.30, -0.66), (0.56, -0.56), (0.62, -0.28)], 0.0, '#ffb01e')
    side_ = fin([(0.0, 0.10), (0.34, 0.14), (0.52, -0.04), (0.40, -0.26), (0.06, -0.12)], 0.0, '#ff9a12', 0.025).rot('z', -24 - 22 * flap).at(-0.16, -0.36, -0.06)
    lips = []
    for s_ in (1, -1):
        th = np.linspace(-1.25, 1.25, 15)
        g = 0.06 + 0.085 * gulp
        c = np.stack([-1.02 - 0.08 * np.cos(th), 0.23 * np.sin(th), np.full(15, s_ * g)], 1)
        lips.append(tint(tube(c, 0.082 * (1 - 0.25 * np.abs(th / 1.25) ** 2), 12), '#ff7f6a'))
    hole = tint(ball(0.10, 0.20, 0.05 + 0.085 * gulp, 20, 12).at(-1.0, 0, 0), '#4a0d18')
    whole = group(body, tail, dors, anal, side_, hole, *lips)

    def W(v):
        v = np.asarray(v, float).copy()
        b = math.radians(bend)
        if abs(b) > 0.01:
            r = 2.2 / b
            q = v[:, 0] / r
            d = r - v[:, 2]
            v[:, 0], v[:, 2] = d * np.sin(q), r - d * np.cos(q)
            v[:, 2] -= 0.17 * b
        s_ = 1 - 0.24 * splat
        v[:, 2] = (v[:, 2] + 0.6) * s_ - 0.6
        v[:, 0] *= 1 / math.sqrt(s_)
        v = v @ rotm('z', 20).T @ rotm('x', 7).T @ rotm('y', spin - 10 + 4 * wave(t, 1)).T
        return v * 1.16 + np.array([0.06, 0.1, -0.22 + up])
    S.warp = W
    S.put('fish', whole, A.p.gloss)
    # two eyes that don't agree
    blink = max(bump(t, 0.665, 0.05, 0.5), bump(t, 0.735, 0.05, 0.5))
    for i, (ex, ey, ez, r) in enumerate(((-0.56, -0.34, 0.24, 0.225), (-0.60, 0.20, 0.40, 0.205))):
        lk = TAU * t * 2 + i * 2.4
        S.put('fw' + str(i), ball(r, r * 0.92, r, 28, 18).at(ex, ey, ez), f.white)
        d = np.array([-0.12 + 0.34 * math.cos(lk) * (1 - 0.7 * rest), -1.0, 0.05 + 0.30 * math.sin(lk) * (1 - 0.7 * rest)])
        if i == 1:
            d = np.array([-0.25 - 0.3 * math.cos(lk), -1.0, 0.25 * math.cos(lk)])
        d = d / np.linalg.norm(d)
        pc = np.array([ex, ey, ez]) + d * r * 0.62
        S.put('fp' + str(i), ball(r * 0.50, nu=22, nv=14).at(*pc), f.black)
        S.put('fs' + str(i), ball(r * 0.15, nu=12, nv=8).at(*(pc + np.array([-0.20 * r, -0.44 * r, 0.24 * r]))), f.shine)
        if blink > 0.05:
            lid = ball(r * 1.05, r * 1.16, r * 1.05, 28, 18)
            lid.v = lid.v.copy()
            line = r * (1.05 - 2.1 * blink)
            lid.v[:, 2] = np.maximum(lid.v[:, 2], line)
            S.put('fl' + str(i), tint(lid.at(ex, ey, ez), '#1596bd'), A.p.gloss)
    # water off him
    at = [0.02, 0.03, 0.045, 0.155, 0.17, 0.185, 0.30, 0.305, 0.31, 0.32, 0.33, 0.345, 0.36, 0.535, 0.537, 0.54, 0.542, 0.545, 0.55, 0.553, 0.80, 0.81]

    def start(a, i):
        return ((h1(i, 1) * 2 - 1) * 1.1, -0.5, -0.55)

    def vel(i):
        return ((h1(i, 2) * 2 - 1) * 2.4, -0.5, 2.4 + 2.0 * h1(i, 3))
    drops(A, 'spray', fling(at, t, 0.62, start, vel), lambda i: 0.055 + 0.045 * h1(i, 4), f.tear)


# ---------------------------------------------------------------- popcorn
_CORN = {}


def corn(i, r=0.12):
    k = i % 7
    if k not in _CORN:
        g = np.random.default_rng(40 + k)
        parts = []
        for j in range(6):
            d = g.normal(size=3)
            d /= np.linalg.norm(d)
            parts.append(tint(ball(g.uniform(0.46, 0.62), nu=16, nv=10).at(*(d * 0.52)), ['#fff6dc', '#ffefc2', '#ffe39a'][j % 3]))
        parts.append(tint(ball(0.22, nu=10, nv=7).at(0.1, -0.25, -0.5), '#c98a2e'))
        _CORN[k] = group(*parts)
    return copy(_CORN[k]).scale(r, r, r)


def bucket(h=0.95, r0=0.36, r1=0.50):
    parts = []
    for i in range(16):
        a, w = TAU * i / 16, TAU / 16
        parts.append(tint(pr.arc([(r0, 0), (r1, h)], a, a + w, 4), '#e2212f' if i % 2 else '#fffaf0'))
        parts.append(tint(pr.arc([(r1 * 0.94, h), (r0 * 0.94, 0.05)], a, a + w, 4), '#d9cdbb'))
    a = np.linspace(0, TAU, 65)
    parts.append(tint(tube(np.stack([r1 * np.cos(a), r1 * np.sin(a), np.full(65, h)], 1), 0.030, 8), '#fffaf0'))
    return group(*parts)


def popcorn(A, t):
    f, S = A.f, A.S
    # He can't take his eyes off it: left, right, a handful, and he chews on.
    look = keys(t, (0.0, -0.9), (0.10, -0.9), (0.15, 0.9), (0.30, 0.9), (0.35, 0.0), (0.52, 0.0), (0.57, 0.9), (0.70, 0.9), (0.75, -0.9), (0.999, -0.9))
    grab = keys(t, (0.0, 0.0), (0.18, 0.0), (0.29, 1.0), (0.335, 1.0), (0.43, 2.0), (0.50, 2.0), (0.999, 2.0))       # 0 at rest, 1 in the bucket, 2 at his mouth
    if t < 0.18:
        grab = 0.0
    open_ = keys(t, (0.0, 0.0), (0.36, 0.0), (0.42, 1.0), (0.485, 1.0), (0.515, 0.0), (0.999, 0.0))
    chew = keys(t, (0.0, 1.0), (0.14, 0.0), (0.51, 0.0), (0.55, 1.0), (0.999, 1.0)) * (0.5 + 0.5 * wave(t, 8))
    gasp = bump(t, 0.77, 0.12, 0.25)
    W = warp(squash=1 + 0.03 * chew - 0.03 * open_ + 0.06 * gasp, yaw=11 * look, lean=2.5 * wave(t, 1), pitch=-3 - 4 * open_, size=0.88, x=0.22, z=0.02, y=0.25)
    S.warp = W
    if open_ > 0.15 or gasp > 0.3:
        op = max(0.40 * open_, 0.30 * gasp)
        o = A.mouth(0.17 + 0.07 * open_, op, 0.0, z=-0.22, sharp=3.4, top=0.25)
        f.body(t, mouth=(o, 0.5), blush=0.4)
        f.inside_of(o, 0, 0, tongue=1.0)
    else:
        def cheeks(fd):
            for sd in (-1, 1):
                fd.egg((sd * (0.50 + 0.03 * chew), -0.72, -0.24), (0.27 * (0.5 + 0.5 * chew), 0.24, 0.23 * (0.5 + 0.5 * chew)), k=0.22)
        f.body(t, blush=0.7, extra=cheeks if chew > 0.02 else None)
        f.smile(w=0.11 + 0.05 * chew, curve=0.03 * chew, z=-0.27 - 0.03 * chew, skew=0.02 * wave(t, 8), thick=0.040)
    for sd in (-1, 1):
        blink = max(bump(t, 0.125, 0.045, 0.5), bump(t, 0.545, 0.045, 0.5))
        f.eye(sd, look=(look, -0.12), big=1.06 + 0.14 * gasp, pupil=0.95 - 0.25 * gasp, lid=0.95 * blink, low=0.3 * blink)
        f.brows(sd, up=0.12 + 0.12 * gasp + 0.02 * chew, turn=6, bow=0.08)
    Wb = rigid(at=(-0.86, -1.02, -1.02), turns=(('x', 8), ('y', -7 + 2 * wave(t, 2))), squash=1 - 0.05 * bump(t, 0.29, 0.06, 0.4), foot=0, size=1.0)
    S.put('bucket', M_(bucket(), Wb), A.p.gloss, warp=False)
    heap = []
    stir = 0.05 * keys(t, (0.0, 0.0), (0.28, 0.0), (0.31, 1.0), (0.36, 0.0), (0.999, 0.0))
    for i in range(30):
        a = 2.399 * i
        r = 0.45 * math.sqrt((i + 0.5) / 30)
        heap.append(M_(corn(i, 0.125).rot('z', 70 * i).rot('x', 40 * i).at(r * math.cos(a), r * math.sin(a), 0.97 + 0.22 * (1 - (r / 0.45) ** 2) + stir * h1(i, 3)), Wb))
    hop_ = [(0.295 + 0.012 * i, i) for i in range(6)] + [(0.775 + 0.01 * i, 6 + i) for i in range(7)]
    for a, i in hop_:
        s = ((t - a) % 1.0) * LONG
        if s < 0.62:
            v = np.array([(h1(i, 4) * 2 - 1) * 1.5, -0.6, 3.0 + 1.2 * h1(i, 5)])
            p = np.array([-0.86 + 0.2 * (h1(i, 6) - 0.5), -1.15, 0.10]) + v * s + np.array([0, 0, -5.2]) * s * s
            heap.append(corn(i, max(0.115 * (1 - smooth(seg(s, 0.48, 0.62))), 0.002)).rot('x', 700 * s).rot('y', 400 * s * h1(i, 7)).at(*p))
    # the hand: rest, bucket, mouth, and back
    mouth = W(np.array([[0.02, -0.98, -0.30]]))[0]
    p0, p1, p2 = np.array([0.86, -1.30, -0.78]), np.array([-0.72, -1.38, 0.26]), mouth + np.array([0.16, -0.20, -0.10])
    if grab <= 1:
        at = p0 + (p1 - p0) * grab + np.array([0, 0, 0.55 * math.sin(math.pi * grab)])
    elif t < 0.50:
        at = p1 + (p2 - p1) * (grab - 1) + np.array([0, -0.05, 0.14 * math.sin(math.pi * (grab - 1))])
    else:
        at = p2 + (p0 - p2) * smooth(seg(t, 0.50, 0.60))
    turn = keys(t, (0.0, -52.0), (0.18, -52.0), (0.29, -150.0), (0.335, -150.0), (0.43, -42.0), (0.50, -42.0), (0.60, -52.0), (0.999, -52.0))
    f.hand('hand', 'pinch', side=1, at=at, turn=(('z', 12), ('y', turn)), size=0.60, arm=0.12)
    if 0.325 < t < 0.475:
        d = np.array([math.sin(math.radians(turn)), 0, math.cos(math.radians(turn))])
        for i in range(3):
            heap.append(corn(i + 2, 0.115).rot('z', 90 * i).at(*(at + d * (0.44 + 0.03 * i) + np.array([0.06 * (i - 1), -0.16, 0.05 * (i % 2)]))))
    S.put('corn', group(*heap), A.p.soft, warp=False)


ACTS = {'clown': clown, 'fish': fish, 'popcorn': popcorn}
