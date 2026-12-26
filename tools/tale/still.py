"""One frame of any shot: still.py -- MODULE SHOT OUT.png [scale] [samples]"""

import importlib
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from stage import *

name, shot, out, scale, samples = (sys.argv[sys.argv.index("--") + 1 :] + ["0.5", "32"])[:5]
begun = time.time()
s = reset(samples=int(samples))
s.render.resolution_percentage = int(100 * float(scale))
s.render.use_motion_blur = False
getattr(importlib.import_module(name), shot)(None)
s.frame_set(60)
built = time.time()
s.render.filepath = out
bpy.ops.render.render(write_still=True)
print("TALE", shot, "built", round(built - begun, 1), "drawn", round(time.time() - built, 1), flush=True)
