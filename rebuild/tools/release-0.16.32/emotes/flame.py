"""The flame himself: body, face, tears. All in his own space (feet at z -1, the face looking to -y), then bent and
squashed together by `warp`."""
import math
import bpy
import numpy as np
from kit import *

BASE = -0.98


def warp(squash=1.0, lean=0.0, roll=0.0, yaw=0.0, pitch=0.0, x=0.0, z=0.0, size=1.0, twist=0.0, y=0.0, pivot=BASE, wide=None):
    """Squash and stretch about his feet, a bend to the side (degrees at the top), then turned and moved."""
    k = wide if wide is not None else 1 / math.sqrt(max(squash, 0.05))
    R = (rotm('z', yaw) @ rotm('x', pitch)).T
    Rr = rotm('y', roll).T

    def go(v):
        v = np.asarray(v, float).copy()
        v[:, 2] -= pivot
        v[:, 0] *= k
        v[:, 1] *= k
        v[:, 2] *= squash
        if twist:
            a = np.radians(twist) * v[:, 2] / 2.0
            c, s_ = np.cos(a), np.sin(a)
            v[:, 0], v[:, 1] = v[:, 0] * c - v[:, 1] * s_, v[:, 0] * s_ + v[:, 1] * c
        if abs(lean) > 0.01:
            b = math.radians(lean) / 2.6
            r = 1 / b
            a = v[:, 2] * b
            q = r - v[:, 0]
            v[:, 0], v[:, 2] = r - q * np.cos(a), q * np.sin(a)
        v[:, 2] += pivot
        v = v @ R
        v[:, 2] -= pivot
        v = v @ Rr
        v[:, 2] += pivot
        v *= size
        if size != 1.0:
            v[:, 2] += pivot * (1 - size)
        v[:, 0] += x
        v[:, 1] += y
        v[:, 2] += z
        return v
    return go


# (where it starts, where it bends, its tip, how thick, how much it moves, where in the round it is)
TONGUES = [
    ((0.00, 0.02, 0.30), (-0.42, 0.0, 1.30), (0.26, 0.0, 2.34), 0.74, 1.0, 0.00),
    ((0.36, -0.10, 0.25), (0.62, -0.10, 1.02), (0.64, -0.10, 1.80), 0.45, 0.9, 0.31),
    ((-0.38, -0.10, 0.25), (-0.92, -0.10, 0.92), (-0.50, -0.10, 1.66), 0.44, 0.9, 0.62),
    ((0.62, 0.0, -0.05), (0.94, 0.0, 0.46), (0.97, 0.0, 1.14), 0.34, 0.7, 0.12),
    ((-0.64, 0.0, -0.05), (-1.10, 0.0, 0.40), (-0.90, 0.0, 1.02), 0.34, 0.7, 0.81),
    ((0.24, 0.40, 0.40), (0.40, 0.55, 1.20), (0.44, 0.50, 2.08), 0.42, 1.0, 0.50),
    ((-0.28, 0.40, 0.40), (-0.62, 0.55, 1.10), (-0.14, 0.50, 1.96), 0.42, 1.0, 0.18),
]


def body(t, fire=1.0, sway=1.0, licks=5, wind=0.0, h=0.036, extra=None, tongues=None):
    """The fire, at `t` round its loop: seven tongues that lick upward, each at its own time, and bits that fly off."""
    f = Field((-1.75, -1.35, -1.2), (1.75, 1.35, 2.2 + 0.75 * fire), h)
    f.egg((0, 0, 0), (1.0, 0.92, 0.97))
    f.egg((0, 0, -0.24), (1.04, 0.95, 0.76), k=0.3)
    f.egg((0, 0, 0.40), (0.74, 0.70, 0.86), k=0.35)
    for i, (a, b, c, r, amp, ph) in enumerate(tongues or TONGUES):
        a, b, c = (np.asarray(p, float) for p in (a, b, c))
        k = fire * (1 + 0.10 * sway * wave(t, licks, ph) + 0.05 * sway * wave(t, 2 * licks + 1, ph * 2.3))
        c = a + (c - a) * np.array([1, 1, k])
        b = a + (b - a) * np.array([1, 1, 0.5 + 0.5 * k])
        p = bezier(a, a + (b - a) * 0.6 + np.array([0, 0, 0.05]), b, c, n=18)
        s = np.linspace(0, 1, len(p))
        w = amp * sway * (0.15 * s ** 1.6 * np.sin(TAU * (licks * t + ph - 0.62 * s)) + 0.05 * s ** 2 * np.sin(TAU * ((licks + 2) * t + 1.7 * ph - 1.1 * s)))
        p[:, 0] += w + wind * s ** 1.5
        p[:, 1] += 0.4 * amp * sway * 0.14 * s ** 1.6 * np.cos(TAU * (licks * t + 0.3 + ph - 0.62 * s))
        rr = r * (1 - s) ** 1.05 * (1 + 0.42 * np.sin(np.pi * s ** 0.85)) + 0.014
        f.rope(p, rr, k=0.13 if i < 5 else 0.08)
    if extra:
        extra(f)
    return f.soften(2)


