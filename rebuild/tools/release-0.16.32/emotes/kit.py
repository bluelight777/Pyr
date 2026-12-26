"""Pyr's emotes in 3D: a flame with a face, and what it holds. Every shape is made afresh for every picture from numbers
(numpy), so whatever moves can squash, stretch and bend, and a loop's last picture runs into its first."""
import math
import os
import bpy
import numpy as np
import openvdb as vdb

TAU = 2 * math.pi
# (Kept from picture to picture, what Cycles knows of the scene is made sooner; and now and then, with several of these beside each other, a shape lost its colours and was
# black from there on: `bad.py`.)
KEEP = os.environ.get('KEEP', '1') == '1'
F = np.float32


# ---------------------------------------------------------------- times and curves
def lerp(a, b, t):
    return a + (b - a) * t


def clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))


def smooth(x):
    x = clamp(x)
    return x * x * (3 - 2 * x)


def smoother(x):
    x = clamp(x)
    return x * x * x * (x * (6 * x - 15) + 10)


def seg(t, a, b):
    """How far t is from a to b, 0 to 1."""
    return clamp((t - a) / (b - a)) if b != a else float(t >= a)


def back(x, s=1.9):
    """Goes past where it's going, and comes back."""
    x = clamp(x) - 1
    return x * x * ((s + 1) * x + s) + 1


def spring(x, f=3.0, d=5.0):
    """0 at 0, to 1, ringing as it settles."""
    if x <= 0:
        return 0.0
    return 1 - math.exp(-d * x) * math.cos(TAU * f * x)


def wave(t, n=1, ph=0.0):
    return math.sin(TAU * (n * t + ph))


def keys(t, *ks, ease=smooth, loop=True):
    """Through (time, value) pairs, each stretch eased; round to the first again. A value may be a number or an array; a third thing in a pair is the
    ease of the stretch that ends there."""
    ks = sorted(ks, key=lambda k: k[0])
    if loop:
        t = t % 1.0
        ks = [(ks[-1][0] - 1, *ks[-1][1:])] + ks + [(ks[0][0] + 1, *ks[0][1:])]
    if t <= ks[0][0]:
        return ks[0][1]
    for a, b in zip(ks, ks[1:]):
        if t <= b[0]:
            e = b[2] if len(b) > 2 else ease
            u = e(seg(t, a[0], b[0]))
            return a[1] + (np.asarray(b[1]) - np.asarray(a[1])) * u if isinstance(a[1], (tuple, list, np.ndarray)) else lerp(a[1], b[1], u)
    return ks[-1][1]


# ---------------------------------------------------------------- shapes (v: n x 3, f: a list of arrays of quads and triangles)
class M:
    def __init__(s, v, f, **att):
        s.v = np.asarray(v, F).reshape(-1, 3)
        s.f = [np.asarray(x, np.int32) for x in (f if isinstance(f, list) else [f]) if len(x)]
        s.att = att

    def at(s, *p):
        s.v = s.v + np.asarray(p, F)
        return s

    def scale(s, *k):
        s.v = s.v * np.asarray(k, F)
        return s

    def rot(s, axis, deg):
        s.v = s.v @ rotm(axis, deg).T
        return s

    def __add__(s, o):
        n = len(s.v)
        att = {k: np.concatenate([s.att[k], o.att[k]]) for k in s.att if k in o.att}
        return M(np.concatenate([s.v, o.v]), s.f + [f + n for f in o.f], **att)


def volume(m):
    n = 0.0
    for f in m.f:
        for a, b, c in ((0, 1, 2), (0, 2, 3))[:f.shape[1] - 2]:
            p, q, r = m.v[f[:, a]], m.v[f[:, b]], m.v[f[:, c]]
            n += float(np.einsum('ij,ij->i', p, np.cross(q, r)).sum()) / 6
    return n


def outward(m):
    """A closed shape's faces turned to face out."""
    if volume(m) < 0:
        m.f = [f[:, ::-1] for f in m.f]
    return m


