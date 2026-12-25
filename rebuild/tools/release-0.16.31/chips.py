"""The store's two sets of chips (0.16.31), Onyx and Stained Glass: the model, the light and the view of the casino's others (rebuild/tools/release-0.16.29/chips.py),
only what they're made of is new.
blender --background --factory-startup -t 6 --python chips.py -- <out folder> <all|one|big> (one: five of them, to look at; big: 25K and up of the second and third sets). Then the twelve values,
twice round, side by side (224 across each) are assets/casino/chips-<set>.webp, and the button dealer-button.webp."""
import bpy, math, sys, os
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
OUT, ONE = argv[0], 'one' in argv
FONT = r'C:\Users\mikej\Pyr\crates\app\assets\fonts\display'
T, ELEV, PX, SPAN = 0.34, 52.0, 224, 2.4      # thickness (of a radius), how far up it's seen from, the picture, and how much is in it
SEG = 160

def lin(h):
    return tuple(((c / 255) / 12.92 if c / 255 <= 0.04045 else ((c / 255 + 0.055) / 1.055) ** 2.4) for c in h)

VALUES = [  # what it says, its colour, its edge's, its word's
    ('1', (0xee, 0xee, 0xea), (0x2a, 0x6c, 0xe0), (0x1c, 0x50, 0xb4)),
    ('5', (0xd0, 0x2b, 0x3a), (0xf5, 0xf2, 0xea), (0xa8, 0x16, 0x26)),
    ('25', (0x1e, 0x9a, 0x55), (0xf5, 0xf2, 0xea), (0x0c, 0x6a, 0x36)),
    ('100', (0x24, 0x24, 0x28), (0xf5, 0xf2, 0xea), (0x18, 0x18, 0x1c)),
    ('500', (0x7b, 0x3f, 0xc6), (0xf5, 0xf2, 0xea), (0x58, 0x24, 0x9c)),
    ('1K', (0xf0, 0xc0, 0x2e), (0x8a, 0x24, 0x1c), (0x8a, 0x24, 0x1c)),
    ('5K', (0xf0, 0x7a, 0x1e), (0xf5, 0xf2, 0xea), (0xb4, 0x48, 0x06)),
    ('25K', (0x2a, 0x6c, 0xe0), (0xff, 0xd7, 0x6a), (0x14, 0x46, 0xa8)),
    ('100K', (0xd8, 0x3a, 0x9a), (0xff, 0xd7, 0x6a), (0x9c, 0x16, 0x68)),
    ('500K', (0x12, 0x9a, 0x9a), (0xff, 0xd7, 0x6a), (0x06, 0x68, 0x68)),
    ('1M', (0x16, 0x14, 0x18), (0xf0, 0xc0, 0x2e), (0x16, 0x14, 0x18)),
    ('5M', (0xa8, 0x10, 0x1c), (0xf0, 0xc0, 0x2e), (0x8a, 0x08, 0x12)),
]
SETS = ['onyx', 'glass']

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 96
sc.cycles.use_denoising = True
sc.render.film_transparent = True
sc.render.resolution_x = sc.render.resolution_y = PX
sc.view_settings.view_transform = 'Standard'
sc.view_settings.look = 'None'
sc.render.image_settings.file_format = 'PNG'
sc.render.image_settings.color_mode = 'RGBA'

w = bpy.data.worlds.new('w')
sc.world = w
if w.node_tree is None:
    w.use_nodes = True
nt = w.node_tree
bg = next(n for n in nt.nodes if n.type == 'BACKGROUND')
# (A room that's lighter above, for the metal to show.)
tc = nt.nodes.new('ShaderNodeTexCoord'); sep = nt.nodes.new('ShaderNodeSeparateXYZ'); ramp = nt.nodes.new('ShaderNodeValToRGB')
nt.links.new(tc.outputs['Generated'], sep.inputs[0]); nt.links.new(sep.outputs['Z'], ramp.inputs[0]); nt.links.new(ramp.outputs[0], bg.inputs[0])
ramp.color_ramp.elements[0].position = 0.35; ramp.color_ramp.elements[0].color = (0.13, 0.11, 0.09, 1)
ramp.color_ramp.elements[1].position = 0.95; ramp.color_ramp.elements[1].color = (0.62, 0.60, 0.57, 1)
bg.inputs[1].default_value = 0.75