def flakes(t, fire=1.0, wind=0.0):
    """What comes off a tongue's tip, goes up and is gone: each of them so many times a round, one after another."""
    out = None
    for j, (x0, z0, ph, n) in enumerate(((0.66, 1.72, 0.10, 2), (-0.54, 1.58, 0.55, 2), (0.28, 2.22, 0.32, 3), (1.00, 1.05, 0.70, 2), (-0.94, 0.95, 0.02, 2), (-0.16, 1.95, 0.80, 2))):
        u = (n * t + ph) % 1.0
        g = min(u / 0.18, 1.0) * (1 - smooth(seg(u, 0.25, 1.0))) * 0.10 * min(fire, 1.4)
        if g < 0.004:
            continue
        z1 = z0 * (0.55 + 0.45 * fire) + 0.70 * u
        x1 = x0 + 0.10 * math.sin(TAU * u + j) + wind * 0.7 * (1 + u)
        d = drop(g, 2.6).rot('y', 14 * math.sin(TAU * u + j)).at(x1, -0.05, z1)
        out = d if out is None else out + d
    return out


def drop(r, long=2.2, ns=22, n=16):
    """A drop: round below, its tip above. Its round part's middle at 0."""
    a = np.linspace(-math.pi / 2, math.pi / 2, n)
    z = r * np.sin(a)
    x = r * np.cos(a)
    k = np.clip(np.sin(a), 0, 1)
    x = x * (1 - 0.62 * k ** 1.2)
    z = np.where(z > 0, z * long, z)
    return lathe(np.stack([np.maximum(x, 1e-4), z], 1), ns)


def heat(v, fire=1.0):
    """How far up the fire each point is: 0 in his face, 1 at the tips."""
    z = (v[:, 2] - 0.55) / (1.55 * max(fire, 0.4))
    side = np.clip((np.abs(v[:, 0]) - 0.72) / 0.5, 0, 1) * np.clip((v[:, 2] - 0.1) / 0.6, 0, 1)
    return np.clip(np.maximum(z, side * 0.8), 0, 1)


def ramp_node(nt, stops):
    n = nt.nodes.new('ShaderNodeValToRGB')
    e = n.color_ramp.elements
    while len(e) > 1:
        e.remove(e[-1])
    e[0].position, e[0].color = stops[0][0], (*lin(stops[0][1]), 1)
    for p, c in stops[1:]:
        x = e.new(p)
        x.color = (*lin(c), 1)
    return n


FIRE = [(0.0, '#ffd23a'), (0.13, '#ffb81e'), (0.30, '#ff8c0a'), (0.52, '#f7520a'), (0.78, '#dd2a0c'), (1.0, '#b8160f')]
RAGE = [(0.0, '#ff6a3a'), (0.25, '#fb3a1e'), (0.55, '#dd1c16'), (0.8, '#b00f12'), (1.0, '#7d0710')]


BLUE = [(0.0, '#8ae6ff'), (0.10, '#4cc4ff'), (0.24, '#1f92ff'), (0.45, '#0f5cff'), (0.74, '#1a32e0'), (1.0, '#3512b4')]


