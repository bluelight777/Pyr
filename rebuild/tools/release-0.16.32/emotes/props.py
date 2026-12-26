"""What he holds, wears and gets hit by. Every one a shape (`M`) with a colour at each of its points, for the one glossy paint."""
import math
import os
import bpy
import numpy as np
from kit import *

FONTS = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../../crates/app/assets/fonts/display')).replace('\\', '/') + '/'


def paint(m, rough=0.28, coat=0.6, emit=0.16, metal=0.0):
    nt = m.node_tree
    b = bsdf(m)
    a = nt.nodes.new('ShaderNodeAttribute')
    a.attribute_name = 'col'
    nt.links.new(a.outputs['Color'], b.inputs['Base Color'])
    nt.links.new(a.outputs['Color'], b.inputs['Emission Color'])
    put(b, 'Emission Strength', emit)
    put(b, 'Roughness', rough)
    put(b, 'Coat Weight', coat)
    put(b, 'Coat Roughness', 0.08)
    put(b, 'Metallic', metal)


def shade(m, *stops):
    """A colour that changes with height: (how far up, colour), from the bottom."""
    z = m.v[:, 2]
    q = (z - z.min()) / max(float(z.max() - z.min()), 1e-6)
    c = np.array([lin(k) for _, k in stops])
    m.att['col'] = np.stack([np.interp(q, [p for p, _ in stops], c[:, i]) for i in range(3)] + [np.ones(len(q))], 1).astype(F)
    return m


GOLD = ((0.0, '#c96a00'), (0.30, '#ff9d00'), (0.52, '#ffd02a'), (0.70, '#fff09a'), (0.82, '#ffd84a'), (1.0, '#ffb400'))


def tint(m, col):
    m.att['col'] = np.tile(np.array([*lin(col), 1], F), (len(m.v), 1))
    return m


def group(*ms):
    out = None
    for m in ms:
        if m is None:
            continue
        out = m if out is None else out + m
    return out


def copy(m):
    return M(m.v.copy(), [f.copy() for f in m.f], **{k: v.copy() for k, v in m.att.items()})


class Paints:
    def __init__(s, st):
        s.gloss = st.mat('paint', lambda m: paint(m, 0.28, 0.6, 0.26))
        s.soft = st.mat('soft', lambda m: paint(m, 0.75, 0.0, 0.22))
        s.gold = st.mat('gold', _gold)
        s.goldy = st.mat('goldy', lambda m: paint(m, 0.16, 1.0, 0.42, 0.25))
        s.gold2 = st.plain('gold2', '#ffc42e', rough=0.18, metal=0.45, coat=1.0, emit=0.42, ecol='#ffb81e')
        s.gem = st.mat('gem', lambda m: paint(m, 0.06, 1.0, 0.45))
        s.paper = st.mat('paper', lambda m: paint(m, 0.7, 0.0, 0.42))
        s.cloth = st.mat('cloth', lambda m: paint(m, 0.85, 0.0, 0.16))
        s.white = st.plain('whiteletters', '#ffffff', rough=0.35, coat=0.5, emit=0.45)
        s.glint2 = st.plain('glint2', '#ffffff', emit=1.0)
        s.sparkblue = st.plain('sparkblue', '#a8ecff', emit=2.4)
        s.neon = st.mat('neon', lambda m: paint(m, 0.25, 0.8, 0.6))
        s.note = st.mat('note', lambda m: paint(m, 0.55, 0.1, 0.22))
        s.rubber = st.plain('rubber', '#ffcf1f', rough=0.35, coat=0.5, emit=0.18)
        s.rubber2 = st.plain('rubber2', '#ffcf1f', rough=0.35, coat=0.5, emit=0.18)
        s.rubber3 = st.plain('rubber3', '#ff3b30', rough=0.35, coat=0.5, emit=0.2)
        s.lens = st.plain('lens', '#bfeaff', rough=0.04, coat=1.0, emit=0.12, alpha=0.24)
        s.pool = st.plain('pool', '#3fb4ff', rough=0.03, coat=1.0, emit=0.26, ecol='#2f9df2', alpha=0.60)
        s.bubble = st.plain('bubble', '#e8f8ff', rough=0.03, coat=1.0, emit=0.30, alpha=0.62)
        s.blast = st.mat('blast', _blast)
        s.greaseW = st.plain('greaseW', '#ffffff', rough=0.45, coat=0.3, emit=0.35)
        s.greaseR = st.plain('greaseR', '#e8162a', rough=0.25, coat=0.8, emit=0.22)
        s.greaseB = st.plain('greaseB', '#1d7dff', rough=0.35, coat=0.5, emit=0.30)
        s.nose = st.plain('nose', '#f0101f', rough=0.10, coat=1.0, emit=0.28)
        s.glove = st.plain('glove', '#ffffff', rough=0.55, coat=0.1, emit=0.22, sss=0.1)
        s.feather = st.mat('feather', lambda m: paint(m, 0.75, 0.05, 0.20))
        s.steel = st.plain('steel', '#dde5ef', rough=0.22, metal=0.30, coat=1.0, emit=0.20)
        s.steel2 = st.plain('steel2', '#9db0c8', rough=0.35, coat=0.6, emit=0.12)
        s.jar = st.plain('jar', '#cfe9ff', rough=0.05, coat=1.0, emit=0.10, alpha=0.34)
        s.snot = st.plain('snot', '#bfeaff', rough=0.03, coat=1.0, emit=0.22, alpha=0.42)
        s.navy = st.plain('navy', '#122a6b', rough=0.4, coat=0.4, emit=0.05)
        s.crown = st.plain('crown', '#ffdf62', rough=0.16, metal=0.5, coat=1.0, emit=0.40, ecol='#ffc93a')
        s.goldy2 = st.plain('goldy2', '#ffc21f', rough=0.12, metal=0.6, coat=1.0, emit=0.5)
        s.gloss2 = st.plain('boltedge', '#ff8a00', rough=0.4, emit=1.2)
        s.bolt = st.plain('bolt', '#fff27a', rough=0.3, emit=1.7)
        s.smoke = st.plain('smoke', '#8b8f9c', rough=0.95, emit=0.22, sss=0.2)
        s.golddark = st.plain('golddark', '#a86408', rough=0.35, metal=1.0, emit=0.05)
        s.outline = st.plain('outline', '#120c10', rough=0.4, coat=0.4)
        s.glass = st.plain('glass', '#0b0d14', rough=0.06, coat=1.0, spec=0.9)
        s.glint = st.plain('glint', '#ffffff', emit=3.0)
        s.spark = st.plain('spark', '#ffe88a', emit=2.6)
        s.steam = st.plain('steam', '#f4f6fa', rough=0.9, emit=0.42, sss=0.3)
        s.water = st.plain('water', '#59c3ff', rough=0.05, coat=1.0, emit=0.30, ecol='#3aa9f5')


