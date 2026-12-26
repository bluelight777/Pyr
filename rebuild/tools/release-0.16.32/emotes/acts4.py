from acts3 import *


def confetti(A, name, t, at, n=46, spread=1.5, up=4.4, long=2.0, z0=0.0, seed=0.0):
    """A burst of coloured paper, thrown up and fluttering down."""
    since = ((t - at) % 1.0) * LONG
    if since > long:
        return
    cols = ['#ff3b4e', '#ffc21f', '#36c26a', '#2f8bff', '#b45cff', '#ff8a1f', '#ffffff']
    out = None
    for i in range(n):
        j = i + seed * 100
        v = np.array([(h1(j, 1) * 2 - 1) * spread * 1.9, -0.9 + 0.8 * h1(j, 2), up * (0.55 + 0.6 * h1(j, 3))])
        d = 1.6 + 0.6 * h1(j, 4)                       # (the air holds paper back)
        k = (1 - math.exp(-d * since)) / d
        p = np.array([(h1(j, 5) * 2 - 1) * 0.5, -0.5, z0]) + v * k + np.array([0.10 * math.sin(7 * since + j), 0, -1.55 * (since - k)])
        s = 0.070 * (0.7 + 0.6 * h1(j, 6)) * min(since / 0.06, 1) * (1 - smooth(seg(since, long - 0.45, long)))
        if s < 0.004:
            continue
        o = np.array([(-s, -s * 0.62), (s, -s * 0.62), (s, s * 0.62), (-s, s * 0.62)])
        m = tint(pr.slab(o, -0.006, 0.006), cols[i % len(cols)]).rot('x', 60 + since * 520 * (0.5 + h1(j, 7))).rot('y', 360 * h1(j, 8) + since * 260 * (h1(j, 9) - 0.5)).rot('z', since * 300 * (h1(j, 10) - 0.5)).at(*p)
        out = m if out is None else out + m
    if out is not None:
        A.S.put(name, out, A.p.paper, warp=False)


def sweep(A, x, power=900):
    """A light that runs across: what's gold flashes as it goes by."""
    S = A.S
    if not hasattr(S, 'runner'):
        import bpy
        l = bpy.data.lights.new('runner', 'AREA')
        l.shape, l.size, l.size_y = 'RECTANGLE', 0.7, 5.0
        S.runner = bpy.data.objects.new('runner', l)
        S.sc.collection.objects.link(S.runner)
        S.runner.rotation_euler = (math.radians(78), 0, 0)
    S.runner.location = (x, -5.5, 1.6)
    S.runner.data.energy = power


# ---------------------------------------------------------------- GG
def gg(A, t):
    S = A.S
    # One G jumps, the other jumps after it, and where they land it's a party. Then a light runs over the gold.
    for i in (0, 1):
        sd = -1 if i == 0 else 1
        a = 0.06 + 0.075 * i
        air = 0.155
        u = (t - a) / air
        crouch = bump(t, a - 0.055, 0.075, 0.70)
        up = 1.05 * 4 * u * (1 - u) if 0 < u < 1 else 0.0
        q = ((t - a - air) % 1.0) * LONG
        ring = hit(q, 5.5, 3.1) if q < 1.4 else 0.0
        k = 1 - 0.24 * ring - 0.20 * crouch + (0.12 * math.sin(math.pi * u) if 0 < u < 1 else 0)
        turn = sd * 0 + (360 * smooth(u) if 0 < u < 1 else 0.0)
        z = 0.42 + up + 0.035 * wave(t, 2, 0.3 * i) * (0 if 0 < u < 1 else 1)
        w = 1 / math.sqrt(k)
        m = pr.shade(pr.balloon_g(), *pr.GOLD)
        e = pr.balloon_g(0.085).scale(1, 0.8, 1)
        for name, x, mat, back_ in (('g', m, A.p.goldy, 0.0), ('gedge', e, A.p.outline, 0.17)):
            x.at(0, back_, 0)
            x.v = rigid(at=(sd * (0.92 + 0.04 * ring), -0.10 * sd, z), turns=(('x', -5), ('z', sd * 8 + turn + 5 * wave(t, 1, 0.25)), ('y', sd * 4 + 2.5 * wave(t, 2, 0.2 * i))), squash=k, wide=w, foot=-1.05, size=0.92)(x.v)
            S.put(name + str(i), x, mat, warp=False)
    confetti(A, 'paper0', t, 0.215, n=34, z0=-0.35, spread=1.2, seed=1)
    confetti(A, 'paper1', t, 0.290, n=40, z0=-0.35, spread=1.6, up=4.9, long=2.05, seed=2)
    u = seg(t, 0.50, 0.68)
    sweep(A, -5 + 10 * u, 420 * math.sin(math.pi * u) if 0 < u < 1 else 0)
    twinkle(A, 'twinkle', [(-1.42, -1.0, 1.28, 0.36, 0.55, 0.17), (1.60, -1.0, 1.05, 0.40, 0.64, 0.17), (0.02, -1.0, -0.42, 0.24, 0.60, 0.14)], t)


