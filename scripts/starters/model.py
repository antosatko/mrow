"""Look at a model: put a .glb ahead of the car and photograph it all round.

    tools/mrow.py run model.py props/crate.glb 6     (path in assets/, metres away)
"""

import math
import sys

from mrow_game import connect

model = sys.argv[1] if len(sys.argv) > 1 else "worlds/start.glb"
away = float(sys.argv[2]) if len(sys.argv) > 2 else 12

game = connect()
game.teleport("meadow")
game.call("mrow.hold", {"on": True})
car = game.car()
x, _, z = (at + 40 * way for at, way in zip(car["pos"], car["forward"]))
y = game.ground(x, z)["height"]
thing = game.spawn(model=model, at=[x, y, z])
try:
    for turn in (0, 90, 180, 270):
        angle = math.radians(turn)
        eye = [x + away * math.sin(angle), y + away * 0.4, z + away * math.cos(angle)]
        eye[1] = max(eye[1], game.ground(eye[0], eye[2])["height"] + 0.5)
        game.call("mrow.camera", {"at": eye, "look": [x, y + away * 0.1, z]})
        print(game.shot(settle=3 if turn == 0 else 0.5))
    print("errors:", game.log(r" ERROR ", 5) or "none")
finally:
    game.call("mrow.despawn", {"id": thing})
    game.call("mrow.camera")
    game.call("mrow.hold", {"on": False})
