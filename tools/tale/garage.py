"""The hero's stages side by side: garage.py -- OUT"""
import sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from stage import *
from hero import Hero
s = reset(1920, 720, 64); s.render.use_motion_blur = False
FOG["density"] = 0.0
floor = mesh("floor", [(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)], [[0, 1, 2, 3]], material("floor", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(.05, .055, .065), "Roughness": .22}).outputs[0]))
w = bpy.data.worlds.new("w"); s.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (.10, .13, .18, 1)
for at, e, size, c in (((-5, 7, 6), 1500, 5, (1, .72, .45)), ((9, 5, 5), 900, 4, (.55, .75, 1)), ((0, -7, 5), 1200, 6, (1, .6, .35))):
    d = bpy.data.lights.new("a", "AREA"); d.energy, d.size, d.color = e, size, c; o = link(bpy.data.objects.new("a", d)); o.location = at; o.rotation_euler = (Vector((0, 0, .5)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
for i in range(5):
    h = Hero(i); h.body.location = (6.1 - i * 3.15, -abs(i - 2) * .0, h.STANDS + (h.radius - h.WHEEL)); h.body.rotation_quaternion = Euler((0, 0, math.radians(28))).to_quaternion()
cam = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))); s.camera = cam; cam.location = (-.35, 17, 2.3); cam.rotation_euler = (Vector((-.35, 0, .95)) - cam.location).to_track_quat("-Z", "Y").to_euler(); cam.data.lens = 34
s.render.filepath = sys.argv[-1]; t = time.time(); bpy.ops.render.render(write_still=True); print("TALE garage", round(time.time() - t, 1))