# ---------------------------------------------------------------- king of the table
def king(A, t):
    f, S = A.f, A.S
    # The crown comes down on his head (he feels it), and from there on he's the king: chin up, looking down at you, side to side.
    HIT = 0.14
    q = ((t - HIT) % 1.0) * LONG
    ring = hit(q, 5.5, 3.0) if q < 1.5 else 0.0
    grand = keys(t, (0.0, 0.2), (HIT, 0.1), (0.30, 1.0), (0.84, 1.0), (0.93, 0.2))
    toss = bump(t, 0.885, 0.075, 0.6)
    look = keys(t, (0.0, 0.0), (0.22, 0.0), (0.36, -1.0), (0.50, -1.0), (0.64, 1.0), (0.78, 1.0), (0.88, 0.0))
    args = dict(squash=1 - 0.15 * ring - 0.13 * toss + 0.07 * bump(t, 0.93, 0.07, 0.4) + 0.015 * wave(t, 3), yaw=15 * look * grand, roll=-3 * look * grand, pitch=-7 * grand + 8 * bump(t, HIT - 0.01, 0.10, 0.2), lean=2 * wave(t, 1), size=0.86, z=-0.02)
    W = warp(**args)
    S.warp = W
    grin = grand
    squint = bump(t, HIT - 0.005, 0.09, 0.25)
    if squint > 0.35:
        f.body(t, blush=0.4, fire=0.95)
        f.smile(w=0.18, curve=-0.02, z=-0.27)
        for sd in (-1, 1):
            f.shut(sd, up=0.10, w=0.19, turn=-8)
    else:
        o = A.mouth(0.30 + 0.06 * grin, 0.12 + 0.11 * grin, 0.10, x=0.05 * look, z=-0.29, skew=0.05 * grin, top=0.36, sharp=3.2)
        f.body(t, mouth=(o, 0.35), blush=0.4, fire=0.95)
        f.inside_of(o, 0, 0, teeth=0.11 + 0.10 * grin)
        up = keys(t, (0.0, 0.9), (0.10, 0.9), (0.15, 0.0), (0.88, 0.0), (0.96, 0.9))
        for sd in (-1, 1):
            f.eye(sd, look=(0.65 * look * grand, 0.85 * up - 0.25 * grand), lid=0.36 * grand + 0.02, tilt=0.05, low=0.12 * grand)
    for sd in (-1, 1):
        f.brows(sd, up=0.03 + 0.05 * grand + 0.05 * (1 - grand) - 0.10 * squint + 0.05 * grand * (look * sd > 0.5), turn=2 - 8 * grand, bow=0.08)
    # the crown: on him it goes where his head goes; off him, up and round once
    gold, jew = pr.crown(r=0.66, h=0.26, tall=0.40)
    air = ((t - 0.925) % 1.0) / ((HIT - 0.925) % 1.0)
    seat = np.array([[0.0, 0.0, 0.84]])
    top = W(seat)[0]
    if air < 1:
        h = 1.02 * 4 * air * (1 - air)
        place = rigid(at=(top[0], top[1], top[2] + h), turns=(('z', 360 * air), ('x', -9 - 12 * math.sin(TAU * air)), ('y', -8 + 14 * math.sin(math.pi * air))), foot=0, size=0.94)
    else:
        place = rigid(at=(top[0], top[1], top[2] - 0.02), turns=(('z', 15 * look * grand + 26), ('x', -10 + args['pitch'] * 0.7), ('y', -8 - 3 * look * grand + 5 * ring)), squash=1 - 0.12 * ring, foot=0, size=0.94)
    velvet = tint(outward(lathe([(0.60, 0.075), (0.682, 0.075), (0.692, 0.195), (0.61, 0.195)], 72)), '#b0101f')
    for n, m, mat in (('crown', gold, A.p.crown), ('jewels', jew, A.p.gem), ('velvet', velvet, A.p.soft)):
        m.v = place(m.v)
        S.put(n, m, mat, warp=False)
    twinkle(A, 'twinkle', [(-0.72, -1.3, 1.62, 0.30, 0.30, 0.16), (0.70, -1.3, 1.40, 0.36, 0.44, 0.17), (0.05, -1.3, 1.78, 0.26, 0.60, 0.15), (-0.55, -1.3, 1.25, 0.24, 0.72, 0.15), (0.62, -1.3, 1.72, 0.22, 0.17, 0.13)], t)


