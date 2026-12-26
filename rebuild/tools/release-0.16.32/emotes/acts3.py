from acts2 import *


def rigid(at=(0, 0, 0), turns=(), squash=1.0, wide=None, foot=-1.0, size=1.0):
    """A thing's place: squashed about its foot, turned about its middle, then moved."""
    k = 1 / math.sqrt(max(squash, 0.1)) if wide is None else wide

    def go(v):
        v = np.asarray(v, float).copy()
        for ax, d in turns:
            v = v @ rotm(ax, d).T
        v[:, 2] = (v[:, 2] - foot) * squash + foot
        v[:, 0] *= k
        v *= size
        return v + np.asarray(at, float)
    return go


FLAT = lambda y: (lambda x, z: np.full(np.broadcast(np.asarray(x, float), np.asarray(z, float)).shape, float(y)) if np.ndim(x) or np.ndim(z) else np.float64(y))


# ---------------------------------------------------------------- a chip with a face
def chipman(A, col, W, mouth=None, R=1.12, H=0.40):
    """A poker chip on its edge, big, with room for a face on the front. `W`: its place."""
    S, f = A.S, A.f
    S.warp = W
    c, d = pr.CHIP[col]
    e = H / 2
    key = f'chip-{col}'
    if not hasattr(A, '_cm'):
        A._cm = {}
    if key not in A._cm:
        q = 0.09
        side = rounded([(0.80 * R, -e), (R, -e), (R, e), (0.80 * R, e)], q, 6)
        parts, n = [], 8
        for i in range(n):
            a, w = TAU * (i - 0.31) / n + math.pi / 2, TAU / n
            parts.append(tint(pr.arc(side, a, a + 0.62 * w, 10), c))
            parts.append(tint(pr.arc(side, a + 0.62 * w, a + w, 7), '#fff8ec'))
        back_ = lathe([(1e-4, e * 0.9), (0.80 * R, e * 0.9), (0.81 * R, e)], 64)
        parts.append(tint(back_, d))
        for r0, t in ((0.795, 0.020),):
            a = np.linspace(0, TAU, 97)
            parts.append(tint(tube(np.stack([r0 * R * np.cos(a), r0 * R * np.sin(a), np.full(97, -e + 0.006)], 1), t, 8), '#fff1d6'))
        # (its face is the side at -z here, turned to the front)
        A._cm[key] = group(*parts).rot('x', -90)
        A._cm[key].v[:, 1] *= 1
        disc = weld(lathe(rounded([(1e-4, -e + 0.03), (0.79 * R, -e + 0.03), (0.79 * R, e * 0.85), (1e-4, e * 0.85)], 0.02, 3), 96)).rot('x', -90)
        A._cm[key + 'd'] = tint(outward(disc), c)
    ring, disc = copy(A._cm[key]), copy(A._cm[key + 'd'])
    # (which way it faces: its flat side with the ring is to the front)
    if ring.v[:, 1].min() > -e + 0.01:
        pass
    f.front = FLAT(-e + 0.03)
    f.lids = f.lidc.get(col)
    S.put('chipring', ring, A.p.gloss)
    o, depth = mouth
    q = np.concatenate([o, o[:2]])
    S.put('lip', tube(f.on(q[:, 0], q[:, 1], 0.0), 0.021, 8), f.line)
    S.put('chipface', tint(pr.holed(pr.circle(0.80 * R, 96), o, -e + 0.03), c), A.p.gloss, smooth=False)
    S.put('pit', pr.pit(o, -e + 0.03, -e + depth), f.inside)