def fire_mat(m, glow=0.26):
    nt = m.node_tree
    b = bsdf(m)
    N, L = nt.nodes.new, nt.links.new
    at = N('ShaderNodeAttribute')
    at.attribute_name = 'heat'
    lw = N('ShaderNodeLayerWeight')
    lw.inputs['Blend'].default_value = 0.42
    p = N('ShaderNodeMath')
    p.operation = 'POWER'
    L(lw.outputs['Facing'], p.inputs[0])
    p.inputs[1].default_value = 1.15
    a = N('ShaderNodeMath')
    a.operation = 'MULTIPLY_ADD'
    L(p.outputs[0], a.inputs[0])
    a.inputs[1].default_value = 0.86
    c = N('ShaderNodeMath')
    c.operation = 'MULTIPLY'
    L(at.outputs['Fac'], c.inputs[0])
    c.inputs[1].default_value = 0.80
    L(c.outputs[0], a.inputs[2])
    r1, r2 = ramp_node(nt, FIRE), ramp_node(nt, RAGE)
    L(a.outputs[0], r1.inputs[0])
    L(a.outputs[0], r2.inputs[0])
    mad = N('ShaderNodeAttribute')
    mad.attribute_name = 'mad'
    mx = N('ShaderNodeMix')
    mx.data_type = 'RGBA'
    L(mad.outputs['Fac'], mx.inputs['Factor'])
    ins = [i for i in mx.inputs if i.type == 'RGBA']
    out = [o for o in mx.outputs if o.type == 'RGBA'][0]
    L(r1.outputs['Color'], ins[0])
    L(r2.outputs['Color'], ins[1])
    r3 = ramp_node(nt, BLUE)
    L(a.outputs[0], r3.inputs[0])
    hot = N('ShaderNodeAttribute')
    hot.attribute_name = 'hot'
    m3 = N('ShaderNodeMix')
    m3.data_type = 'RGBA'
    L(hot.outputs['Fac'], m3.inputs['Factor'])
    ins3 = [i for i in m3.inputs if i.type == 'RGBA']
    L(out, ins3[0])
    L(r3.outputs['Color'], ins3[1])
    out = [o for o in m3.outputs if o.type == 'RGBA'][0]
    bl = N('ShaderNodeAttribute')
    bl.attribute_name = 'blush'
    m2 = N('ShaderNodeMix')
    m2.data_type = 'RGBA'
    L(bl.outputs['Fac'], m2.inputs['Factor'])
    ins2 = [i for i in m2.inputs if i.type == 'RGBA']
    out2 = [o for o in m2.outputs if o.type == 'RGBA'][0]
    L(out, ins2[0])
    ins2[1].default_value = (*lin('#ff4b2b'), 1)
    L(out2, b.inputs['Base Color'])
    L(out2, b.inputs['Emission Color'])
    put(b, 'Emission Strength', glow)
    put(b, 'Roughness', 0.42)
    put(b, 'Coat Weight', 0.85)
    put(b, 'Coat Roughness', 0.10)
    put(b, 'Subsurface Weight', 0.18)
    put(b, 'Subsurface Radius', (0.5, 0.18, 0.06))
    put(b, 'Subsurface Scale', 0.35)


def mouth_line(w, open_, curve, skew=0.0, n=26, top=0.10, sharp=2.2):
    """A mouth's outline round (0, 0): `w` half as wide as it is, `open_` how far down it opens, `curve` how high its corners are (a smile is above 0)."""
    u = np.linspace(-1, 1, n)
    up = curve * (u ** 2) + top * open_ * (1 - u ** 2) + skew * u
    dn = curve * (u ** 2) - open_ * (1 - np.abs(u) ** sharp) ** 0.75 + skew * u
    x = w * u
    a = np.stack([x, up], 1)
    b = np.stack([x, dn], 1)[::-1]
    # its corners round
    p = np.concatenate([a, b[1:-1]])
    for _ in range(2):
        p = (np.roll(p, 1, 0) + 2 * p + np.roll(p, -1, 0)) / 4
    return p


