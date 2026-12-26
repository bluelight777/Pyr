"""The Bomb Pot's prize wheel (0.16.32), seen straight on, on nothing, in four pictures: its rim (which stands still, lit from the upper left), its
disk (which turns, so its light is the same all round), the bomb in the middle of it, and the pointer at the top.
blender --background --factory-startup -t 4 --python prizewheel.py -- <out folder> [quick] [disk|rim|hub|pointer ...]
In units of the rim's outer edge: the disk goes to 0.845, its slices from 0.215 to 0.785 and their numbers' middles at NUMBER, the pegs at PEG, the
bulbs at BULB (the first at the top, clockwise). Slice i goes from i/16 of the way round to (i + 1)/16, clockwise from the top, as the app has it."""
import bpy, bmesh, math, sys, os
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index('--') + 1:]
OUT, QUICK = argv[0], 'quick' in argv
ONLY = [a for a in argv[1:] if a in ('disk', 'rim', 'hub', 'pointer', 'gloss')] or ['disk', 'rim', 'hub', 'pointer', 'gloss']
FONT = os.environ.get('WHEEL_FONT') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'crates', 'app', 'assets', 'fonts', 'display', 'Anton-Regular.ttf')
WHEEL = [3, 5, 3, 8, 3, 15, 3, 5, 3, 40, 3, 8, 3, 150, 5, 1000]  # (`bomb::WHEEL`)
# Each one's enamel: the app's `seg_color`, as deep as it can be with light on it.
ENAMEL = {3: (0x24, 0x4c, 0xd0), 5: (0x00, 0xa6, 0xc4), 8: (0x10, 0xb4, 0x56), 15: (0x9a, 0x34, 0xe6), 40: (0xff, 0x7c, 0x10), 150: (0xf0, 0x10, 0x34), 1000: (0xff, 0xcc, 0x3a)}
NUMBER, PEG, BULB = 0.640, 0.815, 0.912
N = len(WHEEL)
SEG = N * 24
PX = 640 if QUICK else 1536

def lin(h):
    return tuple(((c / 255) / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4) for c in h)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'
sc.cycles.samples = 40 if QUICK else 160
sc.cycles.use_denoising = True
sc.render.film_transparent = True
sc.view_settings.view_transform = 'Standard'
sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
w = bpy.data.worlds.new('w'); sc.world = w
if w.node_tree is None: w.use_nodes = True
nt = w.node_tree; bg = next(n for n in nt.nodes if n.type == 'BACKGROUND')
tc = nt.nodes.new('ShaderNodeTexCoord'); sep = nt.nodes.new('ShaderNodeSeparateXYZ'); ramp = nt.nodes.new('ShaderNodeValToRGB')
nt.links.new(tc.outputs['Generated'], sep.inputs[0]); nt.links.new(sep.outputs['Z'], ramp.inputs[0]); nt.links.new(ramp.outputs[0], bg.inputs[0])
e = ramp.color_ramp.elements
e[0].position = 0.45; e[0].color = (0.05, 0.035, 0.025, 1)
# (Dark straight ahead, or everything flat would shine it back at whoever's looking.)
e[1].position = 0.97; e[1].color = (0.08, 0.07, 0.06, 1)
m_ = ramp.color_ramp.elements.new(0.78); m_.color = (0.52, 0.47, 0.40, 1)
bg.inputs[1].default_value = 0.8

def lamp(at, size, power, colour, to=(0, 0, 0)):
    d = bpy.data.lights.new('l', 'AREA'); d.shape = 'DISK'; d.size = size; d.energy = power; d.color = colour
    o = bpy.data.objects.new('l', d); o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)
    return o
# (The same from all round, for what turns; and one of its own from the upper left, for what doesn't.)
over = [lamp((4.0 * math.cos(k / 32 * math.tau), 4.0 * math.sin(k / 32 * math.tau), 3.6), 1.0, 13, (1.0, 0.95, 0.88)) for k in range(32)]
key = lamp((-3.2, 3.4, 3.8), 1.4, 300, (1.0, 0.92, 0.80))
rimlight = lamp((3.6, -3.0, 2.2), 1.6, 60, (1.0, 0.55, 0.25))
# (A window for the bomb to shine with.)
soft = lamp((-1.5, 1.7, 1.5), 1.5, 26, (0.92, 0.95, 1.0))
cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'
co = bpy.data.objects.new('c', cam); co.location = (0, 0, 8); sc.collection.objects.link(co); sc.camera = co