# ---------------------------------------------------------------- a bag of chips
def bag(A, t):
    S = A.S
    # It hops twice, and the third time everything in it goes up in the air (and comes down in it again).
    hops = ((0.03, 0.13, 0.28), (0.21, 0.13, 0.28), (0.44, 0.17, 0.62))
    up, squash, tilt = 0.0, 1.0, 0.0
    for i, (a, air, h) in enumerate(hops):
        u = (t - a) / air
        if 0 < u < 1:
            up = h * 4 * u * (1 - u)
            squash += 0.10 * math.sin(math.pi * u)
            tilt += (-9, 9, 0)[i] * math.sin(math.pi * u)
        c = bump(t, a - 0.055, 0.075, 0.7)
        squash -= (0.13 if i < 2 else 0.24) * c
        q = ((t - a - air) % 1.0) * LONG
        nxt = (hops[i + 1][0] - a - air) * LONG if i < 2 else 1.6
        if q < nxt:
            squash -= (0.13 if i < 2 else 0.20) * hit(q, 6.5, 3.2)
    W = rigid(at=(0, 0, -0.98 + up), turns=(('x', 10), ('y', tilt)), squash=squash, foot=0)
    S.put('sack', M_(pr.sack(r=1.02, tall=1.62, fat=1.02, open_=1.16), W), A.p.cloth, warp=False)
    mark = tint(pr.on_round(pr.slab(pr.spade(0.40), -0.012, 0.012) + pr.slab(pr.stem(0.40), -0.012, 0.012), 1.02, 0.10), '#6b3f1d').at(0, 0, 0.66)
    S.put('mark', M_(mark, W), A.p.cloth, warp=False)
    cols = ['red', 'blue', 'green', 'black', 'gold']
    heap = []
    for i in range(9):
        a = 2.4 * i
        rr = 0.42 * math.sqrt((i + 0.4) / 9)
        jig = 0.05 * abs(wave(t, 5, h1(i))) * (1 if up > 0.02 else 0.15)
        c = pr.chip(cols[i % 5], 0.36, 0.11, mark=False).rot('x', 40 * math.sin(a * 1.7) + 30).rot('y', 34 * math.cos(a * 2.3)).at(rr * math.cos(a), rr * math.sin(a), 1.80 + 0.13 * (1 - rr / 0.44) + 0.05 * h1(i, 2) + jig)
        heap.append(M_(c, W))
    S.put('heap', group(*heap), A.p.gloss, warp=False)
    fly = []
    for i in range(22):
        big = i < 15
        t0 = 0.475 + 0.010 * (i % 5) + 0.02 * h1(i, 7) if big else (0.06 if i % 2 else 0.24) + 0.01 * i % 0.03
        long = (0.98 + 0.30 * h1(i, 3)) if big else 0.62
        s = ((t - t0) % 1.0) * LONG
        if s > long:
            continue
        x1 = (h1(i, 1) * 2 - 1) * 0.36
        out_ = (h1(i, 5) * 2 - 1) * (1.25 if big else 0.7)
        u = s / long
        top = (2.0 + 0.55 * h1(i, 4)) if big else 0.62
        p = (x1 + out_ * math.sin(math.pi * u), -0.30 - 0.5 * math.sin(math.pi * u), 0.78 + top * 4 * u * (1 - u) * 0.62)
        fly.append(pr.chip(cols[(i * 3) % 5], 0.34, 0.105, mark=False).rot('x', 90 * math.sin(math.pi * u) + 540 * u * (h1(i, 6) - 0.3)).rot('z', 200 * u).rot('y', 260 * u * (h1(i, 8) - 0.5)).at(*p))
    if fly:
        S.put('fly', group(*fly), A.p.gloss, warp=False)


def M_(m, W):
    m.v = W(m.v)
    return m