def weld(m):
    """Points in one place made one."""
    _, i, j = np.unique(np.round(m.v, 4), axis=0, return_index=True, return_inverse=True)
    j = j.ravel()
    f = []
    for x in m.f:
        x = j[x]
        if x.shape[1] == 4:
            bad = (x[:, 0] == x[:, 1]) | (x[:, 1] == x[:, 2]) | (x[:, 2] == x[:, 3]) | (x[:, 3] == x[:, 0])
            f.append(x[~bad])
            tri = x[bad]
            keep = []
            for q in tri:
                u = list(dict.fromkeys(q.tolist()))
                if len(u) == 3:
                    keep.append(u)
            if keep:
                f.append(np.array(keep))
        else:
            f.append(x[(x[:, 0] != x[:, 1]) & (x[:, 1] != x[:, 2]) & (x[:, 2] != x[:, 0])])
    return outward(M(m.v[i], f, **{k: a[i] for k, a in m.att.items()}))


def rotm(axis, deg):
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    return {
        'x': np.array([[1, 0, 0], [0, c, -s], [0, s, c]], F),
        'y': np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]], F),
        'z': np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]], F),
    }[axis]


def grid_faces(nu, nv, wrap_u=False, wrap_v=False, flip=False):
    iu = np.arange(nu if wrap_u else nu - 1)
    iv = np.arange(nv if wrap_v else nv - 1)
    a, b = np.meshgrid(iu, iv, indexing='ij')
    a, b = a.ravel(), b.ravel()
    a1, b1 = (a + 1) % nu, (b + 1) % nv
    q = np.stack([a * nv + b, a1 * nv + b, a1 * nv + b1, a * nv + b1], 1)
    return q[:, ::-1] if flip else q


def ball(rx=1.0, ry=None, rz=None, nu=36, nv=22):
    ry, rz = rx if ry is None else ry, rx if rz is None else rz
    th = np.linspace(0, TAU, nu, endpoint=False)
    ph = np.linspace(-math.pi / 2, math.pi / 2, nv)
    t, p = np.meshgrid(th, ph, indexing='ij')
    v = np.stack([rx * np.cos(p) * np.cos(t), ry * np.cos(p) * np.sin(t), rz * np.sin(p)], -1).reshape(-1, 3)
    return M(v, grid_faces(nu, nv, wrap_u=True))


def frames(c):
    """Along a line of points, two directions across it at each, that don't twist."""
    c = np.asarray(c, float)
    d = np.gradient(c, axis=0)
    d /= np.linalg.norm(d, axis=1, keepdims=True) + 1e-9
    n = np.cross(d[0], [0, 1, 0])
    if np.linalg.norm(n) < 1e-3:
        n = np.cross(d[0], [1, 0, 0])
    n /= np.linalg.norm(n)
    out = []
    for k in d:
        n = n - k * np.dot(n, k)
        n /= np.linalg.norm(n) + 1e-9
        out.append((n.copy(), np.cross(k, n)))
    return out


def tube(c, r, ns=14, ry=None, caps=5):
    """A round thing along the points `c`, as thick as `r` (a number or one for each), its ends round."""
    c = np.asarray(c, float)
    n = len(c)
    r = np.full(n, r, float) if np.isscalar(r) else np.asarray(r, float)
    k = 1.0 if ry is None else ry
    fr = frames(c)
    rings = []
    d0 = c[0] - c[1]
    d0 /= np.linalg.norm(d0) + 1e-9
    d1 = c[-1] - c[-2]
    d1 /= np.linalg.norm(d1) + 1e-9
    a = np.linspace(0, TAU, ns, endpoint=False)

    def ring(p, f, rr):
        return p + rr * (np.cos(a)[:, None] * f[0] + k * np.sin(a)[:, None] * f[1])

    for j in range(caps):
        w = (j / caps) * math.pi / 2
        rings.append(ring(c[0] + d0 * r[0] * math.cos(w), fr[0], max(r[0] * math.sin(w), 1e-4)))
    for i in range(n):
        rings.append(ring(c[i], fr[i], r[i]))
    for j in range(caps - 1, -1, -1):
        w = (j / caps) * math.pi / 2
        rings.append(ring(c[-1] + d1 * r[-1] * math.cos(w), fr[-1], max(r[-1] * math.sin(w), 1e-4)))
    v = np.stack(rings).reshape(-1, 3)
    return M(v, grid_faces(len(rings), ns, wrap_v=True, flip=True))