def principled(m):
    if m.node_tree is None: m.use_nodes = True
    return next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
def material(name, rgb, rough=0.3, metal=0.0, coat=0.6):
    m = bpy.data.materials.new(name); b = principled(m)
    b.inputs['Base Color'].default_value = (*lin(rgb), 1); b.inputs['Roughness'].default_value = rough; b.inputs['Metallic'].default_value = metal
    b.inputs['Coat Weight'].default_value = coat; b.inputs['Coat Roughness'].default_value = 0.06
    return m
def enamel(name, rgb, waves, beat):
    """Glass over engraved silver: its colour deep by the middle and bright by the rim, and lines cut under it that the light catches."""
    m = material(name, rgb, 0.27, 0.72, 1.0); n = m.node_tree; b = principled(m)
    tc = n.nodes.new('ShaderNodeTexCoord'); sx = n.nodes.new('ShaderNodeSeparateXYZ'); n.links.new(tc.outputs['Object'], sx.inputs[0])
    at = n.nodes.new('ShaderNodeMath'); at.operation = 'ARCTAN2'; n.links.new(sx.outputs['X'], at.inputs[0]); n.links.new(sx.outputs['Y'], at.inputs[1])
    ln = n.nodes.new('ShaderNodeVectorMath'); ln.operation = 'LENGTH'; n.links.new(tc.outputs['Object'], ln.inputs[0])
    def op(kind, a, k):
        x = n.nodes.new('ShaderNodeMath'); x.operation = kind
        for i, v in enumerate((a, k)):
            if v is None: continue
            if isinstance(v, (int, float)): x.inputs[i].default_value = v
            else: n.links.new(v, x.inputs[i])
        return x.outputs[0]
    # (Rays that sway with how far out they are, and rings across them: a watch's dial.)
    sway = op('MULTIPLY', op('SINE', op('MULTIPLY', ln.outputs['Value'], beat), None), 0.030)
    rays = op('SINE', op('MULTIPLY', op('ADD', at.outputs[0], sway), waves), None)
    bump = n.nodes.new('ShaderNodeBump'); bump.inputs['Strength'].default_value = 0.42; bump.inputs['Distance'].default_value = 0.004
    n.links.new(rays, bump.inputs['Height']); n.links.new(bump.outputs[0], b.inputs['Normal'])
    rp = n.nodes.new('ShaderNodeValToRGB'); n.links.new(ln.outputs['Value'], rp.inputs[0])
    el = rp.color_ramp.elements; c = lin(rgb)
    el[0].position = 0.20; el[0].color = (*(x * 0.16 for x in c), 1); el[1].position = 0.78; el[1].color = (*(min(1.0, x * 1.18) for x in c), 1)
    mid = rp.color_ramp.elements.new(0.50); mid.color = (*(x * 0.66 for x in c), 1)
    n.links.new(rp.outputs[0], b.inputs['Base Color'])
    return m

sunburst = enamel('sunburst', (0xff, 0x8a, 0x18), 48, 0.0)
brass = material('brass', (0xf4, 0xbd, 0x54), 0.20, 1.0, 0.0)
bright = material('bright', (0xff, 0xdc, 0x92), 0.16, 1.0, 0.0)
lacquer = material('lacquer', (0x74, 0x10, 0x0c), 0.28, 0.0, 1.0)
ink = material('ink', (0x0c, 0x07, 0x06), 0.4, 0.0, 0.6)
white = material('white', (0xff, 0xfb, 0xf0), 0.30, 0.0, 0.5)
iron = material('iron', (0x16, 0x17, 0x1f), 0.20, 0.35, 1.0)
rope = material('rope', (0xc9, 0x9a, 0x5a), 0.8, 0.0, 0.0)
glass = material('glass', (0xff, 0xe0, 0xa4), 0.12, 0.0, 1.0)
ruby = material('ruby', (0xe0, 0x10, 0x28), 0.10, 0.35, 1.0)