# ---------------------------------------------------------------- bad chip day
def sob(A, t):
    f, S = A.f, A.S
    heave = wave(t, 7)
    x = 0.34 * wave(t, 1)
    big = keys(t, (0.0, 0.5), (0.22, 0.4), (0.32, 1.0), (0.74, 1.0), (0.90, 0.5))
    W = rigid(at=(x, 0, 0.52 + 0.04 * max(0, heave)), turns=(('y', math.degrees(x / 1.12) * 1.0 + 3 * wave(t, 3) * big), ('z', 9 * wave(t, 1, 0.2))), squash=1 - 0.05 * big * heave, foot=-1.12, size=1.36)
    o = A.mouth(0.30 + 0.06 * big, 0.22 + 0.17 * big + 0.05 * heave * big, -0.13, z=-0.30, sharp=3.2, top=0.25)
    chipman(A, 'red', W, mouth=(o, 0.30))
    f.inside_of(o, 0, 0, tongue=1.0, wag=0.03 * wave(t, 14))
    for sd in (-1, 1):
        f.eye(sd, look=(0.15 * wave(t, 1), 0.25), pupil=1.15, lid=0.14 + 0.16 * big, tilt=-0.7, low=0.14 + 0.10 * heave * big, big=0.92)
        f.brows(sd, up=0.0 + 0.02 * heave, turn=26, bow=0.03, w=0.17)
        # tears down its cheeks, one after another
        for j in range(3):
            u = (t * 4 + j / 3 + (0.5 / 3 if sd > 0 else 0)) % 1.0
            zz = 0.02 - 0.95 * u ** 1.5
            xx = sd * (0.40 + 0.10 * u)
            k = min(u / 0.15, 1.0)
            r = 0.085 * k * (0.7 + 0.5 * big)
            y = -0.22 if xx * xx + zz * zz < 0.9 else -0.28
            S.put(f'run{sd}{j}', drop(r, 2.0 + 0.8 * u).scale(1, 0.6, 1).at(xx, y, zz), f.tear)
    # a plaster on his forehead
    b = tint(pr.slab(pr.roundrect(0.235, 0.075, 0.07), -0.205, -0.15), '#f3c89a')
    q = tint(pr.slab(pr.roundrect(0.085, 0.073, 0.012), -0.212, -0.15), '#e0a877')
    dots = [tint(ball(0.011, 0.006, 0.011, 8, 6).at(dx, -0.213, dz), '#b98253') for dx in (-0.04, 0.0, 0.04) for dz in (-0.03, 0.03)]
    S.put('plaster', group(b, q, *dots).scale(0.9, 1, 0.9).rot('y', 38).at(-0.50, 0.028, 0.60), A.p.soft)


# ---------------------------------------------------------------- boss chip
def boss(A, t):
    f, S = A.f, A.S
    # He comes round like a flipped coin, stops dead facing you, the shades drop, and a gold tooth flashes.
    spin = 720 * (1 - (1 - smooth(seg(t, 0.0, 0.30))) ** 1.0)
    over = 14 * math.exp(-5 * max(0, (t - 0.29)) * LONG) * math.sin(TAU * 2.2 * max(0, (t - 0.29)) * LONG) if t > 0.29 else 0
    jump = 0.42 * math.sin(math.pi * seg(t, 0.03, 0.28)) if 0.03 < t < 0.28 else 0
    land = ((t - 0.28) % 1.0) * LONG
    ring = hit(land, 7, 3.0) if land < 1.2 else 0
    dip = bump(t, 0.95, 0.06, 0.6) + bump(t, 0.0, 0.03, 0.2) * 0
    nod = max(0.0, wave(t, 4, 0.0)) * keys(t, (0.0, 0), (0.52, 0), (0.58, 1), (0.90, 1), (0.96, 0))
    lean = 7 * keys(t, (0.0, 0), (0.42, 0), (0.50, 1), (0.90, 1), (0.98, 0))
    W = rigid(at=(0.02 * wave(t, 1), 0, 0.46 + jump + 0.030 * wave(t, 3, 0.1)), turns=(('x', 7 * nod - 3 + 1.5 * wave(t, 2)), ('z', spin + over + 6 * wave(t, 1, 0.15)), ('y', lean + 1.5 * wave(t, 2, 0.3))), squash=1 - 0.10 * ring - 0.10 * dip, foot=-1.12, size=1.36)
    grin = keys(t, (0.0, 0.8), (0.28, 0.4), (0.44, 1.0), (0.95, 1.0), (0.999, 0.8))
    o = A.mouth(0.36, 0.10 + 0.13 * grin, 0.12, x=0.04, z=-0.36, skew=0.04, top=0.40, sharp=3.4)
    chipman(A, 'blue', W, mouth=(o, 0.22))
    f.inside_of(o, 0, 0, teeth=0.30)
    # the gold tooth
    S.put('gold', ball(0.050, 0.03, 0.062, 16, 10).at(0.22, -0.185, -0.335), A.p.goldy2)
    down = keys(t, (0.0, 1.0), (0.31, 1.0), (0.375, 0.0, lambda x: x ** 2.4), (0.90, 0.0), (0.965, 1.05), (0.999, 1.0))
    S.pre = ''
    fr, le = pr.shades()
    for n, m, mat in (('shades', fr, A.p.outline), ('shadeslens', le, A.p.glass)):
        # (a flat face: the glasses aren't bent so far, nor their arms)
        m.v[:, 1] = m.v[:, 1] - 0.20 * m.v[:, 0] ** 2 * 0.75
        keep = np.minimum(m.v[:, 1], 0.12)
        m.v[:, 1] = keep
        m.v[:, 0] = np.clip(m.v[:, 0], -0.80, 0.80)
        m.scale(1.02, 1, 1.05).rot('x', -30 * down).at(0, -0.33, 0.13 + 0.46 * down)
        S.put(n, m, mat)
    if down > 0.25:
        for sd in (-1, 1):
            f.eye(sd, look=(0, 0.1), lid=0.35, tilt=0.2, big=0.9)
    else:
        for sd in (-1, 1):
            f.brows(sd, up=0.02 + (0.10 * keys(t, (0.0, 0), (0.62, 0), (0.67, 1), (0.78, 1), (0.83, 0)) if sd > 0 else 0), turn=-7, bow=0.05, w=0.18)
    tip = W(np.array([[0.22, -0.4, -0.335]]))[0]
    twinkle(A, 'twinkle', [(tip[0], tip[1] - 0.2, tip[2], 0.34, 0.44, 0.17), (tip[0] + 0.24, tip[1] - 0.2, tip[2] - 0.12, 0.14, 0.48, 0.12)], t)


