"""The roulette wheel (0.16.29), seen from straight above, on nothing: its bowl (which stands still, lit from the upper left) and its rotor (which
turns, so its light is the same all round), the 37 pockets in the wheel's own order.
blender --background --factory-startup -t 6 --python wheel.py -- <out folder> [quick]
In units of the wheel's half: the numbers from 0.69 to 0.80, the pockets 0.56 to 0.69 (the ball lies at 0.62), the diamonds at 0.84, the ball's
track at 0.905. As the app has it, pocket i goes from i/37 of the way round to (i + 1)/37, clockwise from the right."""
import bpy, math, sys, os
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index('--') + 1:]
OUT, QUICK = argv[0], 'quick' in argv
FONT = os.environ.get('WHEEL_FONT') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'crates', 'app', 'assets', 'fonts', 'display', 'Anton-Regular.ttf')
WHEEL = [0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18, 29, 7, 28, 12, 35, 3, 26]
RED = {1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36}
N = 37
SEG = N * 8

def lin(h):
    return tuple(((c / 255) / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4) for c in h)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'
sc.cycles.samples = 48 if QUICK else 160
sc.cycles.use_denoising = True
sc.render.film_transparent = True
sc.render.resolution_x = sc.render.resolution_y = 600 if QUICK else 1280
sc.view_settings.view_transform = 'Standard'
sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
w = bpy.data.worlds.new('w'); sc.world = w
if w.node_tree is None: w.use_nodes = True
nt = w.node_tree; bg = next(n for n in nt.nodes if n.type == 'BACKGROUND')
tc = nt.nodes.new('ShaderNodeTexCoord'); sep = nt.nodes.new('ShaderNodeSeparateXYZ'); ramp = nt.nodes.new('ShaderNodeValToRGB')
nt.links.new(tc.outputs['Generated'], sep.inputs[0]); nt.links.new(sep.outputs['Z'], ramp.inputs[0]); nt.links.new(ramp.outputs[0], bg.inputs[0])
e = ramp.color_ramp.elements
e[0].position = 0.45; e[0].color = (0.05, 0.035, 0.025, 1)
# (Dark straight above, or everything flat would shine it back at whoever's looking down.)
e[1].position = 0.97; e[1].color = (0.10, 0.09, 0.08, 1)
m_ = ramp.color_ramp.elements.new(0.78); m_.color = (0.50, 0.46, 0.40, 1)
bg.inputs[1].default_value = 0.85
def lamp(at, size, power, colour):
    d = bpy.data.lights.new('l', 'AREA'); d.shape = 'DISK'; d.size = size; d.energy = power; d.color = colour
    o = bpy.data.objects.new('l', d); o.location = at
    o.rotation_euler = (Vector((0, 0, 0)) - Vector(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)
    return o
over = [lamp((4.2 * math.cos(k / 36 * math.tau), 4.2 * math.sin(k / 36 * math.tau), 3.4), 1.0, 11, (1.0, 0.95, 0.88)) for k in range(36)]
key = lamp((-3.4, 3.2, 3.6), 1.3, 260, (1.0, 0.92, 0.80))
cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; cam.ortho_scale = 2.04
co = bpy.data.objects.new('c', cam); co.location = (0, 0, 8); sc.collection.objects.link(co); sc.camera = co

def material(name, rgb, rough=0.3, metal=0.0, coat=0.6):
    m = bpy.data.materials.new(name)
    if m.node_tree is None: m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    b.inputs['Base Color'].default_value = (*lin(rgb), 1); b.inputs['Roughness'].default_value = rough; b.inputs['Metallic'].default_value = metal
    b.inputs['Coat Weight'].default_value = coat; b.inputs['Coat Roughness'].default_value = 0.08
    return m
def wood(name, dark, light, scale=1.0):
    """Polished wood, its grain going round the wheel."""
    m = material(name, light, 0.34, 0.0, 0.8); n = m.node_tree
    b = next(x for x in n.nodes if x.type == 'BSDF_PRINCIPLED')
    tc = n.nodes.new('ShaderNodeTexCoord'); g = n.nodes.new('ShaderNodeTexGradient'); g.gradient_type = 'RADIAL'
    ln = n.nodes.new('ShaderNodeVectorMath'); ln.operation = 'LENGTH'
    cb = n.nodes.new('ShaderNodeCombineXYZ'); no = n.nodes.new('ShaderNodeTexNoise'); rp = n.nodes.new('ShaderNodeValToRGB')
    n.links.new(tc.outputs['Object'], g.inputs[0]); n.links.new(tc.outputs['Object'], ln.inputs[0])
    mu = n.nodes.new('ShaderNodeMath'); mu.operation = 'MULTIPLY'; mu.inputs[1].default_value = 5.0
    mr = n.nodes.new('ShaderNodeMath'); mr.operation = 'MULTIPLY'; mr.inputs[1].default_value = 95.0 * scale
    n.links.new(g.outputs[1], mu.inputs[0]); n.links.new(ln.outputs['Value'], mr.inputs[0])
    n.links.new(mu.outputs[0], cb.inputs[0]); n.links.new(mr.outputs[0], cb.inputs[1])
    no.inputs['Scale'].default_value = 1.0; no.inputs['Detail'].default_value = 6.0; no.inputs['Roughness'].default_value = 0.62
    n.links.new(cb.outputs[0], no.inputs['Vector']); n.links.new(no.outputs[0], rp.inputs[0])
    el = rp.color_ramp.elements; el[0].position = 0.32; el[0].color = (*lin(dark), 1); el[1].position = 0.70; el[1].color = (*lin(light), 1)
    n.links.new(rp.outputs[0], b.inputs['Base Color'])
    return m

brass = material('brass', (0xf2, 0xbe, 0x58), 0.22, 1.0, 0.0)
steel = material('fret', (0xf6, 0xd9, 0x9a), 0.25, 1.0, 0.0)
red, black, green = material('red', (0xb4, 0x14, 0x24), 0.30), material('black', (0x12, 0x11, 0x15), 0.30), material('green', (0x0c, 0x86, 0x40), 0.30)
red2, black2, green2 = material('red2', (0x8c, 0x0e, 0x1a), 0.45, 0, .2), material('black2', (0x0b, 0x0a, 0x0d), 0.45, 0, .2), material('green2', (0x08, 0x66, 0x30), 0.45, 0, .2)
mahogany, walnut, dark = wood('mahogany', (0x3a, 0x12, 0x08), (0x8e, 0x3e, 0x1c)), wood('walnut', (0x2c, 0x14, 0x08), (0x7a, 0x42, 0x1e), 0.8), wood('track', (0x1c, 0x0c, 0x06), (0x4c, 0x24, 0x12))
white = material('white', (0xff, 0xfd, 0xf6), 0.5, 0.0, 0.0)

def lathe(name, profile, mats, which, seg=SEG):
    vs, fs, ms = [], [], []
    for r, z in profile:
        for i in range(seg):
            a = -i / seg * math.tau
            vs.append((r * math.cos(a), r * math.sin(a), z))
    for j in range(len(profile) - 1):
        for i in range(seg):
            k = (i + 1) % seg
            fs.append((j * seg + i, j * seg + k, (j + 1) * seg + k, (j + 1) * seg + i))
            ms.append(which((profile[j][0] + profile[j + 1][0]) / 2, (i + 0.5) / seg))
    me = bpy.data.meshes.new(name); me.from_pydata(vs, [], fs); me.update()
    for m in mats: me.materials.append(m)
    for p, m in zip(me.polygons, ms): p.material_index = m; p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(28))
    o = bpy.data.objects.new(name, me); sc.collection.objects.link(o)
    import bmesh
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    # (Up is out: seen from above.)
    if sum(f.normal.z * f.calc_area() for f in bm.faces) < 0: bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
    bm.to_mesh(me); bm.free()
    return o

