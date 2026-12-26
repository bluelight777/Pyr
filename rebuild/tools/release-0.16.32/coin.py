"""The casino's gold coin turning over (0.16.32), for what pours down when somebody wins: sixteen pictures of half a turn (its two sides are the same),
from facing whoever's looking to just before it does again. The light stays where it is.
blender --background --factory-startup -t 4 --python coin.py -- <out folder> [quick]
(coin-sheet.py puts them on one picture.)"""
import bpy, bmesh, math, os, sys
from mathutils import Vector

a = sys.argv[sys.argv.index('--') + 1:]
OUT, QUICK = a[0], 'quick' in a
FRAMES, PX = 16, (128 if QUICK else 256)
def lin(h): return tuple(((c / 255) / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4) for c in h)
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = 32 if QUICK else 128; sc.cycles.use_denoising = True
sc.render.film_transparent = True; sc.render.resolution_x = sc.render.resolution_y = PX
sc.view_settings.view_transform = 'Standard'; sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
w = bpy.data.worlds.new('w'); sc.world = w
if w.node_tree is None: w.use_nodes = True
nt = w.node_tree; bg = next(n for n in nt.nodes if n.type == 'BACKGROUND')
# (A room for it to shine with: warm light over it, dark under, and a bright band that goes across it as it turns.)
tc = nt.nodes.new('ShaderNodeTexCoord'); sep = nt.nodes.new('ShaderNodeSeparateXYZ'); ramp = nt.nodes.new('ShaderNodeValToRGB')
nt.links.new(tc.outputs['Generated'], sep.inputs[0]); nt.links.new(sep.outputs['Y'], ramp.inputs[0]); nt.links.new(ramp.outputs[0], bg.inputs[0])
e = ramp.color_ramp.elements; e[0].position = 0.0; e[0].color = (0.05, 0.025, 0.012, 1); e[1].position = 1.0; e[1].color = (0.75, 0.66, 0.52, 1)
for at, c in ((0.42, (0.16, 0.10, 0.06, 1)), (0.60, (1.0, 0.90, 0.70, 1)), (0.72, (0.42, 0.34, 0.24, 1))): k = ramp.color_ramp.elements.new(at); k.color = c
bg.inputs[1].default_value = 1.0
def lamp(at, size, power, colour):
    d = bpy.data.lights.new('l', 'AREA'); d.shape = 'DISK'; d.size = size; d.energy = power; d.color = colour
    o = bpy.data.objects.new('l', d); o.location = at; o.rotation_euler = (-Vector(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)
lamp((-3.0, 3.4, 4.0), 1.6, 330, (1.0, 0.95, 0.86)); lamp((3.4, -1.0, 2.6), 1.2, 60, (1.0, 0.62, 0.30))
def gold(name, rgb, rough):
    m = bpy.data.materials.new(name)
    if m.node_tree is None: m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'); b.inputs['Base Color'].default_value = (*lin(rgb), 1); b.inputs['Metallic'].default_value = 1.0; b.inputs['Roughness'].default_value = rough
    return m
shiny, matt = gold('shiny', (0xff, 0xc6, 0x4a), 0.20), gold('matt', (0xf0, 0x9e, 0x26), 0.36)
root = bpy.data.objects.new('coin', None); sc.collection.objects.link(root)
def add(name, me, mats, sharp=30):
    for m in mats: me.materials.append(m)
    for p in me.polygons: p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(sharp)); o = bpy.data.objects.new(name, me); sc.collection.objects.link(o); o.parent = root; return o
# Its body, turned on a lathe: the field sunk, the rim round and high.
half = [(0.0005, 0.050), (0.80, 0.050), (0.815, 0.056), (0.835, 0.092), (0.875, 0.108), (0.930, 0.106), (0.965, 0.090), (0.985, 0.060)]
prof = half + [(r, -z) for r, z in half[::-1]]; SEG = 180; vs, fs, ms = [], [], []
for r, z in prof:
    for i in range(SEG): t = i / SEG * math.tau; vs.append((r * math.cos(t), r * math.sin(t), z))
for j in range(len(prof) - 1):
    for i in range(SEG): fs.append((j * SEG + i, j * SEG + (i + 1) % SEG, (j + 1) * SEG + (i + 1) % SEG, (j + 1) * SEG + i)); ms.append(1 if max(prof[j][0], prof[j + 1][0]) <= 0.80 else 0)
me = bpy.data.meshes.new('body'); me.from_pydata(vs, [], fs); me.update(); body = add('body', me, (shiny, matt))
for p, m in zip(me.polygons, ms): p.material_index = m
bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:]); bm.to_mesh(me); bm.free()
# A string of beads inside the rim, and the fire in the middle, on both sides.
def flame(pts):
    """A flame's outline, through these points, smoothly."""
    n = len(pts); out = []
    for i in range(n):
        p0, p1, p2, p3 = (Vector(pts[(i + k) % n]) for k in (-1, 0, 1, 2)); sharp = pts[i % n] in TIPS or pts[(i + 1) % n] in TIPS
        for k in range(10):
            t = k / 10
            out.append(p1.lerp(p2, t) if False else 0.5 * ((2 * p1) + (p2 - p0) * t * (0.75 if sharp else 1) + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t * (1 if not sharp else 0.9) + (3 * p1 - p0 - 3 * p2 + p3) * t ** 3))
    return out
TIPS = [(0.06, 0.62), (-0.30, 0.24), (0.36, 0.26)]
FIRE = [(0.06, 0.62), (0.17, 0.36), (0.25, 0.14), (0.36, 0.26), (0.43, -0.10), (0.28, -0.42), (0.0, -0.54), (-0.28, -0.42), (-0.43, -0.12), (-0.38, 0.06), (-0.30, 0.24), (-0.20, 0.06), (-0.08, 0.30)]
INNER = [(0.02, 0.12), (0.12, -0.10), (0.17, -0.26), (0.0, -0.42), (-0.17, -0.27), (-0.10, -0.10)]
def relief(pts, mat, z, deep, side, at=(0, 0)):
    c = bpy.data.curves.new('f', 'CURVE'); c.dimensions = '2D'; c.fill_mode = 'BOTH'; s = c.splines.new('POLY'); s.points.add(len(pts) - 1); s.use_cyclic_u = True
    for q, p in zip(s.points, pts): q.co = (p[0], p[1], 0, 1)
    c.extrude = deep; c.bevel_depth = 0.018; c.bevel_resolution = 3; o = bpy.data.objects.new('f', c); sc.collection.objects.link(o); c.materials.append(mat); o.parent = root
    o.location = (0, 0, z * side); o.rotation_euler = (0, 0 if side > 0 else math.pi, 0)
for side in (1, -1):
    relief(flame(FIRE), shiny, 0.056, 0.012, side); relief([Vector(p) for p in INNER], matt, 0.084, 0.006, side)
    for i in range(44):
        t = i / 44 * math.tau; me = bpy.data.meshes.new('bead'); bm = bmesh.new(); bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=8, radius=0.021); bm.to_mesh(me); bm.free()
        o = add('bead', me, (shiny,)); o.location = (0.735 * math.cos(t), 0.735 * math.sin(t), 0.052 * side)
cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; cam.ortho_scale = 2.06; co = bpy.data.objects.new('c', cam); co.location = (0, 0, 8); sc.collection.objects.link(co); sc.camera = co
for f in range(FRAMES):
    root.rotation_euler = (math.radians(14), f / FRAMES * math.pi, 0)
    sc.render.filepath = os.path.join(OUT, f'coin{f:02d}.png'); bpy.ops.render.render(write_still=True)
print('COIN DONE')