# ---------------------------------------------------------------- dice, laughing
def lol(A, t):
    f, S = A.f, A.S
    r = 0.60
    if not hasattr(A, '_die'):
        A._die = pr.die(r, faces=[2, 5, 3, 4], open_=True)
        A._plate = tint(pr.slab(np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * 0.7201 * r, -r, -r + 0.42), '#fdfdfb')
    for w, (sd, hop) in enumerate(((-1, 0.10), (1, 0.55))):
        S.pre = 'ab'[w]
        ha = wave(t, 9, 0.0 if sd < 0 else 0.4)
        u = seg(t, hop, hop + 0.20) if hop <= t <= hop + 0.20 else 0.0
        up = 1.15 * 4 * u * (1 - u)
        roll = -sd * 360 * smooth(u) if 0 < u < 1 else 0.0
        q = ((t - hop - 0.20) % 1.0) * LONG
        ring = hit(q, 7, 3.2) if q < 1.0 else 0
        crouch = bump(t, hop - 0.055, 0.065, 0.75)
        shake = 0.0 if 0 < u < 1 else 1.0
        W = rigid(at=(sd * (0.86 + 0.03 * wave(t, 2)), -0.1 * sd, (0.12 if sd < 0 else 0.50) + up + 0.045 * max(0, ha) * shake), size=1.24,
                  turns=(('z', sd * -24 + 4 * wave(t, 1)), ('x', 12 - 6 * shake * ha * 0.5), ('y', sd * 9 + 5 * wave(t, 2, 0.1 * sd) * shake + roll)),
                  squash=1 - 0.16 * ring - 0.20 * crouch + 0.05 * ha * shake + (0.10 * math.sin(math.pi * u) if 0 < u < 1 else 0), foot=-r)
        S.warp = W
        f.front = FLAT(-r * 0.995)
        k = 0.68
        f.EX, f.EZ, f.EA, f.EB, f.EC = 0.25, 0.14, 0.15, 0.18, 0.10
        o = fl.mouth_line(0.29, 0.26 + 0.05 * ha, 0.10) + np.array([0, -0.10])
        c = np.concatenate([o, o[:2]])
        S.put('lip', tube(f.on(c[:, 0], c[:, 1], 0.0), 0.017, 8), f.line)
        S.put('die', copy(A._die), A.p.gloss)
        S.put('plate', tint(pr.holed(np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * 0.7201 * r, o, -r), '#fdfdfb'), A.p.gloss, smooth=False)
        S.put('pit', pr.pit(o, -r, -r + 0.28), f.inside)
        f.inside_of(o, 0, 0, teeth=0.075, tongue=0.85)
        for e in (-1, 1):
            f.shut(e, up=0.10 + 0.02 * ha, w=0.13, thick=0.034)
            f.brows(e, up=-0.24 + 0.02 * ha, turn=8, bow=0.04, w=0.11, thick=0.030, x=0.25)
            d = drop(0.075 * (1 + 0.1 * ha), 2.0).rot('y', -e * 52).scale(1, 0.7, 1).at(e * 0.45, -r - 0.02, 0.09)
            S.put('tear' + str(e), d, f.tear)
    S.pre = ''
    f.EX, f.EZ, f.EA, f.EB, f.EC = fl.Flame.EX, fl.Flame.EZ, fl.Flame.EA, fl.Flame.EB, fl.Flame.EC
    at = [0.03 + 0.05 * i for i in range(19)]

    def start(a, i):
        sd = -1 if i % 2 else 1
        return (sd * 1.70, -0.7, 0.42 if sd < 0 else 0.80)

    def vel(i):
        sd = -1 if i % 2 else 1
        return (sd * (0.7 + 0.9 * h1(i)), -0.2, 1.8 + 1.4 * h1(i, 2))
    drops(A, 'spray', fling(at, t, 0.55, start, vel), lambda i: 0.045 + 0.03 * h1(i, 3), f.tear)