# ---------------------------------------------------------------- rich
def rich(A, t):
    f, S = A.f, A.S
    # He squeezes it (a coin pops out each time), rubs his cheek on it, and his eyes ring up.
    sq = max(0.0, wave(t, 4, 0.0)) ** 1.6 * (1 - bump(t, 0.46, 0.28, 0.2) * 0.7)
    cash = keys(t, (0.0, 0.0), (0.44, 0.0), (0.49, 1.0, back), (0.71, 1.0), (0.76, 0.0))
    rub = wave(t, 2, 0.1) * (1 - cash)
    W = warp(squash=1 - 0.045 * sq + 0.06 * cash, lean=-13 - 3 * rub, roll=-5 + 2 * rub, yaw=-14 + 10 * cash, pitch=2 - 5 * cash, x=0.52, z=0.0, size=0.90, y=0.45)
    S.warp = W
    o = A.mouth(0.36 + 0.03 * cash, 0.27 + 0.17 * cash, 0.15, z=-0.26)
    f.body(t, mouth=(o, 0.45), blush=0.9)
    f.inside_of(o, 0, 0, teeth=0.11, tongue=0.9)
    for sd in (-1, 1):
        if cash > 0.3:
            f.eye(sd, look=(0, 0), big=1 + 0.18 * cash, iris=False, pupil=0.01)
            x, z = sd * f.EX, f.EZ
            y = float(f.front(x, z)) - 0.27
            m = pr.shade(pr.letters('$', 'PassionOne-Bold', 0.56 * cash, 0.03, 0.012, 0.004), *pr.GOLD).rot('y', 10 * wave(t, 6)).at(x, y, z)
            S.put('cash' + str(sd), m, A.p.goldy)
        else:
            f.shut(sd, up=0.13 + 0.02 * sq, w=0.20)
        f.brows(sd, up=0.04 + 0.10 * cash, turn=8, bow=0.08)
    Ws = rigid(at=(-0.66, -0.55, -0.98), turns=(('x', 9), ('y', -4 + 2 * rub)), squash=1 + 0.05 * sq, wide=1 - 0.06 * sq, foot=0)
    S.put('sack', M_(pr.sack(r=0.80, tall=1.36, fat=1.0, open_=1.05), Ws), A.p.cloth, warp=False)
    mark = pr.shade(pr.letters('$', 'PassionOne-Bold', 0.80, 0.03, 0.012), *pr.GOLD)
    mark = pr.on_round(mark, 0.80, 0.06).at(0, 0, 0.72)
    S.put('mark', M_(mark, Ws), A.p.goldy, warp=False)
    heap = []
    for i in range(11):
        a = 2.4 * i
        rr = 0.33 * math.sqrt((i + 0.5) / 11)
        c = pr.coin(0.19, 0.055).rot('x', 40 * math.sin(a * 1.7) + 16).rot('y', 40 * math.cos(a * 2.3)).at(rr * math.cos(a), rr * math.sin(a), 1.50 + 0.12 * (1 - rr / 0.33) + 0.05 * h1(i, 2) + 0.03 * sq * h1(i, 3))
        heap.append(M_(c, Ws))
    for i in range(14):
        big = i >= 6
        t0 = (0.03 + 0.25 * (i % 4) + 0.02 * (i // 4)) if not big else 0.475 + 0.017 * (i - 6)
        s = ((t - t0) % 1.0) * LONG
        long = 0.95
        if s < long:
            v = np.array([(h1(i, 1) - 0.62) * 2.2, -0.9, 3.3 + 1.1 * h1(i, 2) + (0.5 if big else 0)])
            p = np.array([-0.66, -0.8, 0.52]) + v * s + np.array([0, 0, -4.6]) * s * s
            k = 1 - smooth(seg(s, long - 0.15, long))
            heap.append(pr.coin(0.19 * max(k, 0.02), 0.055 * max(k, 0.02)).rot('x', 700 * s * (0.4 + h1(i, 3))).rot('z', 300 * s).at(*p))
    S.put('coins', group(*heap), A.p.gold2, warp=False)
    # his arms round it
    for n, pts, r in (('armR', [(0.74, -0.42, -0.72), (0.20, -1.12, -0.84), (-0.36, -1.44, -0.76)], (0.15, 0.13, 0.115)),):
        c = np.array(pts)
        c[1:, 2] += 0.02 * sq
        f.limb(n, c, r)
    f.hand('handR', dict(curl=[(16, 22, 16)] * 4, apart=4, thumb=((-0.55, 0.80, 0.10), (-0.20, 0.96, 0.10))), side=1, at=(-0.62, -1.50 + 0.03 * sq, -0.74 + 0.02 * sq), turn=(('z', 180), ('y', -84), ('z', -6)), size=0.56, arm=0.02)


ACTS = {'gg': gg, 'king': king, 'bag': bag, 'rich': rich}