def box(name, size, at, turn, mat, bevel=0.0):
    me = bpy.data.meshes.new(name); import bmesh
    bm = bmesh.new(); bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts: v.co = Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
    if bevel: bmesh.ops.bevel(bm, geom=bm.edges[:] + bm.verts[:], offset=bevel, segments=2, affect='EDGES')
    bm.to_mesh(me); bm.free(); me.materials.append(mat)
    o = bpy.data.objects.new(name, me); o.location = at; o.rotation_euler = (0, 0, turn); sc.collection.objects.link(o); return o

# ---- The rotor.
rotor = []
colour_of = lambda n: 2 if n == 0 else (0 if n in RED else 1)
band = lathe('numbers', [(0.690, 0.030), (0.700, 0.036), (0.790, 0.062), (0.796, 0.062)], [red, black, green], lambda r, u: colour_of(WHEEL[int(u * N) % N]))
floor_ = lathe('pockets', [(0.562, 0.028), (0.572, -0.050), (0.676, -0.050), (0.690, 0.030)], [red2, black2, green2], lambda r, u: colour_of(WHEEL[int(u * N) % N]))
edge = lathe('edge', [(0.788, 0.060), (0.790, 0.070), (0.798, 0.072), (0.803, 0.060), (0.803, 0.0)], [brass], lambda r, u: 0)
ring = lathe('ring', [(0.540, 0.030), (0.544, 0.044), (0.560, 0.044), (0.564, 0.028)], [brass], lambda r, u: 0)
cone = lathe('cone', [(0.100, 0.190), (0.200, 0.140), (0.340, 0.086), (0.460, 0.050), (0.540, 0.032)], [walnut], lambda r, u: 0)
inlay = lathe('inlay', [(0.345, 0.0862), (0.348, 0.092), (0.360, 0.088), (0.363, 0.0805)], [brass], lambda r, u: 0)
rotor += [band, floor_, edge, ring, cone, inlay]
for i in range(N):
    a = -i / N * math.tau
    rotor.append(box('fret', (0.126, 0.0075, 0.060), (0.626 * math.cos(a), 0.626 * math.sin(a), 0.006), a, steel, 0.0022))
    o = box('line', (0.098, 0.0030, 0.004), (0.743 * math.cos(a), 0.743 * math.sin(a), 0.0500), a, brass); o.rotation_euler = (Matrix.Rotation(a, 3, 'Z') @ Matrix.Rotation(-math.atan2(0.026, 0.090), 3, 'Y')).to_euler(); rotor.append(o)
    m = -(i + 0.5) / N * math.tau
    c = bpy.data.curves.new('n', 'FONT'); c.body = str(WHEEL[i]); c.font = bpy.data.fonts.load(FONT, check_existing=True); c.align_x = 'CENTER'; c.align_y = 'CENTER'; c.extrude = 0.002
    c.materials.append(white); t = bpy.data.objects.new('n', c); sc.collection.objects.link(t); bpy.context.view_layer.update()
    ys = [v[1] for v in t.bound_box]; k = 0.058 / (max(ys) - min(ys))
    t.scale = (k, k, 1); t.location = (0.742 * math.cos(m), 0.742 * math.sin(m), 0.0545)
    t.rotation_euler = (Matrix.Rotation(m, 3, 'Z') @ Matrix.Rotation(-math.atan2(0.026, 0.090), 3, 'Y') @ Matrix.Rotation(-math.pi / 2, 3, 'Z')).to_euler()
    mid = (max(ys) + min(ys)) / 2 * k; t.location += Vector((-math.cos(m), -math.sin(m), 0)) * mid
    rotor.append(t)