def lathe(name, profile, mat, seg=SEG):
    vs, fs = [], []
    for r, z in profile:
        for i in range(seg):
            a = math.tau / 4 - i / seg * math.tau
            vs.append((r * math.cos(a), r * math.sin(a), z))
    for j in range(len(profile) - 1):
        for i in range(seg):
            k = (i + 1) % seg
            fs.append((j * seg + i, j * seg + k, (j + 1) * seg + k, (j + 1) * seg + i))
    return mesh(name, vs, fs, mat)
def mesh(name, vs, fs, mat, sharp=28):
    me = bpy.data.meshes.new(name); me.from_pydata(vs, [], fs); me.update(); me.materials.append(mat)
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    # (Up is out: seen from above.)
    if sum(f.normal.z * f.calc_area() for f in bm.faces) < 0: bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
    bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(sharp))
    o = bpy.data.objects.new(name, me); sc.collection.objects.link(o); return o
def solid(name, make, mat, at=(0, 0, 0), sharp=30):
    me = bpy.data.meshes.new(name); bm = bmesh.new(); make(bm); bm.to_mesh(me); bm.free(); me.materials.append(mat)
    for p in me.polygons: p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(sharp))
    o = bpy.data.objects.new(name, me); o.location = at; sc.collection.objects.link(o); return o
ball = lambda r: (lambda bm: bmesh.ops.create_uvsphere(bm, u_segments=48, v_segments=24, radius=r))
def tube(name, pts, radii, mat, around=20):
    """A tube through `pts`, `radii` thick at each, its ends round."""
    vs, fs = [], []; up = Vector((0, 0, 1)); n = len(pts)
    for i, (p, r) in enumerate(zip(pts, radii)):
        d = (Vector(pts[min(i + 1, n - 1)]) - Vector(pts[max(i - 1, 0)])).normalized(); s = d.cross(up).normalized(); u = s.cross(d)
        for k in range(around):
            a = k / around * math.tau; vs.append(tuple(Vector(p) + (s * math.cos(a) + u * math.sin(a)) * r))
    for i in range(n - 1):
        for k in range(around): fs.append((i * around + k, i * around + (k + 1) % around, (i + 1) * around + (k + 1) % around, (i + 1) * around + k))
    fs.append(tuple(range(around))); fs.append(tuple(range((n - 1) * around, n * around)))
    return mesh(name, vs, fs, mat, 50)

# (Out at the angle `turn`, clockwise from the top, 0 to 1.)
def out(turn, r, z=0.0):
    a = math.tau / 4 - turn * math.tau
    return Vector((r * math.cos(a), r * math.sin(a), z))
def facing(turn): return -turn * math.tau