# ---------------------------------------------------------------- aces
def aces(A, t):
    S = A.S
    # Two cards, face down; one turns over, then the other: aces. They fan out, and the light runs over them.
    out = keys(t, (0.0, 0.25), (0.06, 0.0), (0.34, 0.0), (0.44, 1.0, back), (0.88, 1.0), (0.965, 0.25))
    for i, (suit, a0) in enumerate((('h', 0.08), ('s', 0.20))):
        sd = -1 if i == 0 else 1
        turn = 180 + 180 * back(seg(t, a0, a0 + 0.12), 1.5)
        turn += 180 * smooth(seg(t, 0.895 + 0.03 * i, 0.965 + 0.03 * i))
        up = math.sin(math.pi * seg(t, a0, a0 + 0.12)) + 0.8 * math.sin(math.pi * seg(t, 0.895 + 0.03 * i, 0.965 + 0.03 * i))
        bob = 0.03 * wave(t, 2, 0.25 * i)
        m = pr.card('A', suit, back='#b3122a').scale(1.22, 1.22, 1.22)
        m.rot('z', turn).rot('y', sd * (5 + 9 * out) + 2 * wave(t, 1, 0.3 * i)).rot('x', -6 + 5 * wave(t, 1, 0.1 + 0.5 * i))
        m.at(sd * (0.40 + 0.26 * out), -0.10 - 0.45 * i - 0.35 * up, 0.24 + 0.24 * up + bob - (0.10 if i else 0))
        S.put('card' + str(i), m, A.p.gloss, warp=False)
    spots = [(-1.45, -1.0, 1.25, 0.34, 0.20, 0.17), (1.55, -1.0, 1.35, 0.40, 0.33, 0.18), (1.72, -1.0, -0.35, 0.22, 0.38, 0.15), (-1.66, -1.0, -0.40, 0.25, 0.44, 0.16), (0.15, -1.2, 1.62, 0.26, 0.40, 0.15),
             (-1.1, -1.0, 1.55, 0.20, 0.58, 0.14), (1.35, -1.0, -0.80, 0.26, 0.64, 0.15), (1.60, -1.0, 1.0, 0.24, 0.74, 0.14)]
    twinkle(A, 'twinkle', spots, t)
    u = once(t, 0.32, 0.50)
    if u > 0:
        out_ = None
        for j in range(14):
            a = TAU * j / 14 + 0.1
            r0, r1 = 1.35 + 0.9 * smooth(u), 1.35 + 0.9 * smooth(u) + 0.40 * math.sin(math.pi * min(u * 1.1, 1))
            if r1 - r0 < 0.02:
                continue
            c = np.array([(math.cos(a) * q, 0.6, 0.25 + math.sin(a) * q) for q in np.linspace(r0, r1, 8)])
            m = tube(c, np.linspace(0.018, 0.045, 8) * (1 - 0.6 * u), 8)
            out_ = m if out_ is None else out_ + m
        if out_ is not None:
            S.put('rays', out_, A.p.spark, warp=False)


