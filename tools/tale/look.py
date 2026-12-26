"""Stills of the stage, to judge its look: look.py -- NAME SCALE SAMPLES"""
import sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from stage import *
from hero import Hero
from spires import *
args = sys.argv[sys.argv.index("--") + 1:]
out, scale, samples = args[0], float(args[1]), int(args[2])
t = time.time()
s = reset(samples=samples); s.render.resolution_percentage = int(scale * 100); s.render.use_motion_blur = False
sky(); sea_road(); crowns = spires(); forest(crowns); waterfalls(crowns); sea(); lanterns(); hero = Hero()
s.frame_set(60)
print("TALE built", round(time.time() - t, 1))
cam = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))); s.camera = cam; cam.data.clip_end = 20000
def view(at, look, lens): cam.location = at; cam.rotation_euler = (Vector(look) - Vector(at)).to_track_quat("-Z", "Y").to_euler(); cam.data.lens = lens
def stand(d, side=0):
    x, y, h = road(d, side); hero.body.location = (x, y, DECK + .05 + hero.STANDS); hero.body.rotation_quaternion = Euler((0, 0, h)).to_quaternion(); return Vector((x, y, DECK))
for name in args[3:]:
    p = stand(170, .4) if name != "front" else stand(60)
    if name == "front": view(p + Vector((1.7, 6.2, .55)), p + Vector((-.3, 0, .95)), 24)
    if name == "reveal": view(p + Vector((2.4, -7.0, 1.0)), p + Vector((-3.0, 24, 9.0)), 22)
    if name == "wide": view(p + Vector((9, -60, 26)), p + Vector((-8, 90, 26)), 28)
    s.render.filepath = f"{out}-{name}.png"; t = time.time(); bpy.ops.render.render(write_still=True); print("TALE", name, round(time.time() - t, 1))