def _gold(m):
    b = bsdf(m)
    put(b, 'Base Color', (*lin('#ffb52a'), 1))
    put(b, 'Metallic', 1.0)
    put(b, 'Roughness', 0.22)
    put(b, 'Coat Weight', 0.5)
    put(b, 'Emission Color', (*lin('#ff9d12'), 1))
    put(b, 'Emission Strength', 0.32)


def _blast(m):
    """Fire that's turning to smoke: it shines as much as it's fire yet."""
    paint(m, 0.7, 0.0, 0.5)
    nt = m.node_tree
    g = nt.nodes.new('ShaderNodeAttribute')
    g.attribute_name = 'glow'
    k = nt.nodes.new('ShaderNodeMath')
    k.operation = 'MULTIPLY_ADD'
    nt.links.new(g.outputs['Fac'], k.inputs[0])
    k.inputs[1].default_value, k.inputs[2].default_value = 0.75, 0.10
    nt.links.new(k.outputs[0], bsdf(m).inputs['Emission Strength'])


# ---------------------------------------------------------------- outlines (x, z), round their middle
def heart(r=1.0, n=64):
    t = np.linspace(0, TAU, n, endpoint=False)
    x = 16 * np.sin(t) ** 3
    z = 13 * np.cos(t) - 5 * np.cos(2 * t) - 2 * np.cos(3 * t) - np.cos(4 * t)
    return np.stack([x, z + 2.0], 1) * r / 17


def diamond(r=1.0, n=12):
    p = [(0, 1), (0.74, 0), (0, -1), (-0.74, 0)]
    out = []
    for a, b in zip(p, p[1:] + p[:1]):
        a, b = np.array(a, float), np.array(b, float)
        m = (a + b) / 2 * 0.86
        out.append(bezier(a, m, b, n=n)[:-1])
    return np.concatenate(out) * r


def spade(r=1.0):
    h = heart(1.0, 60)
    h[:, 1] *= -1
    h = h * 0.92 + np.array([0, 0.10])
    return h * r


def stem(r=1.0):
    return np.array([(-0.10, 0.1), (0.10, 0.1), (0.13, -0.55), (0.36, -0.92), (-0.36, -0.92), (-0.13, -0.55)]) * r


def circle(r=1.0, n=40, x=0.0, z=0.0):
    t = np.linspace(0, TAU, n, endpoint=False)
    return np.stack([x + r * np.cos(t), z + r * np.sin(t)], 1)


def star(r=1.0, k=0.45, n=5, turn=90):
    t = np.radians(turn) + np.arange(2 * n) * math.pi / n
    q = np.where(np.arange(2 * n) % 2 == 0, r, r * k)
    return np.stack([q * np.cos(t), q * np.sin(t)], 1)