# ---------------------------------------------------------------- bad beat
def badbeat(A, t):
    S, f = A.S, A.f
    HIT = 0.27
    if not hasattr(A, '_torn'):
        A._torn = S.mat('torn', pr.torn)
        c = pr.card('A', 'h', back='#1b3fa0')
        A._halves = [pr.torn_half(c, sd) for sd in (-1, 1)]
    # The best hand you've had all night, and it knows it. A bolt, a crack, and it hangs there in two, smoking; then it pulls itself together.
    since = ((t - HIT) % 1.0) * LONG
    BACK = 0.84
    proud = keys(t, (0.0, 0.3), (0.12, 0.8), (0.22, 1.0), (HIT, 1.0), (0.30, 0.0), (0.93, 0.0))
    apart = 0.0
    if HIT <= t < BACK:
        apart = 1 - math.exp(-5.0 * since)
    elif t >= BACK:
        q = seg(t, BACK, BACK + 0.055)
        apart = (1 + 0.22 * math.sin(math.pi * min(q * 1.6, 1))) * (1 - q ** 2.4)
    clap = ((t - BACK - 0.055) % 1.0) * LONG
    ring = hit(clap, 7, 3.4) if clap < 1.0 else 0.0
    whole = 1 - apart
    if apart < 0.004:
        m = pr.card('A', 'h', back='#1b3fa0')
        m.v = rigid(at=(0, 0, 0.40 + 0.03 * wave(t, 2) + 0.05 * proud), turns=(('z', 13 * wave(t, 2, 0.1)), ('y', 3 * wave(t, 2, 0.35))), squash=1 + 0.07 * ring, foot=-0.9, size=1.62 * (1 + 0.05 * proud))(m.v)
        S.put('whole', m, A.p.gloss, warp=False)
    for i, sd in enumerate((-1, 1)):
        if apart < 0.004:
            break
        jolt = 0.06 * math.exp(-6 * since) * wave(since, 17) if t >= HIT else 0.0
        swing = 6 * wave(since, 0.85) * math.exp(-0.9 * since) * apart + 2.2 * wave(t, 3, 0.25 * i) * apart
        m = copy(A._halves[i])
        m.v = rigid(at=(sd * 0.25 * apart + jolt, -0.004 * i - 0.04 * i * apart, 0.40 - 0.13 * apart + 0.03 * wave(t, 2) * whole + 0.05 * proud),
                    turns=(('x', -5 * apart), ('z', sd * 9 * apart + 13 * wave(t, 2, 0.1) * whole), ('y', sd * (13 * apart) + swing + 3 * wave(t, 2, 0.35) * whole)),
                    squash=1 + 0.07 * ring, foot=-0.9, size=1.62 * (1 + 0.05 * proud))(m.v)
        S.put('half' + str(i), m, A._torn, warp=False)
    # the bolt
    b = (t - (HIT - 0.035)) / 0.105
    if 0 < b < 1:
        k = 1.0 if b > 0.25 else b / 0.25
        flick = 1.0 if int(b * 12) % 3 else 0.82
        o = pr.bolt(1.62 * flick)
        o = o[o[:, 1] > 1.62 - 3.3 * k] if k < 1 and False else o
        z = 1.55 + 1.7 * (1 - k)
        m = pr.slab(o, -0.09, 0.09).rot('y', 12).at(0.16, -0.75, 0.80 + 1.9 * (1 - k))
        S.put('bolt', m, A.p.bolt, warp=False)
        e = pr.slab(o * np.array([1.30, 1.07]), 0.0, 0.10).rot('y', 12).at(0.16, -0.66, 0.80 + 1.9 * (1 - k))
        S.put('boltedge', e, A.p.gloss2, warp=False)
    # bits of it, and smoke
    out = None
    if t > HIT and since < 1.1:
        for i in range(18):
            a = TAU * h1(i)
            v = np.array([math.cos(a) * (0.9 + 1.6 * h1(i, 2)), -0.6 * h1(i, 3), 1.2 + math.sin(a) * 1.8])
            p = np.array([0.1 * math.cos(a), -0.3, 0.3 + 0.9 * (h1(i, 4) - 0.5)]) + v * since + np.array([0, 0, -3.3]) * since * since
            r = 0.075 * (1 - since / 1.1) * (0.6 + 0.7 * h1(i, 5))
            if r > 0.006:
                m = tint(pr.slab(np.array([(-r, -r * 0.7), (r, -r), (r * 0.6, r), (-r * 0.8, r * 0.8)]), -0.012, 0.012), '#fff6ea' if i % 3 else '#dd1626').rot('x', 500 * since * h1(i, 6)).rot('y', 400 * since * h1(i, 7)).at(*p)
                out = m if out is None else out + m
    if out is not None:
        S.put('bits', out, A.p.gloss, warp=False)
    puffs = None
    for j in range(4):
        q = ((since - 0.06 - 0.36 * j) / 0.95) if t > HIT else 0
        if 0 < q < 1:
            r = 0.24 * (0.35 + 0.9 * q) * (1 - smooth(seg(q, 0.5, 1)))
            if r > 0.02:
                m = pr.cloud(r, seed=20 + j).at(0.20 * math.sin(j * 2.4) + 0.12 * math.sin(5 * q), -0.45, 0.95 + 1.25 * q)
                puffs = m if puffs is None else puffs + m
    if puffs is not None:
        S.put('smoke', puffs, A.p.smoke, warp=False)


ACTS = {'sob': sob, 'boss': boss, 'lol': lol, 'aces': aces, 'badbeat': badbeat}