# ---- The disk.
disk = []
STEPS = 24
enamels = {m: enamel(f'enamel{m}', c, 64 if m != 1000 else 96, 34 if m < 40 else 58) for m, c in ENAMEL.items()}
R0, R1 = 0.205, 0.790
for i, m in enumerate(WHEEL):
    vs, fs = [], []; rows = 16
    for j in range(rows + 1):
        r = R0 + (R1 - R0) * j / rows; z = 0.030 * ((r - 0.5) / 0.3) ** 2  # (a shallow dish: the light rolls over it)
        for k in range(STEPS + 1): vs.append(tuple(out((i + k / STEPS) / N, r, z)))
    for j in range(rows):
        for k in range(STEPS):
            a = j * (STEPS + 1) + k; fs.append((a, a + 1, a + STEPS + 2, a + STEPS + 1))
    disk.append(mesh('slice', vs, fs, enamels[m]))
    # The rib before it, its two sides sloping.
    prof = [(-0.0062, 0.0), (-0.0028, 0.017), (0.0028, 0.017), (0.0062, 0.0)]; d = out(i / N, 1.0); s = Vector((d.y, -d.x, 0)); vs, fs = [], []
    for r in (R0, 0.5, R1):
        for x, z in prof: vs.append(tuple(d * r + s * x + Vector((0, 0, z + 0.030 * ((r - 0.5) / 0.3) ** 2))))
    for j in range(2):
        for k in range(3): a = j * 4 + k; fs.append((a, a + 1, a + 5, a + 4))
    disk.append(mesh('rib', vs, fs, bright, 20))
    # Its peg, out on the band.
    disk.append(solid('peg', ball(0.0200), bright, out(i / N, PEG, 0.070)))
    # Its number, standing on its slice and upright as it comes to the top.
    c = bpy.data.curves.new('n', 'FONT'); c.body = f'{m}\u00d7'; c.font = bpy.data.fonts.load(FONT, check_existing=True); c.align_x = 'CENTER'; c.align_y = 'CENTER'
    c.extrude = 0.10; c.bevel_depth = 0.010; c.bevel_resolution = 2; c.resolution_u = 24
    mid = (i + 0.5) / N
    size = {1000: 0.090, 150: 0.112}.get(m, 0.150 if m < 10 else 0.138)
    for layer, (mat, grow, z) in enumerate(((ink, 0.024, 0.020), (white, -0.012, 0.036))):
        cc = c.copy(); cc.offset = grow; cc.materials.clear(); cc.materials.append(mat)
        t = bpy.data.objects.new('n', cc); sc.collection.objects.link(t); bpy.context.view_layer.update()
        if layer == 0:
            t0 = bpy.data.objects.new('m', c); sc.collection.objects.link(t0); bpy.context.view_layer.update()
            ys = [v[1] for v in t0.bound_box]; xs = [v[0] for v in t0.bound_box]; k = size / (max(ys) - min(ys)); cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
            bpy.data.objects.remove(t0)
        t.scale = (k, k, k * 0.35); t.rotation_euler = (0, 0, facing(mid))
        t.location = out(mid, NUMBER, z) - Matrix.Rotation(facing(mid), 3, 'Z') @ Vector((cx * k, cy * k, 0))
        disk.append(t)
    # A stone under the ones worth waiting for, in gold; a stud under the rest.
    at = out(mid, 0.435, 0.012)
    if m >= 15:
        rr = {15: 0.034, 40: 0.037, 150: 0.040, 1000: 0.046}[m]
        disk.append(solid('bezel', lambda bm, rr=rr: bmesh.ops.create_cone(bm, cap_ends=True, segments=48, radius1=rr * 1.28, radius2=rr * 1.10, depth=0.022), bright, at + Vector((0, 0, 0.008))))
        def cut(bm, rr=rr):
            # A brilliant from above: its table, eight kites and the girdle.
            z0, z1 = 0.0, rr * 0.55; tab = [bm.verts.new((rr * 0.52 * math.cos(a), rr * 0.52 * math.sin(a), z1)) for a in (k / 8 * math.tau for k in range(8))]
            mid_ = [bm.verts.new((rr * 0.80 * math.cos(a), rr * 0.80 * math.sin(a), z1 * 0.62)) for a in ((k + 0.5) / 8 * math.tau for k in range(8))]
            gir = [bm.verts.new((rr * math.cos(a), rr * math.sin(a), z0)) for a in (k / 16 * math.tau for k in range(16))]
            bm.faces.new(tab)
            for k in range(8):
                bm.faces.new((tab[k], mid_[k], tab[(k + 1) % 8])); bm.faces.new((tab[k], mid_[k - 1], gir[k * 2], mid_[k]))
                bm.faces.new((mid_[k], gir[k * 2], gir[k * 2 + 1])); bm.faces.new((mid_[k], gir[k * 2 + 1], gir[(k * 2 + 2) % 16]))
        stone = material(f'stone{m}', {15: (0xc8, 0x8a, 0xff), 40: (0xff, 0xc0, 0x60), 150: (0xff, 0x6a, 0x7c), 1000: (0xf4, 0xfb, 0xff)}[m], 0.05, 0.55, 1.0)
        sb = principled(stone); sb.inputs['Emission Color'].default_value = sb.inputs['Base Color'].default_value; sb.inputs['Emission Strength'].default_value = 0.05
        g = solid('stone', cut, stone, at + Vector((0, 0, 0.020)), 5); g.rotation_euler = (0, 0, facing(mid)); disk.append(g)
        for p in g.data.polygons: p.use_smooth = False
    else:
        disk.append(solid('stud', ball(0.012), bright, at))
