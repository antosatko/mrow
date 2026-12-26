"""The sea road shot: shells chase the hero through its own spray to the Spires.

blender -b --factory-startup -P tools/tale/sea_road.py -- OUT [scale=1] [samples=96] [frames=0-155 | 10,40] [stage=FILE]
Frames already in OUT are kept, so a stopped render can go on."""

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from stage import *
from hero import Hero
from spires import *
from drive import STEP, pose, simulate
from water import Water

ARGS = sys.argv[sys.argv.index("--") + 1 :]
OUT = Path(ARGS[0])
OPT = dict(a.split("=", 1) for a in ARGS[1:])
FRAMES = 156
LENGTH = FRAMES / FPS
SPEED = 34.0
START = -26.0
WAVE = 3.10  # The wave breaks over the car.


def stage():
    """The built world, kept in a file while its script does not change."""
    kept = Path(OPT.get("stage", OUT / "stage.blend"))
    if kept.exists() and kept.stat().st_mtime > max((Path(__file__).parent / f).stat().st_mtime for f in ("stage.py", "spires.py")):
        reset()
        bpy.ops.wm.open_mainfile(filepath=str(kept))
        return
    reset()
    sky()
    sea_road()
    crowns = spires()
    forest(crowns)
    waterfalls(crowns)
    sea()
    lanterns()
    kept.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=str(kept))


def glide(keys, t):
    """A smooth way through (time, values...) keys, without overshoot."""
    k = np.array(keys, float)
    slope = np.gradient(k[:, 1:], k[:, 0], axis=0)
    slope[0] = slope[-1] = 0
    i = int(np.clip(np.searchsorted(k[:, 0], t) - 1, 0, len(k) - 2))
    d = k[i + 1, 0] - k[i, 0]
    u = np.clip((t - k[i, 0]) / d, 0, 1)
    return (2 * u**3 - 3 * u**2 + 1) * k[i, 1:] + (u**3 - 2 * u**2 + u) * d * slope[i] + (3 * u**2 - 2 * u**3) * k[i + 1, 1:] + (u**3 - u**2) * d * slope[i + 1]


# Time; where the camera is by the car (right, ahead, above the road); what it
# looks at in the same way; lens.
CAMERA = [
    (0.0, 1.5, 5.6, 0.42, -0.2, 0.0, 0.95, 24),
    (1.3, 0.2, 5.0, 0.38, -0.1, 0.0, 0.95, 24),
    (2.2, -2.0, 3.1, 0.48, 0.0, 0.2, 0.95, 23),
    (2.9, -2.7, -0.6, 0.62, 0.1, 1.3, 0.95, 22),
    (3.6, -2.3, -4.4, 0.85, 0.3, 5.0, 1.7, 22),
    (4.5, -1.7, -6.0, 1.00, 0.2, 16.0, 4.3, 22),
    (6.5, -1.3, -6.7, 1.25, 0.2, 24.0, 5.4, 21),
]
# Time, ahead of the car at that time, side, height, lean, size.
SHELLS = [
    (-0.90, -30, -30, 34, (0, 0), 1.3),
    (-0.15, -22, 27, 38, (0, 0), 1.4),
    (0.55, -14, -20, 34, (0, 0), 1.3),
    (1.05, -9, 17, 36, (0, 0), 1.3),
    (1.60, -5, -13, 30, (0, 2), 1.2),
    (2.40, 34, 17, 34, (0, 0), 1.2),
    (WAVE - 0.42, 13, -8.2, 11, (10.5, 5), 1.5),
    (4.35, 70, 21, 40, (0, 0), 1.3),
    (5.10, 62, -20, 36, (0, 0), 1.3),
]
SHOT = 1.30  # The hero fires back.