def prism(o, y0, y1):
    """The outline `o` (x, z) drawn out from y0 to y1 (numbers, or one for each point)."""
    n = len(o)
    y0, y1 = np.broadcast_to(y0, n), np.broadcast_to(y1, n)
    a = np.stack([o[:, 0], y0, o[:, 1]], 1)
    b = np.stack([o[:, 0], y1, o[:, 1]], 1)
    c0, c1 = a.mean(0)[None], b.mean(0)[None]
    v = np.concatenate([a, b, c0, c1])
    i = np.arange(n)
    j = (i + 1) % n
    q = np.stack([i, j, j + n, i + n], 1)
    t = np.concatenate([np.stack([j, i, np.full(n, 2 * n)], 1), np.stack([i + n, j + n, np.full(n, 2 * n + 1)], 1)])
    # (which way round the outline goes decides which way it faces)
    area = np.sum(o[:, 0] * np.roll(o[:, 1], -1) - np.roll(o[:, 0], -1) * o[:, 1])
    if area < 0:
        q, t = q[:, ::-1], t[:, ::-1]
    return outward(M(v, [q, t]))


class Flame:
    def __init__(s, st):
        s.st = st
        s.fire = st.mat('fire', fire_mat)
        s.white = st.plain('eyewhite', '#ffffff', rough=0.18, coat=0.6, emit=0.34)
        s.iris = st.plain('iris', '#7a3a12', rough=0.25, coat=0.5, emit=0.05)
        s.black = st.plain('pupil', '#150a08', rough=0.15, coat=0.9)
        s.shine = st.plain('shine', '#ffffff', emit=1.6)
        s.rim = st.plain('eyerim', '#9a3c0e', rough=0.5)
        s.brow = st.plain('brow', '#6e2413', rough=0.5, emit=0.02)
        s.line = st.plain('line', '#4c150d', rough=0.45)
        s.inside = st.plain('inside', '#5c0d12', rough=0.6, emit=0.03)
        s.tongue = st.plain('tongue', '#ee4b4b', rough=0.32, coat=0.5, emit=0.10)
        s.teeth = st.plain('teeth', '#ffffff', rough=0.2, coat=0.6, emit=0.42)
        s.lid = st.plain('lid', '#ff9d1c', rough=0.42, coat=0.4, emit=0.28)
        s.lidc = {c: st.plain('lid-' + c, h, rough=0.35, coat=0.5, emit=0.2) for c, h in (('red', '#a8121d'), ('blue', '#1546a6'), ('hot', '#1f6bff'))}
        s.lids = None
        s.lidmad = st.plain('lidmad', '#d9241a', rough=0.42, coat=0.4, emit=0.22)
        s.heart = st.plain('heart', '#f0142f', rough=0.16, coat=1.0, emit=0.22, ecol='#ff2a3f', sss=0.1)
        s.tear = st.plain('tear', '#6fd0ff', rough=0.06, coat=1.0, emit=0.30, ecol='#4db8ff')

    def body(s, t, mad=0.0, hot=0.0, blush=0.5, mouth=None, name='body', flecks=True, **kw):
        fd = body(t, **kw)
        m = fd.mesh()
        s.front = fd.front()
        v = m.v
        m.att['heat'] = heat(v, kw.get('fire', 1.0))
        m.att['mad'] = np.asarray(mad(v), F) if callable(mad) else np.full(len(v), mad, F)
        m.att['hot'] = np.asarray(hot(v), F) if callable(hot) else np.full(len(v), hot, F)
        b = np.zeros(len(v), F)
        for sx in (-1, 1):
            q = ((v[:, 0] - sx * 0.66) / 0.26) ** 2 + ((v[:, 2] + 0.16) / 0.17) ** 2
            b = np.maximum(b, np.exp(-q * 1.1) * (v[:, 1] < 0))
        m.att['blush'] = b * blush
        cut = None
        if mouth is not None:
            o, depth = mouth
            y = s.front(o[:, 0], o[:, 1])
            s.st.put('mouthcut', prism(o, -2.2, y.max() + depth), s.inside, hide=True)
            q = np.concatenate([o, o[:2]])
            s.st.put('lip', tube(s.on(q[:, 0], q[:, 1], 0.0), 0.021, 8), s.line)
            cut = 'mouthcut'
        s.st.put(name, m, [s.fire, s.inside] if cut else s.fire, cut=cut)
        q = flakes(t, kw.get('fire', 1.0), kw.get('wind', 0.0))
        if q is not None and flecks:
            q.att['heat'] = np.full(len(q.v), 0.55, F)
            q.att['mad'] = np.asarray(mad(q.v), F) if callable(mad) else np.full(len(q.v), mad, F)
            q.att['blush'] = np.zeros(len(q.v), F)
            q.att['hot'] = np.asarray(hot(q.v), F) if callable(hot) else np.full(len(q.v), hot, F)
            s.st.put(name + 'flakes', q, s.fire)
        return fd

    def on(s, x, z, off=0.0):
        """A point (or many) on the front of him."""
        return np.stack([np.asarray(x, float), s.front(x, z) - off, np.asarray(z, float)], -1)

    def hand(s, name, pose='open', side=1, at=(1.0, -0.6, 0.0), turn=(), size=0.72, warp=False, mad=0.0, heat_=0.10, arm=0.30, blue=0.0):
        """A hand of his. `side` 1: the one on the right of the picture (its thumb to the middle when its palm faces us). `turn`: (axis, degrees) one after another."""
        m = hand(pose, arm=arm)
        if side < 0:
            m.v[:, 0] *= -1
            m.f = [f[:, ::-1] for f in m.f]
        m.v *= size
        for ax, d in turn:
            m.rot(ax, d)
        m.at(*at)
        s.hot(m, mad, heat_, blue)
        s.st.put(name, m, s.fire, warp=warp)
        return m

    def hot(s, m, mad=0.0, heat_=0.1, blue=0.0):
        n = len(m.v)
        m.att['hot'] = np.full(n, blue, F)
        m.att['heat'], m.att['mad'], m.att['blush'] = np.full(n, heat_, F), np.full(n, mad, F), np.zeros(n, F)
        return m

    def limb(s, name, pts, r=0.13, mad=0.0, warp=False, heat_=0.25, n=16, blue=0.0):
        """An arm or a leg, along the points."""
        c = spline(np.array(pts, float), n)
        rr = r if np.isscalar(r) else np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(r)), r)
        s.st.put(name, s.hot(tube(c, rr, 16), mad, heat_, blue), s.fire, warp=warp)

    # -- the eyes
    EX, EZ, EA, EB, EC = 0.37, 0.20, 0.235, 0.285, 0.17

    def eye(s, side, look=(0, 0), pupil=1.0, lid=0.0, tilt=0.0, low=0.0, big=1.0, mad=0.0, x=None, z=None, iris=True):
        """One open eye. `lid` 0 to 1: how far its lid's down (`tilt`: down more toward the middle); `low`: the lower one, up."""
        n = 'L' if side < 0 else 'R'
        ex, ez = side * (s.EX if x is None else x), s.EZ if z is None else z
        a, b, c = s.EA * big, s.EB * big, s.EC * (0.5 + 0.5 * big)
        y = float(np.min(s.front([ex, ex, ex - 0.6 * a, ex + 0.6 * a], [ez, ez - 0.75 * b, ez, ez]))) + 0.055
        e = ball(a, c, b, 40, 26).at(ex, y, ez)
        s.st.put('eye' + n, e, s.white)
        th = np.linspace(0, TAU, 49)
        rx, rz = ex + a * 0.985 * np.cos(th), ez + b * 0.985 * np.sin(th)
        s.st.put('rim' + n, tube(np.stack([rx, np.minimum(s.front(rx, rz) - 0.004, y - 0.03), rz], 1), 0.017, 8), s.rim)

        def disc(name, u0, w0, r, mat, up, out=0.0, ax=1.0, ns=36):
            rr = np.linspace(0, 1, 7)
            th = np.linspace(0, TAU, ns, endpoint=False)
            g, h = np.meshgrid(rr, th, indexing='ij')
            u = u0 + r * g * np.cos(h) * ax
            w = w0 + r * g * np.sin(h) * a / b
            k = np.sqrt(np.clip(1 - u * u - w * w, 0.0, 1))
            v = np.stack([ex + a * u * (1 + up), y - c * k * (1 + up) - out, ez + b * w * (1 + up)], -1).reshape(-1, 3)
            s.st.put(name + n, M(v, grid_faces(7, ns, wrap_v=True, flip=True)), mat)
        u0, w0 = look[0] * 0.42, look[1] * 0.38
        if iris:
            disc('iris', u0, w0, 0.62 * pupil, s.iris, 0.015, 0.002)
        disc('pupil', u0, w0, (0.47 if iris else 0.55) * pupil, s.black, 0.03, 0.006)
        disc('shine', u0 - 0.19 * pupil, w0 + 0.21 * pupil, 0.17 * pupil, s.shine, 0.05, 0.011)
        disc('shine2', u0 + 0.17 * pupil, w0 - 0.21 * pupil, 0.075 * pupil, s.shine, 0.05, 0.011)

        def lidm(name, frac, up):
            if frac <= 0.01:
                return
            k = 1.14
            nu, nv = 30, 12
            th = np.radians(np.linspace(-96, 96, nu))
            edge = np.radians(lerp(88, -78, frac)) - np.radians(26 * tilt * (1 if up else 0)) * np.sin(th) * -side
            top = np.radians(90)
            if not up:
                edge = np.radians(lerp(-88, 60, frac)) * np.ones_like(th)
                top = np.radians(-90)
            q = np.linspace(0, 1, nv)
            ph = edge[:, None] + (top - edge[:, None]) * q[None]
            v = np.stack([ex + k * a * np.cos(ph) * np.sin(th)[:, None], y - k * c * np.cos(ph) * np.cos(th)[:, None], ez + k * b * np.sin(ph)], -1)
            m = M(v.reshape(-1, 3), grid_faces(nu, nv, flip=not up))
            m = m + tube(v[:, 0], 0.020, 10)
            s.st.put(name + n, m, s.lids or (s.lidmad if mad > 0.5 else s.lid))
        lidm('lid', lid, True)
        lidm('low', low, False)

    def shut(s, side, up=0.12, w=0.20, thick=0.048, x=None, z=None, turn=0.0):
        """A shut eye: a thick line, `up` its bow (a laughing eye's is above 0, a sleeping one's below)."""
        ex, ez = side * (s.EX if x is None else x), (s.EZ if z is None else z)
        u = np.linspace(-1, 1, 17)
        px, pz = w * u, up * (1 - u ** 2) - up * 0.45
        a = math.radians(turn * -side)
        px, pz = px * math.cos(a) - pz * math.sin(a), px * math.sin(a) + pz * math.cos(a)
        r = thick * (1 - 0.45 * np.abs(u) ** 2.5)
        s.st.put('shut' + ('L' if side < 0 else 'R'), tube(s.on(ex + px, ez + pz, 0.012), r, 12), s.line)

    def brows(s, side, up=0.0, turn=0.0, bow=0.05, w=0.19, thick=0.046, x=None, mad=0.0):
        """A brow: `up` from where it rests, `turn` its inner end up (above 0: sad) or down (angry)."""
        ex, ez = side * (0.38 if x is None else x), 0.60 + up
        u = np.linspace(-1, 1, 15)
        px, pz = w * u, bow * (1 - u ** 2)
        a = math.radians(turn * -side)
        px, pz = px * math.cos(a) - pz * math.sin(a), px * math.sin(a) + pz * math.cos(a)
        t = u * -side
        r = thick * (1 - 0.55 * np.clip(-t, 0, 1) ** 1.6) * (1 - 0.15 * np.clip(t, 0, 1) ** 2)
        s.st.put('brow' + ('L' if side < 0 else 'R'), tube(s.on(ex + px, ez + pz, 0.030), r, 12), s.brow)

    # -- the mouth
    def smile(s, w=0.3, curve=0.08, z=-0.30, x=0.0, skew=0.0, thick=0.036):
        """A shut mouth, a line."""
        u = np.linspace(-1, 1, 21)
        r = thick * (1 - 0.35 * np.abs(u) ** 3)
        s.st.put('lips', tube(s.on(x + w * u, z + curve * (u ** 2) + skew * u, 0.008), r, 12), s.line)

    def inside_of(s, o, x, z, teeth=0.0, tongue=0.0, low=0.0, wag=0.0, out=0.0):
        """What's in an open mouth with the outline `o`: teeth above (how far down they come), below, and a tongue."""
        lo, hi = o.min(0), o.max(0)
        w = (hi[0] - lo[0]) / 2
        cx = (hi[0] + lo[0]) / 2
        if teeth > 0:
            u = np.linspace(-1, 1, 31)
            up = np.interp(cx + u * w, *_edge(o, True))
            dn = up - teeth * (1 - 0.35 * u ** 4)
            t = _strip(s, cx + u * w * 1.02, up + 0.05, dn, 0.055)
            s.st.put('teeth', t, s.teeth)
        if low > 0:
            u = np.linspace(-1, 1, 31)
            dn = np.interp(cx + u * w, *_edge(o, False))
            t = _strip(s, cx + u * w * 1.02, dn + low * (1 - 0.35 * u ** 4), dn - 0.05, 0.055)
            s.st.put('teethlow', t, s.teeth)
        if tongue > 0:
            h = hi[1] - lo[1]
            y = float(max(s.front(cx, lo[1]), s.front(cx, lo[1] - 0.12)))
            rz = min(h * 0.40, 0.22) * tongue
            m = ball(w * 0.62, 0.17 + out, rz, 30, 18).at(cx + wag, y + 0.27 - out, lo[1] + rz * 0.62)
            s.st.put('tongue', m, s.tongue)