disk.append(lathe('band', [(0.782, 0.026), (0.786, 0.044), (0.793, 0.058), (0.803, 0.068), (0.815, 0.071), (0.827, 0.068), (0.837, 0.058), (0.844, 0.044), (0.846, 0.026), (0.846, -0.02)], brass))
disk.append(lathe('collar', [(0.196, 0.030), (0.200, 0.052), (0.212, 0.056), (0.220, 0.050), (0.224, 0.024)], brass))
floor_ = lathe('floor', [(0.0005, -0.03), (0.845, -0.03)], ink); disk.append(floor_)

# ---- The rim, its bulbs' cups in it.
BULBS = 32
rim = [lathe('lip', [(0.848, -0.02), (0.848, 0.076), (0.851, 0.088), (0.857, 0.096), (0.864, 0.096), (0.870, 0.088), (0.873, 0.070)], brass),
       lathe('lacquer', [(0.870, 0.070), (0.880, 0.080), (0.912, 0.088), (0.944, 0.080), (0.954, 0.070)], lacquer),
       lathe('edge', [(0.950, 0.068), (0.952, 0.084), (0.957, 0.096), (0.965, 0.104), (0.975, 0.106), (0.985, 0.102), (0.993, 0.092), (0.998, 0.076), (1.000, 0.054), (1.000, -0.02)], brass)]
def ring(bm, r, thick):
    n, m = 40, 14; vs = [[bm.verts.new(((r + thick * math.cos(b)) * math.cos(a), (r + thick * math.cos(b)) * math.sin(a), thick * math.sin(b))) for b in (j / m * math.tau for j in range(m))] for a in (i / n * math.tau for i in range(n))]
    for i in range(n):
        for j in range(m): bm.faces.new((vs[i][j], vs[(i + 1) % n][j], vs[(i + 1) % n][(j + 1) % m], vs[i][(j + 1) % m]))
for b in range(BULBS):
    at = out(b / BULBS, BULB, 0.088)
    rim.append(solid('cup', lambda bm: ring(bm, 0.0185, 0.0055), bright, at)); rim.append(solid('bulb', ball(0.0165), glass, at + Vector((0, 0, 0.004))))

# ---- The bomb in the middle, in its collar.
hub = [lathe('boss', [(0.0005, 0.060), (0.150, 0.060), (0.182, 0.074), (0.192, 0.094), (0.204, 0.098), (0.212, 0.088), (0.216, 0.060), (0.216, 0.0)], brass),
       lathe('well', [(0.0005, 0.066), (0.060, 0.066), (0.140, 0.070), (0.184, 0.084)], sunburst)]
c0 = Vector((-0.016, -0.022, 0.20))
hub.append(solid('ball', ball(0.128), iron, c0, 60))
d = Vector((0.62, 0.66, 0.36)).normalized(); neck = c0 + d * 0.116
cap = solid('cap', lambda bm: bmesh.ops.create_cone(bm, cap_ends=True, segments=48, radius1=0.036, radius2=0.034, depth=0.040), brass, neck + d * 0.012); cap.rotation_euler = d.to_track_quat('Z', 'Y').to_euler(); hub.append(cap)
P = [neck + d * 0.030, neck + d * 0.052 + Vector((0.004, 0.010, 0)), neck + d * 0.066 + Vector((0.024, 0.014, 0.0)), neck + d * 0.066 + Vector((0.050, 0.004, 0.0))]
def bez(t): u = 1 - t; return P[0] * u ** 3 + P[1] * (3 * u * u * t) + P[2] * (3 * u * t * t) + P[3] * t ** 3
fuse = [bez(k / 40) for k in range(41)]
hub.append(tube('fuse', [tuple(p) for p in fuse], [0.0092 + 0.0016 * math.sin(k * 2.1) for k in range(41)], rope))
print('FUSE', tuple(round(x, 4) for x in fuse[-1]))