def lathe(profile, ns=48):
    """`profile`: (radius, height) pairs from the bottom up, turned round the z axis."""
    p = np.asarray(profile, float)
    a = np.linspace(0, TAU, ns, endpoint=False)
    v = np.stack([p[:, 0][None] * np.cos(a)[:, None], p[:, 0][None] * np.sin(a)[:, None], np.broadcast_to(p[:, 1], (ns, len(p)))], -1).reshape(-1, 3)
    return M(v, grid_faces(ns, len(p), wrap_u=True))


def rounded(points, r=0.05, n=5):
    """A profile's corners made round."""
    p = [np.asarray(q, float) for q in points]
    out = [p[0]]
    for a, b, c in zip(p, p[1:], p[2:]):
        u, w = a - b, c - b
        lu, lw = np.linalg.norm(u), np.linalg.norm(w)
        k = min(r, lu * 0.49, lw * 0.49)
        s, e = b + u / lu * k, b + w / lw * k
        for i in range(n + 1):
            t = i / n
            out.append((1 - t) ** 2 * s + 2 * t * (1 - t) * b + t * t * e)
    out.append(p[-1])
    return np.array(out)


def bezier(*p, n=16):
    p = np.asarray(p, float)
    t = np.linspace(0, 1, n)[:, None]
    q = [p[i][None] * np.ones_like(t) for i in range(len(p))]
    while len(q) > 1:
        q = [a * (1 - t) + b * t for a, b in zip(q, q[1:])]
    return q[0]


def spline(pts, n=24, closed=False):
    """A smooth line through the points (Catmull-Rom)."""
    p = np.asarray(pts, float)
    m = len(p)
    k = np.linspace(0, m if closed else m - 1, n, endpoint=not closed)
    i = np.floor(k).astype(int)
    if not closed:
        i = np.minimum(i, m - 2)
    t = (k - i)[:, None]
    g = (lambda j: p[j % m]) if closed else (lambda j: p[np.clip(j, 0, m - 1)])
    a, b, c, d = g(i - 1), g(i), g(i + 1), g(i + 2)
    return 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3)