def main():
    stage()
    s = scene()
    s.cycles.samples = int(OPT.get("samples", 96))
    s.render.resolution_percentage = int(100 * float(OPT.get("scale", 1)))
    s.frame_start, s.frame_end = 0, FRAMES - 1
    hero = Hero(4)
    lane = lambda t: 0.9 if t < 3.6 else 0.5
    run = simulate(LENGTH + 0.2, START, 0.9, SPEED, [(WAVE + 0.02, 2.0, -1.6, 0.45)], lane)
    print("TALE side", np.round(run["side"][:: int(0.5 / STEP)], 2), "slip", np.round(np.degrees(run["slip"][int(WAVE / STEP) :: int(0.25 / STEP)]), 1))
    index = lambda t: int(np.clip(t / STEP, 0, len(run["x"]) - 1))
    for f in range(-1, FRAMES + 2):
        pose(hero, run, f, index(f / FPS))
        aim = glide([(-1, 2.55), (0.9, 2.35), (1.9, 2.2), (3.8, 0.5), (5.0, 0.0), (7, 0.05)], f / FPS)[0]
        hero.mount.rotation_euler = (0, 0, aim)
        hero.mount.keyframe_insert("rotation_euler", frame=f)
    for o in [hero.body, hero.mount] + [x for hub, spin, _ in hero.wheels for x in (hub, spin)]:
        ease_out(o)

    water = Water()
    flashes = []
    for t, ahead, side, height, lean, size in SHELLS:
        at = run["s"][index(t)] + ahead
        water.column(t, at, side, height, lean, drops=int(90000 * size), spread=size)
        x, y, _ = road(at, side)
        flashes.append((t, (x, y, 2.5), 90000, 0.14))
    water.wall(WAVE - 0.36, run["s"][index(WAVE)] + 0.5, 14)
    # The cannon: fire, then smoke torn off by the wind of its own speed.
    i = index(SHOT)
    yaw = run["heading"][i] + 2.3
    way = np.array([-math.sin(yaw), math.cos(yaw), 0.04])
    ride = np.array([-math.sin(run["heading"][i]), math.cos(run["heading"][i]), 0]) * SPEED
    muzzle = np.array([run["x"][i], run["y"][i], DECK + 1.95]) + way * 2.1
    r = water.rng
    water.puff(SHOT, muzzle + way * r.uniform(0, 1.6, (9, 1)), ride + way * r.uniform(4, 16, (9, 1)), 0.28, 1.5, 1.5, 1.0, 0.13, glow=2.2)
    water.puff(SHOT + 0.03, muzzle + way * r.uniform(0, 1.4, (26, 1)), ride * 0.8 + way * r.uniform(3, 14, (26, 1)) + r.normal(0, 1, (26, 3)), 0.25, 1.6, 2.6, 0.5, 1.0)
    flashes.append((SHOT, tuple(muzzle), 9000, 0.12))
    water.tyres(run, STEP, LENGTH, hero)
    # What breaks over the road and streams off the car as it comes through.
    n = 15000
    born = WAVE + r.random(n) ** 1.6 * 1.3
    i = np.minimum((born / STEP).astype(int), len(run["x"]) - 1)
    c, d = np.cos(run["heading"][i]), np.sin(run["heading"][i])
    lx, ly, lz = r.uniform(-0.8, 0.8, n), r.uniform(-1.8, 1.7, n), r.uniform(0.75, 1.75, n)
    v = run["speed"][i] * r.uniform(0.55, 0.95, n)
    out = lx * r.uniform(0.5, 3.5, n)
    water.throw(born, np.c_[run["x"][i] + c * lx - d * ly, run["y"][i] + d * lx + c * ly, DECK + lz], np.c_[c * out - d * v, d * out + c * v, r.uniform(0, 2.6, n)], 0.004 + 0.016 * r.random(n) ** 3, 1.8)
    water.ready()
    for t, at, power, last in flashes:
        lamp = bpy.data.lights.new("flash", "POINT")
        lamp.color, lamp.shadow_soft_size = (1.0, 0.55, 0.22), 0.6
        o = link(bpy.data.objects.new("flash", lamp))
        o.location = at
        for when, value in ((t - 0.03, 0), (t, power), (t + last, 0)):
            lamp.energy = value
            lamp.keyframe_insert("energy", frame=when * FPS)
        ease_out(lamp)

    # The camera is a heavy thing that chases: it follows a car seen a moment
    # ago, and every blow shakes it.
    camera = link(bpy.data.objects.new("camera", bpy.data.cameras.new("camera")))
    s.camera, camera.data.clip_end, camera.data.clip_start = camera, 20000, 0.04
    camera.rotation_mode = "QUATERNION"
    camera.data.dof.use_dof, camera.data.dof.aperture_fstop = True, 5.6
    jolts = [(t + 0.05, 1.0 if abs(a) < 20 and t > 0 else 0.35) for t, a, *_ in SHELLS] + [(WAVE, 4.0), (SHOT, 1.6)]
    # Light on the side of the car the sun leaves dark, as a film crew would.
    fill = bpy.data.lights.new("fill", "AREA")
    fill.size, fill.color = 3.0, (1.0, 0.80, 0.62)
    lamp = link(bpy.data.objects.new("fill", fill))
    lamp.visible_glossy = False
    before = None
    for f in range(-1, FRAMES + 2):
        t = f / FPS
        i = index(t)
        back = np.arange(max(0, i - int(0.30 / STEP)), i + 1)
        side = run["side"][back].mean()
        at, mean = run["s"][i], glide(CAMERA, max(t, 0))
        shake = 0.010 + sum(0.020 * a * math.exp(-(t - j) * 4.5) for j, a in jolts if t >= j)
        w = [noise(np.array([[t * rate, k * 7.7, 0.5]]), 77)[0] for k, rate in enumerate((9, 10, 11, 8.5, 9.5, 7))]
        x, y, h = road(at + mean[1] + 0.25 * w[3] * 0.4, float(np.clip(side + mean[0], -HALF + 0.35, HALF - 0.35)))
        eye = Vector((float(x) + w[0] * shake, float(y) + w[1] * shake, DECK + mean[2] + w[2] * shake))
        x, y, _ = road(at + mean[4], side + mean[3])
        q = (Vector((float(x), float(y), DECK + mean[5])) - eye).to_track_quat("-Z", "Y")
        q = q @ Euler((w[3] * shake * 0.4, w[4] * shake * 0.4, w[5] * shake * 0.7 - 0.10 * run["turn"][i] * 0.3)).to_quaternion()
        if before and before.dot(q) < 0:
            q.negate()
        before = q.copy()
        camera.location, camera.rotation_quaternion, camera.data.lens = eye, q, mean[6]
        camera.data.dof.focus_distance = max(1.2, (Vector((run["x"][i], run["y"][i], DECK + 0.8)) - eye).length - 0.8)
        camera.keyframe_insert("location", frame=f)
        camera.keyframe_insert("rotation_quaternion", frame=f)
        camera.data.keyframe_insert("lens", frame=f)
        x, y, _ = road(at + mean[1] * 0.6 + 1.5, side + mean[0] - 2.2)
        lamp.location = (float(x), float(y), DECK + 3.0)
        lamp.rotation_euler = (Vector((run["x"][i], run["y"][i], DECK + 0.8)) - lamp.location).to_track_quat("-Z", "Y").to_euler()
        fill.energy = glide([(-1, 90), (1.2, 90), (2.3, 210), (3.2, 170), (4.2, 25), (7, 15)], t)[0]
        lamp.keyframe_insert("location", frame=f)
        lamp.keyframe_insert("rotation_euler", frame=f)
        fill.keyframe_insert("energy", frame=f)
        camera.data.dof.keyframe_insert("focus_distance", frame=f)

    want = OPT.get("frames", f"0-{FRAMES - 1}")
    frames = [int(x) for x in want.split(",")] if "-" not in want else list(range(int(want.split("-")[0]), int(want.split("-")[1]) + 1))
    started = time.time()
    for f in frames:
        path = OUT / f"{f:04}.png"
        if path.exists() and "force" not in OPT:
            continue
        s.frame_set(f)
        water.show(f / FPS, np.array(camera.matrix_world.translation))
        s.render.filepath = str(path)
        ready = time.time()
        bpy.ops.render.render(write_still=True)
        print("TALE frame", f, round(time.time() - started, 1), "drawn in", round(time.time() - ready, 1), flush=True)


main()