# ---- The pointer: gold, a ruby in it, its pivot where the picture's middle is across and 0.18 down.
def blade(bm):
    side = [(0.000, -0.262), (0.012, -0.232), (0.036, -0.160), (0.062, -0.086), (0.082, -0.022), (0.086, 0.016), (0.076, 0.048), (0.050, 0.070), (0.020, 0.080), (0.0, 0.082)]
    line = side + [(-x, y) for x, y in side[-2:0:-1]]; n = len(line)
    low = [bm.verts.new((x, y, 0.0)) for x, y in line]; high = [bm.verts.new((x * 0.86, y * 0.95 - 0.004, 0.022)) for x, y in line]
    tip, top = bm.verts.new((0, -0.236, 0.030)), bm.verts.new((0, 0.040, 0.066))
    for i in range(n):
        k = (i + 1) % n
        bm.faces.new((low[i], low[k], high[k], high[i]))
        near = lambda j: tip if line[j][1] < -0.19 else top
        a_, b_ = near(i), near(k)
        if a_ is b_: bm.faces.new((high[i], high[k], a_))
        else: bm.faces.new((high[i], high[k], b_, a_))
    bm.faces.new(low[::-1])
pointer = [solid('blade', blade, brass, (0, 0, 0), 24)]
pointer.append(solid('set', lambda bm: ring(bm, 0.036, 0.0085), bright, (0, 0.010, 0.058)))
g = solid('gem', ball(0.035), ruby, (0, 0.010, 0.050), 60); g.scale = (1, 1, 0.6); pointer.append(g)

# ---- The light on the glass, that stays where it is as the disk turns under it.
dome = lathe('dome', [(0.0005, 0.10), (0.30, 0.088), (0.55, 0.062), (0.72, 0.034), (0.785, 0.018)], ink)
principled(ink)
gloss = bpy.data.materials.new('gloss'); b = principled(gloss)
b.inputs['Base Color'].default_value = (0, 0, 0, 1); b.inputs['Roughness'].default_value = 0.16; b.inputs['Metallic'].default_value = 0.0
dome.data.materials.clear(); dome.data.materials.append(gloss)

everything = disk + rim + hub + pointer + [dome]
def shoot(name, show, wide, tall=None, at=(0, 0), px=PX, still=True, unseen=(), above=0.10, round_=5):
    """Only `show`, `wide` across, its middle at `at`; `still`: lit from the upper left. (`unseen` are there for their shadows alone.)"""
    for o in everything: o.hide_render = o not in show and o not in unseen; o.visible_camera = o not in unseen
    key.hide_render = rimlight.hide_render = not still
    for o in over: o.data.energy = round_ if still else 19
    soft.hide_render = name != 'hub.png'
    e[-1].color = (above, above * 0.88, above * 0.76, 1)
    tall = tall or wide
    cam.ortho_scale = max(wide, tall); co.location = (at[0], at[1], 8)
    sc.render.resolution_x = int(round(px * wide / max(wide, tall))); sc.render.resolution_y = int(round(px * tall / max(wide, tall)))
    sc.render.filepath = os.path.join(OUT, name); bpy.ops.render.render(write_still=True)
if 'disk' in ONLY: shoot('disk.png', disk, 2 * 0.86, still=False)
if 'rim' in ONLY: shoot('rim.png', rim, 2 * 1.02, above=0.26)
if 'hub' in ONLY: shoot('hub.png', hub, 2 * 0.24, px=PX // 3, above=0.16, round_=0.6)
if 'pointer' in ONLY: shoot('pointer.png', pointer, 0.24, 0.40, at=(0, -0.090), px=PX // 3, above=0.26)
if 'gloss' in ONLY:
    sc.render.film_transparent = False; was = bg.inputs[1].default_value; bg.inputs[1].default_value = 0.0
    shoot('gloss.png', [dome], 2 * 0.86); bg.inputs[1].default_value = was; sc.render.film_transparent = True
print('PRIZE WHEEL DONE')