def _edge(o, top):
    """The upper (or lower) edge of an outline, as x and z to look up."""
    i, j = np.argmin(o[:, 0]), np.argmax(o[:, 0])
    n = len(o)
    a = o[np.arange(i, i + ((j - i) % n) + 1) % n]
    b = o[np.arange(j, j + ((i - j) % n) + 1) % n][::-1]
    e = a if (a[:, 1].mean() > b[:, 1].mean()) == top else b
    k = np.argsort(e[:, 0])
    return e[k, 0], e[k, 1]


def _strip(s, x, z1, z0, back):
    """A row of teeth: a band that follows the front of him, `back` behind it, a little round."""
    n, m = len(x), 9
    q = np.linspace(0, 1, m)
    z = z1[:, None] + (z0 - z1)[:, None] * q[None]
    y = s.front(np.repeat(x, m), z.ravel()).reshape(n, m) + back - 0.028 * np.sin(np.pi * np.clip(q, 0.0, 1))[None]
    v = np.stack([np.repeat(x[:, None], m, 1), y, z], -1)
    b = v.copy()
    b[..., 1] += 0.10
    f = grid_faces(n, m)
    v = np.concatenate([v.reshape(-1, 3), b.reshape(-1, 3)])
    # (a rim, so it's closed: along the bottom, where it shows)
    i = np.arange(n - 1) * m + m - 1
    rim = np.stack([i, i + m, i + m + n * m, i + n * m], 1)
    return M(v, [f[:, ::-1], f + n * m, rim])