# ---------------------------------------------------------------- fields (a shape as how far every point is from it)
class Field:
    def __init__(s, lo, hi, h):
        s.lo, s.h = np.asarray(lo, F), h
        s.n = np.ceil((np.asarray(hi) - s.lo) / h).astype(int) + 1
        s.ax = [s.lo[i] + h * np.arange(s.n[i], dtype=F) for i in range(3)]
        s.d = np.full(s.n, 9.0, F)

    def box(s, lo, hi):
        a = np.clip(np.floor((np.asarray(lo) - s.lo) / s.h).astype(int), 0, s.n)
        b = np.clip(np.ceil((np.asarray(hi) - s.lo) / s.h).astype(int) + 1, 0, s.n)
        return tuple(slice(i, j) for i, j in zip(a, b))

    def pts(s, bx):
        return (s.ax[0][bx[0]][:, None, None], s.ax[1][bx[1]][None, :, None], s.ax[2][bx[2]][None, None, :])

    def join(s, bx, d, k):
        o = s.d[bx]
        if k <= 0:
            s.d[bx] = np.minimum(o, d)
        else:
            h = np.maximum(k - np.abs(o - d), 0) / k
            s.d[bx] = np.minimum(o, d) - h * h * k * 0.25

    def cut(s, bx, d, k=0.05):
        o, d = s.d[bx], -d
        h = np.maximum(k - np.abs(o - d), 0) / k
        s.d[bx] = np.maximum(o, d) + h * h * k * 0.25

    def merge(s, o, k):
        s.join((slice(None),) * 3, o.d, k)

    def egg(s, c, r, k=0.0):
        """An ellipsoid (near enough)."""
        c, r = np.asarray(c, F), np.asarray(r, F) * np.ones(3, F)
        m = r.max() + k + 3 * s.h
        bx = s.box(c - m, c + m)
        x, y, z = s.pts(bx)
        q = np.sqrt(((x - c[0]) / r[0]) ** 2 + ((y - c[1]) / r[1]) ** 2 + ((z - c[2]) / r[2]) ** 2)
        s.join(bx, (q - 1) * r.min(), k)

    def rope(s, c, r, k=0.0, flat=None):
        """A line of points with a thickness at each."""
        c, r = np.asarray(c, F), np.asarray(r, F)
        m = r.max() + k + 3 * s.h
        bx = s.box(c.min(0) - m, c.max(0) + m)
        x, y, z = s.pts(bx)
        best = None
        for a, b, ra, rb in zip(c, c[1:], r, r[1:]):
            e = b - a
            l2 = float(e @ e) + 1e-9
            h = np.clip(((x - a[0]) * e[0] + (y - a[1]) * e[1] + (z - a[2]) * e[2]) / l2, 0, 1)
            q = np.sqrt((x - a[0] - h * e[0]) ** 2 + (y - a[1] - h * e[1]) ** 2 + (z - a[2] - h * e[2]) ** 2) - (ra + (rb - ra) * h)
            best = q if best is None else np.minimum(best, q)
        s.join(bx, best, k)

    def soften(s, times=2):
        """Takes the ridges out of it."""
        d = np.minimum(s.d, 1.0)
        for _ in range(times):
            for ax in range(3):
                a = np.swapaxes(d, 0, ax)
                b = a.copy()
                b[1:-1] = 0.25 * a[:-2] + 0.5 * a[1:-1] + 0.25 * a[2:]
                d = np.swapaxes(b, 0, ax)
        s.d = np.ascontiguousarray(d)
        return s

    def mesh(s):
        g = vdb.FloatGrid(9.0)
        g.copyFromArray(s.d.astype(F))
        v, t, q = g.convertToPolygons(0.0, 0.0)
        v = np.asarray(v, F) * s.h + s.lo
        return outward(M(v, [np.asarray(q, np.int32).reshape(-1, 4), np.asarray(t, np.int32).reshape(-1, 3)]))

    def front(s):
        """How far back the front of it is at every (x, z)."""
        neg = s.d < 0
        i = np.argmax(neg, axis=1)
        any_ = neg.any(axis=1)
        i0 = np.maximum(i - 1, 0)
        a = np.take_along_axis(s.d, i0[:, None, :], 1)[:, 0]
        b = np.take_along_axis(s.d, i[:, None, :], 1)[:, 0]
        y = s.ax[1][i0] + s.h * a / np.maximum(a - b, 1e-6)
        return Front(s, np.where(any_, y, 0.0))


class Front:
    def __init__(s, f, y):
        s.lo, s.h, s.y = f.lo, f.h, y

    def __call__(s, x, z):
        x, z = np.asarray(x, float), np.asarray(z, float)
        i = np.clip((x - s.lo[0]) / s.h, 0, s.y.shape[0] - 1.001)
        j = np.clip((z - s.lo[2]) / s.h, 0, s.y.shape[1] - 1.001)
        a, b = np.floor(i).astype(int), np.floor(j).astype(int)
        u, v = i - a, j - b
        y = s.y
        return (y[a, b] * (1 - u) * (1 - v) + y[a + 1, b] * u * (1 - v) + y[a, b + 1] * (1 - u) * v + y[a + 1, b + 1] * u * v)