def roundrect(w, h, r, n=8):
    out = []
    for cx, cz, a in ((w - r, h - r, 0), (-w + r, h - r, 90), (-w + r, -h + r, 180), (w - r, -h + r, 270)):
        t = np.radians(np.linspace(a, a + 90, n))
        out.append(np.stack([cx + r * np.cos(t), cz + r * np.sin(t)], 1))
    return np.concatenate(out)


def slab(o, y0, y1):
    """An outline with a thickness, front (y0) to back."""
    n = len(o)
    c = o.mean(0)
    a = np.stack([o[:, 0], np.full(n, y0), o[:, 1]], 1)
    b = np.stack([o[:, 0], np.full(n, y1), o[:, 1]], 1)
    i = np.arange(n)
    j = (i + 1) % n
    # (the faces' points are their own, so the edges stay sharp)
    v = np.concatenate([a, [[c[0], y0, c[1]]], b, [[c[0], y1, c[1]]], a, b])
    k = 2 * n + 2
    t = np.concatenate([np.stack([i, j, np.full(n, n)], 1), np.stack([j + n + 1, i + n + 1, np.full(n, 2 * n + 1)], 1)])
    q = np.stack([j + k, i + k, i + k + n, j + k + n], 1)
    return outward(M(v, [q, t]))


def holed(outer, hole, y):
    """A flat face with a hole in it (both outlines), facing the front."""
    from mathutils import Vector
    from mathutils.geometry import delaunay_2d_cdt
    n, m = len(outer), len(hole)
    p = [Vector((float(a), float(b))) for a, b in np.concatenate([outer, hole])]
    e = [(i, (i + 1) % n) for i in range(n)] + [(n + i, n + (i + 1) % m) for i in range(m)]
    v, _, f, _, _, _ = delaunay_2d_cdt(p, e, [], 0, 1e-6)
    v = np.array([(q[0], y, q[1]) for q in v], F)
    f = np.array(f, np.int32)
    c = v[f].mean(1)[:, (0, 2)]
    # (what lies in the hole's left out, and what's outside)
    f = f[inside(c, np.asarray(outer)) & ~inside(c, np.asarray(hole))]
    a = v[f]
    turn = np.cross(a[:, 1] - a[:, 0], a[:, 2] - a[:, 0])[:, 1] > 0
    f[turn] = f[turn][:, ::-1]
    return M(v, f)


def inside(p, o):
    x, y = p[:, 0][:, None], p[:, 1][:, None]
    a, b = o, np.roll(o, -1, 0)
    c = (a[:, 1][None] > y) != (b[:, 1][None] > y)
    with np.errstate(divide='ignore', invalid='ignore'):
        q = (b[:, 0] - a[:, 0])[None] * (y - a[:, 1][None]) / (b[:, 1] - a[:, 1])[None] + a[:, 0][None]
    return (np.sum(c & (x < q), 1) % 2) == 1


def pit(o, y0, y1):
    """What's behind a hole: its walls and its floor."""
    n = len(o)
    a = np.stack([o[:, 0], np.full(n, y0), o[:, 1]], 1)
    b = np.stack([o[:, 0], np.full(n, y1), o[:, 1]], 1)
    i = np.arange(n)
    j = (i + 1) % n
    c = b.mean(0)[None]
    return M(np.concatenate([a, b, b, c]), [np.stack([i, j, j + n, i + n], 1), np.stack([i + 2 * n, j + 2 * n, np.full(n, 3 * n)], 1)])


def puffy(o, deep, n=7, both=True):
    """An outline blown up like a cushion."""
    c = o.mean(0)
    q = np.sin(np.linspace(0, math.pi / 2, n))
    rings = []
    m = len(o)
    for side in ((-1, 1) if both else (-1,)):
        rr = [np.stack([c[0] + (o[:, 0] - c[0]) * k, np.full(m, side * deep * math.sqrt(max(1 - k * k, 0))), c[1] + (o[:, 1] - c[1]) * k], 1) for k in np.maximum(q, 1e-3)]
        rings += rr if side < 0 else rr[::-1]
    v = np.stack(rings).reshape(-1, 3)
    return outward(M(v, grid_faces(len(rings), m, wrap_v=True)))


# ---------------------------------------------------------------- letters
_LETTERS = {}


def letters(text, font='Chewy-Regular', size=1.0, deep=0.12, bevel=0.03, fat=0.0, space=1.0):
    """Letters with a thickness, their middle at 0, to look at from the front."""
    k = (text, font, size, deep, bevel, fat, space)
    if k not in _LETTERS:
        c = bpy.data.curves.new('t', 'FONT')
        c.body = text
        c.font = bpy.data.fonts.load(font if ':' in font else FONTS + font + '.ttf', check_existing=True)
        c.size, c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = size, deep, bevel, 3, fat
        c.resolution_u = 6
        c.space_character = space
        o = bpy.data.objects.new('t', c)
        bpy.context.scene.collection.objects.link(o)
        me = o.to_mesh()
        me.calc_loop_triangles()
        v = np.zeros(len(me.vertices) * 3, F)
        me.vertices.foreach_get('co', v)
        t = np.zeros(len(me.loop_triangles) * 3, np.int32)
        me.loop_triangles.foreach_get('vertices', t)
        v = v.reshape(-1, 3)
        o.to_mesh_clear()
        bpy.data.objects.remove(o)
        v = np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)
        mid = (v.min(0) + v.max(0)) / 2
        _LETTERS[k] = (v - mid, t.reshape(-1, 3))
    v, t = _LETTERS[k]
    return M(v.copy(), t.copy())


