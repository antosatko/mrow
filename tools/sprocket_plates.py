"""Takes the armour of a tank out of a Sprocket blueprint, for a Blender script
to build a model on (`blender_t17.py`). Reads only the plates the player shaped,
none of Sprocket's own parts, and prints where the gun, ring and wheels are.

Usage: python3 tools/sprocket_plates.py <tank>.blueprint <plates>.json

The plates are sorted by what they move with: "hull", "turret" and "guns". Each
is {"points", "faces", "smooth"} in metres in the frame of its node, +X right,
+Y ahead and +Z up; the hull's own bottom is at height 0. "at" holds where the
turret stands on the hull and the gun's axis in the turret.
"""

import json
import math
import sys
from pathlib import Path


def times(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def frame(place):
    """A part's own frame, by Unity's order of turns (Z, X, Y), unscaled."""
    x, y, z = (math.radians(a) for a in place["rot"][:3])
    cx, sx, cy, sy, cz, sz = math.cos(x), math.sin(x), math.cos(y), math.sin(y), math.cos(z), math.sin(z)
    px, py, pz = place["pos"]
    return [
        [cy * cz + sy * sx * sz, sy * sx * cz - cy * sz, sy * cx, px],
        [cx * sz, cx * cz, -sx, py],
        [cy * sx * sz - sy * cz, sy * sz + cy * sx * cz, cy * cx, pz],
        [0, 0, 0, 1],
    ]


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    tank = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8-sig"))
    prints = {b["id"]: b["blueprint"] for b in tank["blueprints"]}
    meshes = {m["vuid"]: m["meshData"] for m in tank["meshes"]}
    things = {o["vuid"]: o for o in tank["objects"]}

    def above(thing):
        while thing := things.get(thing["pvuid"]):
            yield thing

    def world(thing):
        # A part's scale is its own: what hangs on it does not take it on.
        parent = things.get(thing["pvuid"])
        return times(world(parent), frame(thing["transform"])) if parent else frame(thing["transform"])

    plated = lambda thing: "structureBlueprintVuid" in thing  # noqa: E731
    cannons = [o for o in things.values() if "cannonBlueprintVuid" in o]
    cannon = max(cannons, key=lambda o: prints[o["cannonBlueprintVuid"]]["caliber"])
    *shield, turret, hull = [o for o in above(cannon) if plated(o)][:3]
    # The gun hangs on its shield, or both on the trunnions.
    axis = things[(shield or [cannon])[0]["pvuid"]]
    guns, ring = (shield or [axis])[0], things[turret["pvuid"]]
    spot = lambda thing: [row[3] for row in world(thing)][:3]  # noqa: E731
    origin = {"hull": [0, 0, 0], "turret": spot(turret), "guns": [0, *spot(axis)[1:]]}

    out = {"at": {}, "hull": [], "turret": [], "guns": []}
    for thing in filter(plated, things.values()):
        line = [thing, *above(thing)]
        if "ringBlueprintVuid" in things.get(thing["pvuid"], {}) and thing not in (turret, guns):
            continue  # The floor of the turret's basket.
        node = next((name for part in line for name, node in (("guns", guns), ("turret", turret), ("hull", hull)) if part is node), "hull")
        data = meshes[prints[thing["structureBlueprintVuid"]]["bodyMeshVuid"]]
        place, scale = world(thing), thing["transform"]["scale"]
        flat = data["mesh"]["vertices"]
        points = []
        for i in range(0, len(flat), 3):
            own = [flat[i + k] * scale[k] for k in range(3)] + [1]
            x, y, z = (sum(place[r][k] * own[k] for k in range(4)) - origin[node][r] for r in range(3))
            points.append([round(x, 4), round(z, 4), round(y, 4)])
        out[node].append({"points": points, "faces": [f["v"] for f in data["mesh"]["faces"]], "smooth": data["smoothAngle"]})
    place = lambda a, b: [round(p - q, 4) for p, q in zip((a[0], a[2], a[1]), (b[0], b[2], b[1]))]  # noqa: E731
    out["at"] = {"turret": place(origin["turret"], origin["hull"]), "guns": place(origin["guns"], origin["turret"])}
    Path(sys.argv[2]).write_text(json.dumps(out, separators=(",", ":")) + "\n")

    print("turret, guns:", out["at"])
    gun = prints[cannon["cannonBlueprintVuid"]]
    print(f"{gun['caliber']} mm from {place(spot(cannon), origin['guns'])} of its axis:", [s for x in gun["segments"] for s in x["segments"]])
    for thing in things.values():
        for key in ("wheelBlueprintVuid", "sharedWheelBlueprintVuid"):
            if key in thing:
                row = prints.get(thing.get("wheelMountArrayBlueprintVuid"), {})
                wheel = prints[thing[key]]
                print("wheel", place(spot(thing), [0, 0, 0]), "across", wheel["diameter"], "count", row.get("count", 1), "gap", row.get("spacing"))


if __name__ == "__main__":
    main()