# ---------------------------------------------------------------- hands
# How far each finger's three joints are bent (degrees), first finger to last; how far apart they are; the thumb: which way
# its two bones go (to the side, up, toward the palm).
POSES = {
    'open': dict(curl=[(8, 12, 8), (4, 10, 8), (6, 12, 8), (12, 16, 10)], apart=9, thumb=((-0.80, 0.55, 0.10), (-0.45, 0.90, 0.05))),
    'flat': dict(curl=[(4, 6, 4)] * 4, apart=2, thumb=((-0.75, 0.65, 0.10), (-0.40, 0.95, 0.05))),
    'fist': dict(curl=[(82, 98, 62), (84, 98, 62), (84, 98, 62), (82, 98, 62)], apart=0, thumb=((-0.35, 0.70, 0.62), (0.75, 0.42, 0.38))),
    'up': dict(curl=[(82, 98, 62), (84, 98, 62), (84, 98, 62), (82, 98, 62)], apart=0, thumb=((-1.0, 0.25, 0.02), (-1.0, -0.12, -0.05))),
    'point': dict(curl=[(2, 4, 3), (84, 98, 62), (84, 98, 62), (82, 98, 62)], apart=0, thumb=((-0.35, 0.70, 0.62), (0.75, 0.42, 0.38))),
    'pinch': dict(curl=[(48, 52, 24), (52, 60, 34), (58, 66, 40), (62, 72, 44)], apart=2, thumb=((-0.55, 0.62, 0.62), (0.18, 0.86, 0.52))),
    'grip': dict(curl=[(44, 62, 42), (46, 62, 42), (46, 62, 42), (46, 62, 42)], apart=2, thumb=((-0.62, 0.40, 0.68), (0.10, 0.62, 0.78))),
}