def balloon_g(fat=0.0):
    """A G blown up out of gold foil; `fat`: so much thicker all round, for the edge behind it."""
    a = np.radians(np.linspace(47, 350, 64))
    R, r = 0.76, 0.300
    c = np.stack([R * np.cos(a), 0 * a, 1.04 * R * np.sin(a)], 1)
    rr = np.full(64, r + fat)
    rr[:7] *= np.linspace(0.94, 1.0, 7)
    arc_ = tube(c, rr, 26, caps=9)
    bar = tube(np.array([(0.10, 0, -0.10), (0.30, 0, -0.10), (0.55, 0, -0.10), (0.76, 0, -0.11)]), 0.245 + fat, 26, caps=9)
    post = tube(np.array([(0.77, 0, -0.10), (0.77, 0, -0.18), (0.755, 0, -0.28)]), 0.262 + fat, 26, caps=9)
    return group(arc_, bar, post)


def edging(text, font, size, deep, w, space=1.0):
    """The same letters, fatter by `w` all round: a black edge to stand behind them. (No spikes at their sharp corners.)"""
    k = ('edge', text, font, size, deep, w, space)
    if k not in _LETTERS:
        a = letters(text, font, size, deep, 0.0, 0.0, space)
        b = letters(text, font, size, deep, w * 0.6, w * 0.6, space)
        n = a.v[:, None, (0, 2)] - 0
        v = b.v.copy()
        for i in range(0, len(v), 400):
            d = np.linalg.norm(v[i:i + 400, None, :][:, :, (0, 2)] - a.v[None, :, (0, 2)][0][None], axis=2)
            j, m = d.argmin(1), d.min(1)
            far = m > w * 1.45
            near = a.v[j][:, (0, 2)]
            e = v[i:i + 400][:, (0, 2)]
            e = np.where(far[:, None], near + (e - near) * (w * 1.45 / np.maximum(m, 1e-6))[:, None], e)
            v[i:i + 400, 0], v[i:i + 400, 2] = e[:, 0], e[:, 1]
        _LETTERS[k] = (v, b.f[0])
    v, t = _LETTERS[k]
    return M(v.copy(), t.copy())


# ---------------------------------------------------------------- chips, coins, cards, dice
CHIP = {'red': ('#d3202a', '#a8121d'), 'blue': ('#1f62d8', '#1546a6'), 'green': ('#18a04a', '#0f7a36'), 'black': ('#2a2a33', '#17171d'), 'gold': ('#f2b01e', '#c07d08'),
        'purple': ('#7a35d8', '#5a20a8')}
_CHIPS = {}


def arc(profile, a0, a1, ns=5):
    p = np.asarray(profile, float)
    a = np.linspace(a0, a1, ns)
    v = np.stack([p[:, 0][None] * np.cos(a)[:, None], p[:, 0][None] * np.sin(a)[:, None], np.broadcast_to(p[:, 1], (ns, len(p)))], -1).reshape(-1, 3)
    return M(v, grid_faces(ns, len(p)))


def chip(col='red', r=0.30, h=0.085, mark=True, fine=5):
    """A poker chip lying flat, its middle at 0."""
    k = (col, r, h, mark, fine)
    if k not in _CHIPS:
        c, d = CHIP[col]
        e = h / 2
        q = 0.18 * h
        side = [(0.70 * r, -e), (r - q, -e), (r - 0.3 * q, -e + 0.3 * q), (r, -e + q), (r, e - q), (r - 0.3 * q, e - 0.3 * q), (r - q, e), (0.70 * r, e)]
        parts = []
        n = 8
        for i in range(n):
            a, w = TAU * i / n, TAU / n
            parts.append(tint(arc(side, a, a + 0.62 * w, fine), c))
            parts.append(tint(arc(side, a + 0.62 * w, a + w, fine), '#fff8ec'))
        for s in (1, -1):
            f = lathe([(1e-4, s * e * 0.80), (0.66 * r, s * e * 0.80), (0.70 * r, s * e)], 32)
            if s < 0:
                f.f = [x[:, ::-1] for x in f.f]
            parts.append(tint(f, d))
            g = lathe([(0.60 * r, s * e * 0.80), (0.61 * r, s * e * 0.90), (0.635 * r, s * e * 0.90), (0.645 * r, s * e * 0.80)], 32)
            parts.append(tint(g, '#ffe9c4'))
            if mark:
                m = slab(spade(0.36 * r), -0.02 * r, 0.02 * r) + slab(stem(0.36 * r), -0.02 * r, 0.02 * r)
                m = m.rot('x', -90 if s > 0 else 90).at(0, 0, s * e * 0.86)
                parts.append(tint(m, '#fff4dc'))
        _CHIPS[k] = group(*parts)
    return copy(_CHIPS[k])


