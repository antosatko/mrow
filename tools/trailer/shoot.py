"""Renders the trailer's shots with Blender's EEVEE, one PNG per frame, to
~/.cache/mrow-trailer/frames/<shot>/. Frames that exist are skipped, so a
stopped render goes on where it was; delete a shot's folder to redo it.

    blender -b --factory-startup -P tools/trailer/shoot.py -- <shot,...|all> [still=F,F,...] [scale=0.5] [samples=N] [from=F] [to=F]

`still` renders only those frames, to `look/`, for checking.
"""

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bpy  # noqa: E402

import stage  # noqa: E402

ARGS = sys.argv[sys.argv.index("--") + 1 :]
OPTIONS = dict(a.split("=", 1) for a in ARGS if "=" in a)


def shots():
    import importlib

    found = {}
    for name in ("shots_calm", "shots_hunt", "shots_war", "shots_night"):
        found.update(importlib.import_module(name).SHOTS)
    return found


def shoot(name, build):
    began = time.time()
    frames, effects, eyes = build()
    s = stage.scene()
    s.frame_start, s.frame_end = 1, frames
    if "scale" in OPTIONS:
        s.render.resolution_percentage = round(float(OPTIONS["scale"]) * 100)
    if "samples" in OPTIONS:
        s.eevee.taa_render_samples = int(OPTIONS["samples"])
    still = "still" in OPTIONS
    out = stage.CACHE / ("look" if still else "frames/" + name)
    out.mkdir(parents=True, exist_ok=True)
    wanted = [int(f) for f in OPTIONS["still"].split(",")] if still else range(int(OPTIONS.get("from", 1)), int(OPTIONS.get("to", frames)) + 1)
    print("BUILT", name, frames, "frames in", round(time.time() - began, 1), flush=True)
    for f in wanted:
        path = out / (f"{name}-{f:04}.png" if still else f"{f:04}.png")
        if path.exists() and not still:
            continue
        t = time.time()
        s.frame_set(f)
        for e in effects:
            e.update(f, eyes[min(f, len(eyes)) - 1])
        part = path.with_suffix(".part.png")
        s.render.filepath = str(part)
        bpy.ops.render.render(write_still=True)
        part.rename(path)
        print("FRAME", name, f, round(time.time() - t, 2), flush=True)
    print("DONE", name, flush=True)


SHOTS = shots()
for shot in SHOTS if ARGS[0] == "all" else ARGS[0].split(","):
    shoot(shot, SHOTS[shot])
