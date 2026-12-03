"""Render the instrumented mouthpiece (Blender 4.2, headless):
  blender -b -P render.py -- out_dir
Reads the STLs and anchors.json written by mouthpiece.py; writes <view>.png and labels.json
(label anchor points as fractions of image width/height, origin top left)."""
import json, math, os, re, sys
import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

out = sys.argv[sys.argv.index("--") + 1]
W, H = 1600, 1000

MAT = {  # base colour, metallic, roughness, emission strength
    "body": ((0.035, 0.035, 0.045), 0.0, 0.35, 0.0),
    "reed": ((0.78, 0.60, 0.30), 0.0, 0.6, 0.0),
    "ligature": ((0.75, 0.76, 0.78), 1.0, 0.3, 0.0),
    "fibre_bare": ((1.0, 0.08, 0.12), 0.0, 0.4, 1.5),
    "fibre_jacket": ((0.85, 0.10, 0.10), 0.0, 0.5, 0.0),
    "tube": ((0.35, 0.65, 0.95), 0.0, 0.35, 0.0),
    "tube_steel": ((0.45, 0.70, 0.95), 1.0, 0.25, 0.0),
    "tap": ((0.45, 0.70, 0.95), 1.0, 0.25, 0.0),
    "tap_tube": ((0.10, 0.75, 0.70), 0.0, 0.35, 0.0),
    "rf_board": ((0.05, 0.40, 0.22), 0.0, 0.5, 0.0),
    "rf_chip": ((0.02, 0.02, 0.02), 0.0, 0.3, 0.0),
    "rf_beam": ((1.0, 0.55, 0.0), 0.0, 0.5, 6.0),
    "film": ((0.90, 0.52, 0.22), 0.9, 0.35, 0.0),
    "port": ((0.60, 0.22, 0.85), 0.0, 0.4, 0.0),
}
VIEWS = {  # camera position, target, lens, parts shown cut open
    "overview": ((-78, -138, 138), (46, 0, 2), 70, False),
    "cutaway": ((38, 175, 28), (40, 0, 1), 70, True),
    "front": ((-128, 74, 66), (36, 0, 3), 70, False),
    "section": ((-10, 0, 3), (70, 0, 3), 0, "xcut"),   # lens 0 = orthographic, straight down the axis
}

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 96
scene.cycles.use_denoising = True
scene.render.threads_mode = "FIXED"
scene.render.threads = 10
scene.render.resolution_x, scene.render.resolution_y = W, H
scene.view_settings.view_transform = "Standard"

world = bpy.data.worlds.new("w")
scene.world = world
world.use_nodes = True
bg = world.node_tree.nodes["Background"]
bg.inputs[0].default_value = (0.72, 0.75, 0.80, 1)
bg.inputs[1].default_value = 0.9


def material(name):
    col, metal, rough, emit = MAT[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*col, 1)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    if emit:
        b.inputs["Emission Color"].default_value = (*col, 1)
        b.inputs["Emission Strength"].default_value = emit
    return m


objs = {}
for f in sorted(os.listdir(out)):
    if not f.endswith(".stl"):
        continue
    name = f[:-4]
    bpy.ops.wm.stl_import(filepath=os.path.join(out, f))
    o = bpy.context.selected_objects[0]
    o.name = name
    o.data.materials.append(material(re.sub(r"_x?cut$", "", name)))
    o.data.polygons.foreach_set("use_smooth", [True] * len(o.data.polygons))
    mod = o.modifiers.new("split", "EDGE_SPLIT")
    mod.split_angle = math.radians(35)
    objs[name] = o

for rot, strength in (((50, 0, -35), 3.0), ((60, 0, 140), 1.2), ((-40, 0, 20), 0.6)):
    d = bpy.data.lights.new("sun", "SUN")
    d.energy = strength
    d.angle = math.radians(12)
    s = bpy.data.objects.new("sun", d)
    s.rotation_euler = [math.radians(a) for a in rot]
    scene.collection.objects.link(s)

cam_d = bpy.data.cameras.new("cam")
cam_d.clip_start, cam_d.clip_end = 1, 5000
cam = bpy.data.objects.new("cam", cam_d)
scene.collection.objects.link(cam)
scene.camera = cam

anchors = json.load(open(os.path.join(out, "anchors.json")))
labels = {}
for view, (pos, target, lens, cut) in VIEWS.items():
    cam.location = pos
    cam_d.type = "PERSP" if lens else "ORTHO"
    cam_d.lens = lens or 50
    cam_d.ortho_scale = 50
    cam.rotation_euler = (Vector(target) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    for name, o in objs.items():
        base = re.sub(r"_x?cut$", "", name)
        if cut == "xcut":
            o.hide_render = name not in ("body_xcut", "port_xcut", "tap", "tap_tube")
        elif name.endswith("_xcut"):
            o.hide_render = True
        else:
            has_cut = base + "_cut" in objs
            o.hide_render = (name.endswith("_cut") != bool(cut)) if has_cut else False
    bpy.context.view_layer.update()
    labels[view] = {}
    for k, p in anchors.items():
        c = world_to_camera_view(scene, cam, Vector(p))
        labels[view][k] = [round(c.x, 4), round(1 - c.y, 4)]
    scene.render.filepath = os.path.join(out, view + ".png")
    bpy.ops.render.render(write_still=True)
json.dump(labels, open(os.path.join(out, "labels.json"), "w"), indent=1)