def coin(r=0.2, h=0.05):
    e = h / 2
    m = lathe([(1e-4, -e * 0.7), (0.74 * r, -e * 0.7), (0.80 * r, -e), (0.96 * r, -e), (r, -e * 0.6), (r, e * 0.6), (0.96 * r, e), (0.80 * r, e), (0.74 * r, e * 0.7), (1e-4, e * 0.7)], 36)
    for s in (1, -1):
        o = slab(star(0.5 * r, 0.5, 5), -0.03 * r, 0.03 * r).rot('x', -90 if s > 0 else 90).at(0, 0, s * e * 0.80)
        m = m + o
    return outward(m)


def stack(cols, r=0.30, h=0.085, seed=1, lift=None, squeeze=1.0):
    """Chips on one another from the ground up, a little out of line."""
    out = []
    z = h / 2
    for i, c in enumerate(cols):
        a, b = math.sin(seed * 7.1 + i * 2.7), math.sin(seed * 3.3 + i * 5.1)
        m = chip(c, r, h).rot('z', 40 * a + 23 * i).at(0.035 * r * a * 2, 0.035 * r * b * 2, z + (lift(i) if lift else 0))
        out.append(m)
        z += h * squeeze
    return group(*out)


RED, BLACK = '#dd1626', '#15151c'


def pip(suit, r=1.0, y0=-0.02, y1=0.0):
    col = RED if suit in 'hd' else BLACK
    if suit == 'h':
        return tint(slab(heart(r), y0, y1), col)
    if suit == 'd':
        return tint(slab(diamond(r), y0, y1), col)
    if suit == 's':
        return tint(slab(spade(r), y0, y1) + slab(stem(r), y0, y1), col)
    m = slab(circle(0.42 * r, 28, 0, 0.42 * r), y0, y1) + slab(circle(0.42 * r, 28, -0.45 * r, -0.16 * r), y0, y1) + slab(circle(0.42 * r, 28, 0.45 * r, -0.16 * r), y0, y1)
    return tint(m + slab(stem(r), y0, y1), col)


def card(rank='A', suit='s', w=0.62, h=0.88, back='#b3122a', thick=0.026):
    """A playing card standing up, its face to the front, its middle at 0."""
    o = roundrect(w, h, 0.10)
    face = tint(slab(o, -thick / 2, 0), '#fffdf6')
    rear = tint(slab(o, 0, thick / 2), '#fffdf6')
    y = -thick / 2
    parts = [face, rear]
    i = roundrect(w - 0.07, h - 0.07, 0.06)
    parts.append(tint(slab(i, thick / 2, thick / 2 + 0.006), back))
    for q in (0.62, 0.40, 0.18):
        parts.append(tint(slab(diamond(q * w), thick / 2, thick / 2 + 0.010 + 0.004 * (1 - q)), '#ffd9a0' if q != 0.40 else back))
    parts.append(pip(suit, 0.36, y - 0.012, y).at(0, 0, -0.02))
    for s in (1, -1):
        t = letters(rank, 'PassionOne-Bold', 0.42, 0.004, 0.0)
        t = tint(t, RED if suit in 'hd' else BLACK).at(-w + 0.17, y - 0.008, h - 0.20)
        p = pip(suit, 0.095, y - 0.012, y).at(-w + 0.17, 0, h - 0.46)
        k = t + p
        if s < 0:
            k = k.rot('y', 180)
        parts.append(k)
    return group(*parts)