def lamp(at, size, power, colour):
    d = bpy.data.lights.new('l', 'AREA'); d.shape = 'DISK'; d.size = size; d.energy = power; d.color = colour
    o = bpy.data.objects.new('l', d); o.location = at
    o.rotation_euler = (Vector((0, 0, 0)) - Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    sc.collection.objects.link(o)
lamp((-3.2, -2.2, 5.0), 2.6, 330, (1.0, 0.96, 0.90))
lamp((3.6, 3.0, 3.2), 1.6, 120, (1.0, 0.82, 0.62))
# (From under it: only what's glass shows it.)
lamp((0.0, -0.4, -2.2), 2.4, 260, (1.0, 0.97, 0.92))

e = math.radians(ELEV)
cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; cam.ortho_scale = SPAN
co = bpy.data.objects.new('c', cam); co.location = (0, -10 * math.cos(e), 10 * math.sin(e))
co.rotation_euler = (math.pi / 2 - e, 0, 0)
sc.collection.objects.link(co); sc.camera = co

def material(name, rgb, rough=0.42, metal=0.0, coat=0.25, glow=0.0):
    m = bpy.data.materials.new(name)
    if m.node_tree is None:
        m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    b.inputs['Base Color'].default_value = (*lin(rgb), 1)
    b.inputs['Roughness'].default_value = rough
    b.inputs['Metallic'].default_value = metal
    b.inputs['Coat Weight'].default_value = coat
    b.inputs['Coat Roughness'].default_value = 0.15
    if glow:
        b.inputs['Emission Color'].default_value = (*lin(rgb), 1)
        b.inputs['Emission Strength'].default_value = glow
    return m

def node(m, kind):
    return m.node_tree.nodes.new(kind)

def onyx(name):
    """Black stone, polished, with thin veins of white and gold in it."""
    m = material(name, (0x12, 0x11, 0x15), 0.10, 0.0, 1.0)
    nt = m.node_tree; b = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED')
    at = node(m, 'ShaderNodeTexCoord'); wave = node(m, 'ShaderNodeTexNoise'); ramp = node(m, 'ShaderNodeValToRGB')
    wave.inputs['Scale'].default_value = 2.1; wave.inputs['Detail'].default_value = 7.0; wave.inputs['Distortion'].default_value = 1.6
    nt.links.new(at.outputs['Object'], wave.inputs['Vector']); nt.links.new(wave.outputs['Fac'], ramp.inputs[0])
    e = ramp.color_ramp.elements
    dark = (*lin((0x12, 0x11, 0x15)), 1)
    e[0].position = 0.0; e[0].color = dark
    e[1].position = 1.0; e[1].color = dark
    for p, c in [(0.487, dark), (0.497, (*lin((0xd8, 0xd2, 0xc8)), 1)), (0.507, dark), (0.585, dark), (0.592, (*lin((0xc8, 0x98, 0x48)), 1)), (0.600, dark)]:
        k = e.new(p); k.color = c
    nt.links.new(ramp.outputs[0], b.inputs['Base Color'])
    return m

def glass(name, rgb, glow, rough=0.05):
    """Coloured glass with the room's light in it."""
    m = material(name, rgb, rough, 0.0, 0.6, glow)
    b = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    b.inputs['Transmission Weight'].default_value = 0.93
    b.inputs['IOR'].default_value = 1.46
    return m

def lathe(name, profile, mats, which):
    """A shape turned round the upright: `which(middle radius, middle angle in degrees, height)` picks each face's material."""
    vs, fs, ms = [], [], []
    for r, z in profile:
        for i in range(SEG):
            a = i / SEG * math.tau
            vs.append((r * math.cos(a), r * math.sin(a), z))
    n = len(profile)
    for j in range(n - 1):
        for i in range(SEG):
            k = (i + 1) % SEG
            fs.append((j * SEG + i, (j + 1) * SEG + i, (j + 1) * SEG + k, j * SEG + k))
            ms.append(which((profile[j][0] + profile[j + 1][0]) / 2, (i + 0.5) / SEG * 360, (profile[j][1] + profile[j + 1][1]) / 2))
    for ring, up in ((0, True), (n - 1, False)):
        vs.append((0, 0, profile[ring][1])); c = len(vs) - 1
        for i in range(SEG):
            k = (i + 1) % SEG
            fs.append((c, ring * SEG + i, ring * SEG + k) if up else (c, ring * SEG + k, ring * SEG + i))
            ms.append(which(0.0, 0.0, profile[ring][1]))
    me = bpy.data.meshes.new(name); me.from_pydata(vs, [], fs); me.update()
    for m in mats:
        me.materials.append(m)
    for p, m in zip(me.polygons, ms):
        p.material_index = m; p.use_smooth = True
    me.set_sharp_from_angle(angle=math.radians(35))
    o = bpy.data.objects.new(name, me); sc.collection.objects.link(o)
    return o

def word(text, font, mat, wide, high, z):
    c = bpy.data.curves.new('t', 'FONT'); c.body = text; c.font = bpy.data.fonts.load(font, check_existing=True)
    c.align_x = 'CENTER'; c.align_y = 'CENTER'; c.extrude = 0.006
    o = bpy.data.objects.new('t', c); sc.collection.objects.link(o); c.materials.append(mat)
    bpy.context.view_layer.update()
    # (As big as fits, and in the middle by its own ink.)
    xs = [v[0] for v in o.bound_box]; ys = [v[1] for v in o.bound_box]
    k = min(wide / (max(xs) - min(xs)), high / (max(ys) - min(ys)))
    o.scale = (k, k, 1); o.location = (-(max(xs) + min(xs)) / 2 * k, -(max(ys) + min(ys)) / 2 * k, z)
    return o

def clear():
    for o in list(sc.collection.objects):
        if o.type in ('MESH', 'FONT'):
            bpy.data.objects.remove(o, do_unlink=True)

H = T / 2
BODY = [(0.60, H - 0.016), (0.625, H - 0.016), (0.64, H), (0.955, H), (0.985, H - 0.012), (1.0, H - 0.045), (1.0, -H + 0.045), (0.985, -H + 0.012), (0.955, -H), (0.60, -H)]
fonts = [f for f in os.listdir(FONT)]
anton = os.path.join(FONT, next(f for f in fonts if 'anton' in f.lower()))

def chip(set_, text, base, edge, ink, turn):
    clear()
    # (The big ones' spots are another colour, so a hundred isn't taken for a million: both are black.)
    big = text in ('25K', '100K', '500K', '1M', '5M')
    light = lambda c, k: tuple(int(v + (255 - v) * k) for v in c)
    if set_ == 'onyx':
        # (What tells one from another is its spots and its number, in the colour that value has in every set: the two black ones' are ivory and gold.)
        own = {'1': (0x8e, 0x9e, 0xb4), '100': (0xf0, 0xe8, 0xd6), '1M': (0xe2, 0xd4, 0xff)}.get(text, base)
        # (From 25,000 up the middle's enamel in the value's own colour, its number gold: five isn't taken for five million.)
        ink = (0xff, 0xdc, 0x86) if big else light(own, 0.42 if text != '100' else 0.0)
        deep = lambda c: tuple(int(v * 0.42) for v in c)
        mats = [onyx('base'), material('edge', own, 0.22, 0.0, 1.0, 0.18), material('inlay', deep((0xff, 0xb0, 0x24)) if text == '1M' else deep(own) if big else (0x0d, 0x0c, 0x10), 0.16, 0.0, 1.0), material('ring', (0xff, 0xc8, 0x5c), 0.24, 0.9, 0.0, 0.25)]
    else:
        # (Glass is as deep as its colour, and half its light comes up through it: a lamp's under it. Between its panes there's lead.)
        own = {'100': (0x5a, 0x5c, 0x70), '1M': (0x3c, 0x34, 0x58), '1': (0xb4, 0xd4, 0xf4)}.get(text, base)
        rim = (0xff, 0xc4, 0x3c) if big else (0xe4, 0xf0, 0xff)
        mats = [glass('base', own, 0.27), glass('edge', rim, 0.30), glass('inlay', (0xf2, 0xf5, 0xfb), 0.52, 0.40), material('ring', (0x2a, 0x28, 0x2e), 0.30, 0.95, 0.0)]
    def which(r, a, z):
        if r < 0.61 and z > 0: return 2
        if r < 0.645 and z > 0: return 3
        if r > 0.70 or z < H - 0.001:
            d = (a - turn + 22.5) % 45 - 22.5
            if set_ == 'glass' and (9.0 < abs(d) < 11.3 or 0.955 < r < 0.984 and z > 0): return 3
            if abs(d) < 9.4 and r > 0.7: return 1
        return 0
    # (An edge spot stops short of the ring: a row of faces to stop at.)
    prof = BODY[:3] + [(0.735, H)] + BODY[3:]
    o = lathe('chip', prof, mats, which)
    word(text, anton, material('ink', ink, 0.45, 0.0, 0.2, 0.55 if set_ == 'onyx' else 0.0), 0.92, 0.62, H - 0.014)
    return o

def button():
    clear()
    mats = [material('ivory', (0xf6, 0xf0, 0xe2), 0.32, 0.0, 0.5), material('gold', (0xff, 0xc8, 0x5c), 0.28, 0.85, 0.0, 0.20)]
    prof = [(0.70, H), (0.72, H + 0.012), (0.80, H + 0.012), (0.82, H), (0.94, H), (0.985, H - 0.03), (1.0, H - 0.08), (1.0, -H + 0.08), (0.985, -H + 0.03), (0.94, -H), (0.70, -H)]
    o = lathe('button', prof, mats, lambda r, a, z: 1 if 0.70 < r < 0.82 and z > 0 else 0)
    word('D', anton, material('ink', (0x3a, 0x20, 0x10), 0.5, 0.0, 0.1), 0.80, 0.78, H - 0.004)
    return o

def shoot(name):
    sc.render.filepath = os.path.join(OUT, name); bpy.ops.render.render(write_still=True)

if ONE:
    for s in (['glass'] if 'glass' in argv else SETS):
        for i in (0, 3, 4, 7, 10):
            chip(s, *VALUES[i], 0); shoot(f'one-{s}-{i:02d}.png')
else:
    for s in SETS:
        for i, v in enumerate(VALUES):
            if 'first' in argv and (s != 'onyx' or i < 7):
                continue
            for t in (0, 1):
                chip(s, *v, 22.5 * t); shoot(f'{s}-{i:02d}-{t}.png')
print('CHIPS DONE')