def blend_pose(a, b, k):
    a, b = POSES[a] if isinstance(a, str) else a, POSES[b] if isinstance(b, str) else b
    return dict(curl=[tuple(lerp(x, y, k) for x, y in zip(p, q)) for p, q in zip(a['curl'], b['curl'])], apart=lerp(a['apart'], b['apart'], k),
                thumb=tuple(tuple(lerp(x, y, k) for x, y in zip(p, q)) for p, q in zip(a['thumb'], b['thumb'])))


_HANDS = {}


def hand(pose='open', h=0.026, arm=0.30):
    """A right hand, its palm to the front (-y), its fingers up, its thumb to -x. About one tall."""
    key = (pose, arm) if isinstance(pose, str) else None
    if key in _HANDS:
        return M(_HANDS[key][0].copy(), _HANDS[key][1])
    q = POSES[pose] if isinstance(pose, str) else pose
    lo, hi = (-0.95, -0.62, -0.42 - arm), (0.62, 0.42, 0.98)
    f, g = Field(lo, hi, h), Field(lo, hi, h)
    f.egg((0, 0, 0.0), (0.305, 0.150, 0.27))
    f.egg((0, 0.005, 0.13), (0.305, 0.140, 0.19), k=0.08)
    f.egg((-0.16, -0.035, -0.10), (0.135, 0.125, 0.17), k=0.09)
    f.egg((0.15, -0.025, -0.08), (0.12, 0.115, 0.18), k=0.09)
    f.rope([(0, 0.01, -0.12), (0, 0.02, -0.30 - arm * 0.5), (0, 0.02, -0.28 - arm)], [0.155, 0.135, 0.125], k=0.08)
    for i in range(4):
        x = -0.222 + 0.148 * i
        z = 0.215 + (0.0, 0.030, 0.018, -0.030)[i]
        ln = (0.95, 1.05, 0.98, 0.80)[i]
        a = math.radians(q['apart'] * (i - 1.4))
        p = np.array([x, 0.0, z - 0.08])
        pts, phi = [p, np.array([x, 0.0, z])], 0.0
        for c, l in zip(q['curl'][i], (0.205, 0.165, 0.125)):
            phi += math.radians(c)
            d = np.array([math.sin(a) * math.cos(phi), -math.sin(phi), math.cos(phi) * math.cos(a)])
            pts.append(pts[-1] + d * l * ln)
        c = spline(np.array(pts), 16)
        g.rope(c, np.linspace(0.101, 0.090, 16) * (0.92 if i == 3 else 1.0), k=0.012)
    f.merge(g, 0.055)
    b1, b2 = (np.array([v[0], -v[2], v[1]], float) for v in q['thumb'])
    b1, b2 = b1 / np.linalg.norm(b1), b2 / np.linalg.norm(b2)
    p0 = np.array([-0.15, -0.03, -0.10])
    p1 = p0 + b1 * 0.24
    p2 = p1 + b2 * 0.23
    c = spline(np.array([p0, (p0 + p1) / 2 + 0.01, p1, (p1 + p2) / 2 + (b1 - b2) * 0.012, p2]), 16)
    f.rope(c, np.concatenate([np.linspace(0.135, 0.114, 8), np.linspace(0.115, 0.100, 8)]), k=0.05)
    m = f.soften(1).mesh()
    if key:
        _HANDS[key] = (m.v.copy(), m.f)
    return m
