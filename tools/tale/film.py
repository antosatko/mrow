"""Draws a shot of the trailer: film.py -- SHOT OUT [scale=0.33] [samples=12] [frames=0-99 | 3,40] [force=1]

Frames already in OUT are kept, so a stopped render can go on."""

import importlib
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from take import *

# In the order of the film: where each is built, and how many frames it lasts.
# A bar of the music is 52 frames. The sea road, 156 frames before the flight,
# has a script of its own.
SHOTS = {
    "meadow": ("opening", 220), "farm": ("opening", 104), "lighthouse": ("opening", 208),
    "swamp": ("meetings", 156), "first_shot": ("meetings", 104), "knight": ("meetings", 156),
    "dragon": ("battle", 156), "bird": ("battle", 156),
    "chase": ("fight", 104), "falling_bird": ("fight", 52), "leap": ("fight", 160),
    "flight": ("ending", 152), "pier": ("ending", 156), "title": ("ending", 156),
}


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    shot, out, opt = args[0], Path(args[1]), dict(a.split("=", 1) for a in args[2:])
    where, count = SHOTS[shot]
    s = reset(samples=int(opt.get("samples", 12)))
    # Even sizes, as video wants them.
    scale = float(opt.get("scale", 0.33))
    s.render.resolution_x, s.render.resolution_y = (2 * round(n * scale / 2) for n in (1920, 804))
    take = Take(count)
    begun = time.time()
    getattr(importlib.import_module(where), shot)(take)
    for o in take.keyed:
        ease_out(o)
    s.frame_start, s.frame_end = 0, count - 1
    out.mkdir(parents=True, exist_ok=True)
    print("TALE", shot, "built", round(time.time() - begun, 1), flush=True)
    want = opt.get("frames", f"0-{count - 1}")
    frames = [int(x) for x in want.split(",")] if "-" not in want else range(int(want.split("-")[0]), int(want.split("-")[1]) + 1)
    for f in frames:
        path = out / f"{shot}-{f:04}.png"
        if path.exists() and "force" not in opt:
            continue
        s.frame_set(f)
        for effect in take.effects:
            effect(f / FPS, np.array(s.camera.matrix_world.translation))
        s.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
    print("TALE", shot, "done", round(time.time() - begun, 1), flush=True)


main()