def die(r=0.4, faces=None, open_=False):
    """A die, its corners round, its dots in it; 1 to the front, 6 behind."""
    n = 13
    u = np.linspace(-1, 1, n)
    a, b = np.meshgrid(u, u, indexing='ij')
    parts = []
    for ax, s in ((0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)):
        p = np.zeros((n, n, 3))
        o = [i for i in range(3) if i != ax]
        p[..., ax], p[..., o[0]], p[..., o[1]] = s, a, b
        q = np.clip(p, -0.72, 0.72)
        d = p - q
        d /= np.linalg.norm(d, axis=-1, keepdims=True) + 1e-9
        f = grid_faces(n, n)
        m = M((q + 0.28 * d).reshape(-1, 3) * r, f)
        if open_ and ax == 1 and s < 0:
            # (no flat part to its front: something else goes there)
            q_ = m.v / r
            flat = (np.abs(q_[f][:, :, 0]).max(1) < 0.721) & (np.abs(q_[f][:, :, 2]).max(1) < 0.721)
            f = f[~flat]
            m.f = [f]
        # face it out
        c = m.v[f[len(f) // 2]]
        if np.dot(np.cross(c[1] - c[0], c[2] - c[0]), c.mean(0)) < 0:
            m.f = [f[:, ::-1]]
        parts.append(tint(m, '#fdfdfb'))
    k = 0.42
    dots = {1: [(0, 0)], 2: [(-k, k), (k, -k)], 3: [(-k, k), (0, 0), (k, -k)], 4: [(-k, k), (k, k), (-k, -k), (k, -k)], 5: [(-k, k), (k, k), (0, 0), (-k, -k), (k, -k)],
            6: [(-k, k), (-k, 0), (-k, -k), (k, k), (k, 0), (k, -k)]}
    sides = {1: ('z', 0, 0), 6: ('z', 180, 0), 2: ('z', 90, 0), 5: ('z', -90, 0), 3: ('x', -90, 0), 4: ('x', 90, 0)}
    for num, (axis, deg, _) in sides.items():
        if faces is not None and num not in faces:
            continue
        for x, z in dots[num]:
            d = ball(0.17 * r * (1.5 if num == 1 else 1), 0.05 * r, 0.17 * r * (1.5 if num == 1 else 1), 20, 10).at(x * r, -r * 0.995, z * r)
            parts.append(tint(d.rot(axis, deg), '#d3202a' if num == 1 else '#1a1a22'))
    return group(*parts)


# ---------------------------------------------------------------- things to wear
def shades(front=None, w=0.62):
    """Sunglasses: (frames, lenses). Their bridge at 0."""
    def lens(sx):
        p = np.array([(0.09, 0.15), (0.34, 0.185), (0.62, 0.175), (0.66, 0.08), (0.58, -0.17), (0.40, -0.245), (0.21, -0.20), (0.11, -0.02)])
        o = spline(p, 56, closed=True)
        o[:, 0] *= sx
        return o
    fr, le = [], []
    for sx in (-1, 1):
        o = lens(sx)
        c = o.mean(0)
        big = c + (o - c) * np.array([1.17, 1.22])
        fr.append(_bent(slab(big, 0.0, 0.10)))
        le.append(_bent(puffy(c + (o - c) * 0.985, 0.07, 6, both=False).at(0, 0.004, 0)))
        a = np.array([(sx * 0.72, 0.09, 0.12), (sx * 0.90, 0.30, 0.11), (sx * 1.02, 0.75, 0.06)])
        fr.append(tube(spline(a, 14), 0.045, 10))
    fr.append(tube(spline([(-0.14, 0.0, 0.10), (0.0, -0.015, 0.135), (0.14, 0.0, 0.10)], 12), 0.042, 12).at(0, 0.03, 0))
    return group(*fr), group(*le)


def _bent(m, k=0.20):
    """Bent back round a face."""
    m.v = m.v.copy()
    m.v[:, 1] += k * m.v[:, 0] ** 2
    return m


PIXELS = ['##########################',
          '.##w#w#####....##w#w#####.'.replace('....', '.##.'),
          '..##w#w####....##w#w####..'.replace('....', '....'),
          '...#######......#######...',
          '....#####........#####....']


def pixelshades(px=0.062, deep=0.11):
    """The ones from the meme, as blocks. (black, white), their middle at 0."""
    out = {'#': [], 'w': []}
    n = max(map(len, PIXELS))
    for j, row in enumerate(PIXELS):
        for i, c in enumerate(row.ljust(n, '.')):
            if c == '.':
                continue
            x, z = (i - (n - 1) / 2) * px, (2 - j) * px
            o = np.array([(-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5)]) * px * 1.002 + np.array([x, z])
            out[c].append(slab(o, 0 if c == '#' else -0.008, deep))
    return group(*out['#']), group(*out['w'])


def crown(r=0.62, h=0.30, tall=0.44, n=5, ns=160):
    """A gold crown, (gold, jewels); it sits on z 0."""
    a = np.linspace(0, TAU, ns, endpoint=False)
    ph = (a * n / TAU - 0.25 * 0) % 1.0
    k = 1 - np.abs(2 * ph - 1)                    # 0 between two points, 1 at a point
    top = h + tall * k ** 1.35
    flare = 1 + 0.16 * (top / (h + tall))
    q = np.linspace(0, 1, 10)
    rows = []
    for inside in (0, 1):
        rr = r - 0.05 * inside
        z = q[None] * top[:, None]
        f = 1 + (flare[:, None] - 1) * q[None] ** 1.2
        v = np.stack([rr * f * np.cos(a)[:, None], rr * f * np.sin(a)[:, None], z], -1)
        rows.append(v)
    v = np.concatenate([rows[0], rows[1][:, ::-1]], 1)
    m = M(v.reshape(-1, 3), grid_faces(ns, 20, wrap_u=True, wrap_v=True))
    out = [outward(m)]
    for z, t in ((0.035, 0.050), (h * 0.88, 0.036)):
        f = 1 + 0.16 * (z / (h + tall)) ** 1.2
        c = np.stack([(r * f) * np.cos(a), (r * f) * np.sin(a), np.full(ns, z)], 1)
        out.append(tube(np.concatenate([c, c[:2]]), t, 10))
    jew = []
    for i in range(n):
        x = TAU * (i + 0.5) / n
        out.append(ball(0.088, nu=20, nv=12).at(r * 1.17 * math.cos(x), r * 1.17 * math.sin(x), h + tall + 0.03))
        for w, col, s in ((x, '#2f9dff', 0.085), (x + TAU / n / 2, '#ffffff', 0.056)):
            b = ball(s, 0.05, s * 1.15, 20, 12).rot('z', math.degrees(w) + 90).at((r + 0.02) * math.cos(w), (r + 0.02) * math.sin(w), h * 0.42)
            jew.append(tint(b, col))
    return group(*out), group(*jew)


# ---------------------------------------------------------------- steam, stars, bills
def cloud(r=0.2, seed=0, n=7):
    """A puff."""
    g = np.random.default_rng(seed)
    out = [ball(r * 0.72, nu=20, nv=12)]
    for i in range(n):
        a, b = TAU * i / n + g.uniform(-.3, .3), g.uniform(-0.5, 0.6)
        q = r * g.uniform(0.36, 0.52)
        out.append(ball(q, nu=18, nv=11).at(r * 0.66 * math.cos(a) * math.cos(b), r * 0.5 * math.sin(b * 2), r * 0.66 * math.sin(a)))
    return group(*out)


def sparkle(r=0.2, thin=0.16):
    return puffy(star(r, thin, 4), r * 0.12, 5)


def bill(w=0.34, h=0.16, bend=0.0, ph=0.0, curl=0.0):
    """A bank note, waving."""
    def sheet(o, y):
        def put_(x, z):
            return np.stack([x, y + bend * np.sin(x / w * 2.2 + ph) + curl * (x / w) ** 2, z], -1)
        return put_
    parts = []
    nu, nv = 18, 5

    def quad(w_, h_, y, col, flip=False):
        u, v = np.meshgrid(np.linspace(-w_, w_, nu), np.linspace(-h_, h_, nv), indexing='ij')
        return tint(M(sheet(None, y)(u.ravel(), v.ravel()), grid_faces(nu, nv, flip=flip)), col)
    for s in (-1, 1):
        parts += [quad(w, h, 0.004 * s, '#2f9e4f', s < 0), quad(w * 0.90, h * 0.80, 0.009 * s, '#c9efc0', s < 0), quad(w * 0.86, h * 0.72, 0.013 * s, '#4bbd68', s < 0)]
        rr, th = np.meshgrid(np.linspace(0, h * 0.55, 4), np.linspace(0, TAU, 24, endpoint=False), indexing='ij')
        c = M(sheet(None, 0.018 * s)((rr * np.cos(th)).ravel(), (rr * np.sin(th)).ravel()), grid_faces(4, 24, wrap_v=True, flip=s > 0))
        parts.append(tint(c, '#eafbe2'))
        t = letters('$', 'PassionOne-Bold', h * 1.25, 0.001, 0.0)
        t.v = t.v.copy()
        t.v[:, 1] += 0.022 * s + bend * np.sin(t.v[:, 0] / w * 2.2 + ph) + curl * (t.v[:, 0] / w) ** 2
        if s > 0:
            t.v[:, 0] *= -1
        parts.append(tint(t, '#1f7d3c'))
    return group(*parts)


# ---------------------------------------------------------------- a sack
def sack(r=0.62, tall=1.0, mouth_=0.30, lump=0.05, seed=2, fat=1.0, open_=1.0, col='#b98a55'):
    """A cloth sack tied at the neck, its foot on z 0. `fat` how full, `open_` how wide its mouth."""
    n = 40
    k = np.linspace(0, 1, n)
    prof = spline([(0.02, 0.0), (0.62 * fat, 0.01), (0.95 * fat, 0.14 * tall), (1.0 * fat, 0.40 * tall), (0.72 * fat, 0.72 * tall), (0.40, 0.90 * tall), (0.36, 0.95 * tall), (0.50 * open_ + 0.06, 1.10 * tall), (0.60 * open_ + 0.06, 1.17 * tall)], n)
    ns = 72
    a = np.linspace(0, TAU, ns, endpoint=False)
    A, K = np.meshgrid(a, k, indexing='ij')
    R = prof[:, 0][None] * r
    folds = 0.10 * np.exp(-((K - 0.76) / 0.10) ** 2) + 0.05 * np.clip((K - 0.80) / 0.2, 0, 1)
    R = R * (1 + folds * np.cos(11 * A + 0.8 * np.sin(3 * A)) + lump * np.sin(3 * A + seed) * np.sin(math.pi * K) * np.cos(4 * K + seed))
    v = np.stack([R * np.cos(A), R * np.sin(A), np.broadcast_to(prof[:, 1][None], A.shape)], -1)
    m = tint(M(v.reshape(-1, 3), grid_faces(ns, n, wrap_u=True)), col)
    inn = v[:, -14:].copy()
    inn[..., :2] *= 0.93
    i = tint(M(inn.reshape(-1, 3), grid_faces(ns, 14, wrap_u=True, flip=True)), '#6e4a28')
    ring = []
    zz = 0.925 * tall
    for j in range(2):
        c = np.stack([0.41 * r * np.cos(a), 0.41 * r * np.sin(a), np.full(ns, zz - 0.045 * j)], 1)
        ring.append(tint(tube(np.concatenate([c, c[:2]]), 0.035, 8), '#7c4a22'))
    ring.append(tint(tube(spline([(0.16, -0.42 * r, zz - 0.02), (0.24, -0.56 * r, zz - 0.14), (0.20, -0.62 * r, zz - 0.30)], 10), 0.026, 8), '#7c4a22'))
    ring.append(tint(tube(spline([(0.10, -0.42 * r, zz - 0.03), (0.06, -0.58 * r, zz - 0.13), (0.09, -0.66 * r, zz - 0.26)], 10), 0.026, 8), '#7c4a22'))
    return group(m, i, *ring)


def sack_front(r=0.62, tall=1.0, fat=1.0):
    """How far out its front is at a height."""
    prof = spline([(0.02, 0.0), (0.62 * fat, 0.01), (0.95 * fat, 0.14 * tall), (1.0 * fat, 0.40 * tall), (0.72 * fat, 0.72 * tall), (0.40, 0.90 * tall)], 40)
    return lambda z: np.interp(z, prof[:, 1], prof[:, 0] * r)


def on_round(m, r, off=0.0):
    """A flat thing wrapped onto something round of radius `r`, at its front."""
    m.v = m.v.copy()
    a = m.v[:, 0] / r
    y = m.v[:, 1].copy()
    m.v[:, 0] = (r - y + off) * np.sin(a)
    m.v[:, 1] = -(r - y + off) * np.cos(a)
    return m


def torn(m):
    """Paint for a card that's torn: only what's on its own side of the tear is there, and the paper shows white along it."""
    nt = m.node_tree
    N, L = nt.nodes.new, nt.links.new
    paint(m, 0.30, 0.5, 0.18)
    b = bsdf(m)

    def math_(op, *a):
        n = N('ShaderNodeMath')
        n.operation = op
        for i, x in enumerate(a):
            if isinstance(x, (int, float)):
                n.inputs[i].default_value = x
            else:
                L(x, n.inputs[i])
        return n.outputs[0]
    r = N('ShaderNodeAttribute')
    r.attribute_name = 'rest'
    s = N('ShaderNodeSeparateXYZ')
    L(r.outputs['Vector'], s.inputs[0])
    x, z, side = s.outputs[0], s.outputs[1], s.outputs[2]
    zig = math_('ADD', math_('MULTIPLY', math_('SUBTRACT', math_('PINGPONG', math_('MULTIPLY', z, 5.6), 1.0), 0.5), 0.20), math_('MULTIPLY', math_('SUBTRACT', math_('PINGPONG', math_('ADD', math_('MULTIPLY', z, 13.0), 0.3), 1.0), 0.5), 0.055))
    d = math_('MULTIPLY', math_('SUBTRACT', math_('ADD', x, math_('MULTIPLY', math_('SUBTRACT', z, 10.0), 0.10)), zig), side)
    L(math_('GREATER_THAN', d, 0.0), b.inputs['Alpha'])
    mix = N('ShaderNodeMix')
    mix.data_type = 'RGBA'
    L(math_('LESS_THAN', d, 0.028), mix.inputs['Factor'])
    ins = [i for i in mix.inputs if i.type == 'RGBA']
    out = [o for o in mix.outputs if o.type == 'RGBA'][0]
    col = next(n for n in nt.nodes if n.type == 'ATTRIBUTE' and n.attribute_name == 'col')
    L(col.outputs['Color'], ins[0])
    ins[1].default_value = (0.9, 0.88, 0.84, 1)
    L(out, b.inputs['Base Color'])
    L(out, b.inputs['Emission Color'])


def torn_half(m, side):
    m = copy(m)
    m.att['rest'] = np.stack([m.v[:, 0], m.v[:, 2] + 10.0, np.full(len(m.v), float(side))], 1).astype(F)
    return m


def bolt(r=1.0):
    p = np.array([(0.10, 1.0), (-0.34, 0.02), (-0.04, 0.02), (-0.24, -1.0), (0.36, 0.22), (0.05, 0.22), (0.42, 1.0)]) * r
    return p
