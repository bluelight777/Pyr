"""The Bomb Pot's bang (0.16.32): fire and smoke, worked out as they move, seen from straight above, on nothing. A film's frames.
blender --background --factory-startup -t 5 --python bang.py -- <out folder> <cache folder> [res] [px] [first last] [noise]
(Then bang-sheet.py puts them on one picture.)"""
import bpy, math, os, sys, random
from mathutils import Vector

a = sys.argv[sys.argv.index('--') + 1:]
OUT, CACHE = a[0], a[1]
RES = int(a[2]) if len(a) > 2 else 72
PX = int(a[3]) if len(a) > 3 else 256
FIRST, LAST = (int(a[4]), int(a[5])) if len(a) > 5 else (1, 36)
NOISE = int(a[6]) if len(a) > 6 else 1
random.seed(5)
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.frame_start, sc.frame_end = 1, LAST
sc.render.fps = 30
def ball(name, r, at):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=at, segments=24, ring_count=12); o = bpy.context.object; o.name = name; return o

# The room it's in, open on every side.
bpy.ops.mesh.primitive_cube_add(size=4.0, location=(0, 0, 0)); room = bpy.context.object; room.name = 'room'; room.scale = (1, 1, 0.62)
bpy.ops.object.transform_apply(scale=True)
m = room.modifiers.new('Fluid', 'FLUID'); m.fluid_type = 'DOMAIN'; d = m.domain_settings
d.domain_type = 'GAS'; d.resolution_max = RES; d.time_scale = 1.0
d.use_adaptive_domain = False; d.cache_type = 'ALL'; d.cache_directory = CACHE
d.cache_frame_start, d.cache_frame_end = 1, LAST
d.alpha = 0.0; d.beta = 0.0; d.vorticity = 0.55; d.gravity = (0, 0, 0)
d.use_noise = NOISE > 1; d.noise_scale = max(1, NOISE); d.noise_strength = 1.6; d.noise_pos_scale = 2.4
d.use_dissolve_smoke = True; d.dissolve_speed = 22; d.use_dissolve_smoke_log = True
d.burning_rate = 0.50; d.flame_smoke = 1.0; d.flame_vorticity = 0.9; d.flame_ignition = 1.6; d.flame_max_temp = 3.0
for s in ('use_collision_border_front', 'use_collision_border_back', 'use_collision_border_left', 'use_collision_border_right', 'use_collision_border_top', 'use_collision_border_bottom'): setattr(d, s, False)
d.cache_data_format = 'OPENVDB'

# What goes off: a ball of it that grows till it's all burning, and lumps thrown out of that, each its own way, trailing fire. (Nothing in here can swell by
# itself: gas that's worked out like this keeps its room. So what's burning is put where it would have got to.)
def source(o, push, normal, fuel, on, off, smoke=0.9):
    f = o.modifiers.new('Fluid', 'FLUID'); f.fluid_type = 'FLOW'; q = f.flow_settings
    q.flow_type = 'BOTH'; q.flow_behavior = 'INFLOW'; q.fuel_amount = fuel; q.density = smoke; q.temperature = 1.4; q.surface_distance = 0.5; q.subframes = 3
    q.use_initial_velocity = True; q.velocity_factor = 0.55; q.velocity_normal = normal; q.velocity_coord = push
    for fr, v in ((1, on <= 1), (on, True), (off, True), (off + 1, False)): q.use_inflow = v; q.keyframe_insert('use_inflow', frame=fr)
GROWS = ((1, 0.20), (2, 0.46), (3, 0.68), (4, 0.84), (5, 0.94), (6, 1.0))
# (Its middle's seven balls into each other, no two as big: one by itself was a sun.)
for i, (x, y, z, r) in enumerate([(0.0, 0.0, 0.0, 0.52), (0.34, 0.16, 0.05, 0.40), (-0.30, 0.26, -0.04, 0.44), (-0.20, -0.36, 0.08, 0.38), (0.24, -0.32, -0.06, 0.45), (0.05, 0.48, 0.10, 0.30), (-0.52, -0.08, 0.02, 0.28)]):
    o = ball('heart', 1.0, (0, 0, 0))
    for fr, k in GROWS: o.location = (x * k * 1.25, y * k * 1.25, z * k); o.scale = (r * k,) * 3; o.keyframe_insert('location', frame=fr); o.keyframe_insert('scale', frame=fr)
    source(o, (0.9 * x, 0.9 * y, 0), 1.6, random.uniform(1.0, 1.45), 1, random.choice((4, 5, 6)))