# The turret: a brass spindle with four arms.
rotor.append(lathe('turret', [(0.0005, 0.300), (0.030, 0.294), (0.046, 0.270), (0.046, 0.246), (0.066, 0.236), (0.090, 0.212), (0.104, 0.190), (0.104, 0.170)], [brass], lambda r, u: 0, 96))
for k in range(4):
    a = -(k / 4) * math.tau
    d = Vector((math.cos(a), math.sin(a), 0))
    bpy.ops.mesh.primitive_cylinder_add(radius=0.0165, depth=0.20, location=d * 0.145 + Vector((0, 0, 0.225)), rotation=(0, math.pi / 2, a)); o = bpy.context.object; o.data.materials.append(brass); rotor.append(o)
    for p in o.data.polygons: p.use_smooth = True
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.034, segments=40, ring_count=20, location=d * 0.250 + Vector((0, 0, 0.225))); o = bpy.context.object; o.data.materials.append(brass); rotor.append(o)
    for p in o.data.polygons: p.use_smooth = True

# ---- The bowl.
bowl = [lathe('slope', [(0.790, 0.020), (0.806, 0.056), (0.872, 0.128)], [mahogany], lambda r, u: 0),
        lathe('groove', [(0.872, 0.128), (0.880, 0.122), (0.905, 0.118), (0.928, 0.132), (0.936, 0.170)], [dark], lambda r, u: 0),
        lathe('lip', [(0.934, 0.166), (0.937, 0.186), (0.947, 0.188), (0.950, 0.180)], [brass], lambda r, u: 0),
        lathe('rim', [(0.949, 0.180), (0.958, 0.192), (0.980, 0.194), (0.994, 0.180), (1.000, 0.150), (1.000, 0.0)], [mahogany], lambda r, u: 0),
        lathe('sill', [(0.868, 0.124), (0.870, 0.133), (0.876, 0.131), (0.878, 0.122)], [brass], lambda r, u: 0)]
for k in range(8):
    a = (k + 0.5) / 8 * math.tau
    long, short = (0.046, 0.019)
    import bmesh
    me = bpy.data.meshes.new('diamond'); bm = bmesh.new()
    top = bm.verts.new((0, 0, 0.030)); vs = [bm.verts.new(v) for v in ((long, 0, 0), (0, short, 0), (-long, 0, 0), (0, -short, 0))]
    for i in range(4): bm.faces.new((top, vs[i], vs[(i + 1) % 4]))
    bm.faces.new(vs[::-1]); bm.to_mesh(me); bm.free(); me.materials.append(brass)
    o = bpy.data.objects.new('diamond', me); sc.collection.objects.link(o)
    o.location = (0.838 * math.cos(a), 0.838 * math.sin(a), 0.092)
    o.rotation_euler = (Matrix.Rotation(a, 3, 'Z') @ Matrix.Rotation(-math.atan2(0.072, 0.066), 3, 'Y') @ Matrix.Rotation(0 if k % 2 else math.pi / 2, 3, 'Z')).to_euler()
    bowl.append(o)

def shoot(name, show, hide):
    for o in show: o.hide_render = False
    for o in hide: o.hide_render = True
    sc.render.filepath = os.path.join(OUT, name); bpy.ops.render.render(write_still=True)
key.hide_render = True
shoot('rotor.png', rotor, bowl)
key.hide_render = False
for o in over: o.data.energy = 5
# (The rotor's there for its shadow and its light on the bowl, and not in the picture.)
for o in rotor: o.visible_camera = False
shoot('bowl.png', bowl + rotor, [])
print('WHEEL DONE')