# ---------------------------------------------------------------- what's in the picture
class Stage:
    """Holds Blender's side: an object for each named shape, made or changed as each picture needs it."""

    def __init__(s, size=384, samples=48, frame=3.7, up=0.45, gpu=True, threads=4):
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        s.sc = bpy.context.scene
        s.objs, s.used, s.mats = {}, set(), {}
        s.warp = None
        s.pre = ''
        r = s.sc.render
        r.engine = 'CYCLES'
        r.resolution_x = r.resolution_y = size
        r.resolution_percentage = 100
        r.film_transparent = True
        r.image_settings.file_format = 'PNG'
        r.image_settings.color_mode = 'RGBA'
        r.image_settings.color_depth = '8'
        r.image_settings.compression = 15
        r.use_persistent_data = KEEP
        r.threads_mode, r.threads = 'FIXED', threads
        c = s.sc.cycles
        c.samples = samples
        c.use_adaptive_sampling = False
        c.use_denoising = True
        c.denoiser = 'OPTIX' if gpu else 'OPENIMAGEDENOISE'
        c.denoising_input_passes = 'RGB_ALBEDO_NORMAL'
        c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transmission_bounces = 5, 2, 3, 4
        c.transparent_max_bounces = 40
        c.caustics_reflective = c.caustics_refractive = False
        c.sample_clamp_indirect = 4
        c.seed = 1
        if gpu:
            p = bpy.context.preferences.addons['cycles'].preferences
            p.compute_device_type = 'OPTIX'
            p.get_devices()
            for d in p.devices:
                d.use = d.type == 'OPTIX'
            c.device = 'GPU'
        s.sc.view_settings.view_transform = 'Standard'
        s.sc.view_settings.look = 'None'
        cam = bpy.data.cameras.new('cam')
        cam.sensor_fit = 'HORIZONTAL'
        cam.lens, cam.sensor_width = 100, 36
        s.dist = frame * cam.lens / cam.sensor_width
        s.cam = bpy.data.objects.new('cam', cam)
        s.sc.collection.objects.link(s.cam)
        s.cam.location = (0, -s.dist, up)
        s.cam.rotation_euler = (math.pi / 2, 0, 0)
        s.sc.camera = s.cam
        s.lights()

    def lights(s):
        w = s.sc.world or bpy.data.worlds.new('w')
        s.sc.world = w
        w.use_nodes = True
        bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND')
        bg.inputs[0].default_value = (1.0, 0.72, 0.48, 1)
        bg.inputs[1].default_value = 0.30

        def area(name, at, to, size, power, col):
            l = bpy.data.lights.new(name, 'AREA')
            l.shape, l.size, l.energy, l.color = 'DISK', size, power, col
            o = bpy.data.objects.new(name, l)
            s.sc.collection.objects.link(o)
            o.location = at
            from mathutils import Vector
            o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat('-Z', 'Y').to_euler()
            return o

        s.key = area('key', (-3.2, -5.0, 5.0), (0, 0, 0.4), 2.8, 230, (1.0, 0.95, 0.88))
        s.fill = area('fill', (4.5, -5.0, 0.8), (0, 0, 0.2), 4.5, 90, (1.0, 0.86, 0.75))
        s.fill.visible_glossy = False          # (its round reflection on his cheek looked like a stain)
        s.rim1 = area('rim1', (-4.0, 4.0, 2.5), (0, 0, 0.5), 4.0, 130, (1.0, 0.70, 0.40))
        s.rim2 = area('rim2', (4.0, 4.0, 2.0), (0, 0, 0.5), 4.0, 130, (1.0, 0.50, 0.30))
        s.low = area('low', (0, -3.0, -4.0), (0, 0, 0), 3.0, 60, (1.0, 0.5, 0.25))

    # -- materials
    def mat(s, name, make):
        if name not in s.mats:
            m = bpy.data.materials.new(name)
            m.use_nodes = True
            make(m)
            s.mats[name] = m
        return s.mats[name]

    def plain(s, name, col, rough=0.35, metal=0.0, coat=0.0, emit=0.0, sss=0.0, ecol=None, alpha=1.0, spec=0.5):
        def make(m):
            b = bsdf(m)
            put(b, 'Base Color', (*lin(col), 1))
            put(b, 'Roughness', rough)
            put(b, 'Metallic', metal)
            put(b, 'Coat Weight', coat)
            put(b, 'Coat Roughness', 0.08)
            put(b, 'Specular IOR Level', spec)
            put(b, 'Emission Color', (*lin(ecol or col), 1))
            put(b, 'Emission Strength', emit)
            put(b, 'Subsurface Weight', sss)
            put(b, 'Subsurface Radius', (0.25, 0.1, 0.05))
            put(b, 'Alpha', alpha)
        return s.mat(name, make)

    # -- shapes
    def begin(s):
        s.used = set()

    def put(s, name, m, mat, warp=True, smooth=True, cut=None, hide=False):
        name, cut = s.pre + name, s.pre + cut if cut else cut
        v = m.v
        if warp and s.warp is not None:
            v = s.warp(v)
        o = s.objs.get(name)
        if o is None:
            me = bpy.data.meshes.new(name)
            o = bpy.data.objects.new(name, me)
            s.sc.collection.objects.link(o)
            s.objs[name] = o
        me = o.data
        quads = [f for f in m.f if f.shape[1] == 4]
        tris = [f for f in m.f if f.shape[1] == 3]
        nq, nt = sum(map(len, quads)), sum(map(len, tris))
        sig = (len(v), nq, nt)
        if o.get('sig') != list(sig) or nt + nq == 0 or o.get('dyn'):
            me.clear_geometry()
            me.vertices.add(len(v))
            loops = np.concatenate([f.ravel() for f in quads + tris]) if quads or tris else np.zeros(0, np.int32)
            me.loops.add(len(loops))
            me.polygons.add(nq + nt)
            start = np.concatenate([np.arange(nq) * 4, nq * 4 + np.arange(nt) * 3])
            me.loops.foreach_set('vertex_index', loops)
            me.polygons.foreach_set('loop_start', start)
            o['sig'] = list(sig)
            fresh = True
        else:
            fresh = False
        me.vertices.foreach_set('co', np.asarray(v, F).ravel())
        for k, a in m.att.items():
            a = np.asarray(a, F)
            kind, field = ('FLOAT', 'value') if a.ndim == 1 else ('FLOAT_VECTOR', 'vector') if a.shape[1] == 3 else ('FLOAT_COLOR', 'color')
            at = me.attributes.get(k) or me.attributes.new(k, kind, 'POINT')
            at.data.foreach_set(field, a.ravel())
        if fresh:
            me.update(calc_edges=True)
            me.polygons.foreach_set('use_smooth', np.full(nq + nt, smooth))
        me.update()
        mats = mat if isinstance(mat, (list, tuple)) else [mat]
        while len(me.materials) < len(mats):
            me.materials.append(None)
        for i, x in enumerate(mats):
            me.materials[i] = x
        for mod in list(o.modifiers):
            o.modifiers.remove(mod)
        if cut:
            b = o.modifiers.new('cut', 'BOOLEAN')
            b.operation, b.solver, b.object = 'DIFFERENCE', 'EXACT', s.objs[cut]
            b.material_mode = 'TRANSFER'
        o.hide_render = hide
        s.used.add(name)
        return o

    def end(s, path):
        for n, o in s.objs.items():
            if n not in s.used:
                o.hide_render = True
        s.sc.render.filepath = path
        bpy.ops.render.render(write_still=True)


def lin(c):
    """'#rrggbb' as Blender counts colours."""
    if isinstance(c, str):
        c = [int(c[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def bsdf(m):
    return next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')


def put(b, name, v):
    if name in b.inputs:
        b.inputs[name].default_value = v
    else:
        print('no input', name)