MANY = 38
for i in range(MANY):
    t = i / MANY * math.tau + random.uniform(-0.16, 0.16)
    # (Fat ones that don't get far, and thin ones that do.)
    reach = (1.02 if i % 2 else 1.26) + random.uniform(-0.16, 0.18); r = (0.34 - 0.13 * reach) * random.uniform(0.82, 1.22); up = random.uniform(-0.3, 0.45)
    o = ball('lump', r, (0, 0, 0)); end = random.choice((6, 7, 8, 9, 10, 12)); bend = random.uniform(-0.35, 0.35)
    for fr in range(1, end + 2):
        q = min(1.0, (fr - 1) / end); u = 1 - (1 - q) ** 2.4; k = 1 - 0.6 * q; at = t + bend * u * u
        o.location = (reach * u * math.cos(at), reach * u * math.sin(at), up * u); o.scale = (k, k, k)
        o.keyframe_insert('location', frame=fr); o.keyframe_insert('scale', frame=fr)
    source(o, (1.3 * math.cos(t), 1.3 * math.sin(t), 0.3), 0.7, random.uniform(0.8, 1.4), 1, end)
for o in list(bpy.data.objects):
    if o is not room: o.hide_render = True

# Fire and smoke.
mat = bpy.data.materials.new('blast')
if mat.node_tree is None: mat.use_nodes = True
nt = mat.node_tree; nt.nodes.clear()
out = nt.nodes.new('ShaderNodeOutputMaterial'); v = nt.nodes.new('ShaderNodeVolumePrincipled'); nt.links.new(v.outputs[0], out.inputs['Volume'])
v.inputs['Color'].default_value = (0.20, 0.17, 0.15, 1); v.inputs['Density'].default_value = 24.0; v.inputs['Density Attribute'].default_value = 'density'
fl = nt.nodes.new('ShaderNodeAttribute'); fl.attribute_name = 'flame'
ramp = nt.nodes.new('ShaderNodeValToRGB'); nt.links.new(fl.outputs['Fac'], ramp.inputs[0]); e = ramp.color_ramp.elements
e[0].position = 0.0; e[0].color = (0, 0, 0, 1); e[1].position = 0.95; e[1].color = (1.0, 0.92, 0.62, 1)
for at, c in ((0.10, (0.55, 0.035, 0.004, 1)), (0.35, (1.0, 0.16, 0.012, 1)), (0.65, (1.0, 0.44, 0.06, 1))): k = ramp.color_ramp.elements.new(at); k.color = c
nt.links.new(ramp.outputs[0], v.inputs['Emission Color'])
mu = nt.nodes.new('ShaderNodeMath'); mu.operation = 'MULTIPLY'; mu.inputs[1].default_value = 36.0; nt.links.new(fl.outputs['Fac'], mu.inputs[0]); nt.links.new(mu.outputs[0], v.inputs['Emission Strength'])
room.data.materials.append(mat)

sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = 28; sc.cycles.use_denoising = True; sc.cycles.volume_bounces = 1
sc.render.film_transparent = True; sc.render.resolution_x = sc.render.resolution_y = PX
sc.view_settings.view_transform = 'Standard'; sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
w = bpy.data.worlds.new('w'); sc.world = w
if w.node_tree is None: w.use_nodes = True
bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs[0].default_value = (0.5, 0.45, 0.42, 1); bg.inputs[1].default_value = 0.35
s = bpy.data.lights.new('s', 'SUN'); s.energy = 3.2; s.color = (1.0, 0.92, 0.82); so = bpy.data.objects.new('s', s); so.rotation_euler = (math.radians(38), math.radians(-34), 0); sc.collection.objects.link(so)
c = bpy.data.cameras.new('c'); c.type = 'ORTHO'; c.ortho_scale = 4.0; co = bpy.data.objects.new('c', c); co.location = (0, 0, 6); sc.collection.objects.link(co); sc.camera = co

bpy.context.view_layer.objects.active = room
print('BAKING'); bpy.ops.fluid.bake_all(); print('BAKED')
for f in range(FIRST, LAST + 1):
    sc.frame_set(f); sc.render.filepath = os.path.join(OUT, f'bang{f:03d}.png'); bpy.ops.render.render(write_still=True)
print('BANG DONE')
