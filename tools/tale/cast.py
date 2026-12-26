"""Everyone the hero meets, each a vehicle: raiders, the ghost, the tank and its spotter, the train and the gunship."""

from kit import *


def wheeled(path, axle, radius, stands, keep=()):
    """A game vehicle on its four wheels; its origin is on the ground."""
    root = link(bpy.data.objects.new(Path(path).stem, None))
    body, kept = model(path, keep=("1-wheel", *keep))
    wheel = next(o for k, o in kept.items() if k.startswith("1-wheel"))
    body.parent, body.location = root, (0, 0, stands)
    spins = []
    for side, end in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
        hub = link(bpy.data.objects.new("hub", None))
        hub.parent, hub.location = root, (side * axle[0], end * axle[1], radius)
        spin = link(bpy.data.objects.new("wheel", wheel.data))
        spin.parent, spin.scale = hub, (radius,) * 3
        spin.rotation_euler = (0, 0, math.pi if side < 0 else 0)
        spins.append((hub, spin))
    bpy.data.objects.remove(wheel)
    return root, body, spins, {k: o for k, o in kept.items() if not k.startswith("1-wheel")}


truck = lambda: wheeled("vehicles/truck.glb", (0.92, 1.6), 0.38, 1.02)
buggy = lambda: wheeled("vehicles/buggy.glb", (0.86, 1.22), 0.40, 0.78)
rally = lambda: wheeled("vehicles/rally.glb", (0.87, 1.18), 0.32, 0.80)


def glow_on(o, colour, power):
    """Lets a part of a model shine."""
    m = material(f"{o.name}-glow", lambda n: n.add("ShaderNodeEmission", {0: rgba(*colour), 1: power}).outputs[0])
    o.data = o.data.copy()
    o.data.materials.clear()
    o.data.materials.append(m)


def ghost():
    """The swamp's ghost, its light the colour of drowned things."""
    root, body, spins, parts = wheeled("vehicles/ghost.glb", (0.72, 1.25), 0.33, 0.80, keep=("6-glow", "7-headlight"))
    for o in parts.values():
        glow_on(o, (0.30, 1.0, 0.62), 22.0)
    for side in (-1, 1):
        l = lamp("SPOT", (side * 0.53, 1.75, 0.86), 1500, (0.45, 1.0, 0.70), 0.08, (side * 0.7, 20, 0.2), 50, 0.8)
        l.parent = root
    l = lamp("POINT", (0, 0.2, 0.35), 90, (0.30, 1.0, 0.62), 0.6)
    l.parent = root
    return root


def tracked(path, wheels, wheel, front, rear, track, thick, links, turret=0.0):
    """A tank on its tracks: links laid round its wheels as a belt."""
    root, kept = model(path, keep=("link", "turret", "guns"))
    shoe = next(o for k, o in kept.items() if k.startswith("link"))
    tower = next(o for k, o in kept.items() if k.startswith("turret"))
    gun = next(o for k, o in kept.items() if k.startswith("guns"))
    gun.location, gun.parent = gun.location - tower.location, tower
    tower.rotation_mode = "XYZ"
    tower.rotation_euler = (0, 0, turret)
    # The belt round circles, front one first and then underneath to the rear.
    circles = [(front[0], front[1], front[2])] + [(y, wheel + thick, wheel) for y in wheels] + [(rear[0], rear[1], rear[2])]
    points = []
    for y, z, r in circles:
        a = np.linspace(0, 2 * np.pi, 60, endpoint=False)
        points.append(np.c_[y + (r + thick * 0.3) * np.cos(a), z + (r + thick * 0.3) * np.sin(a)])
    p = np.concatenate(points)
    # Its convex hull, taut.
    p = p[np.lexsort((p[:, 1], p[:, 0]))]
    cross = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    hull = []
    for run in (p, p[::-1]):
        half = []
        for q in run:
            while len(half) > 1 and cross(half[-2], half[-1], q) <= 0:
                half.pop()
            half.append(q)
        hull += half[:-1]
    hull = np.array([*hull, hull[0]])
    along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(hull, axis=0), axis=1))]
    for k in range(links):
        at = along[-1] * k / links
        y, z = np.interp(at, along, hull[:, 0]), np.interp(at, along, hull[:, 1])
        y2, z2 = np.interp((at + 0.05) % along[-1], along, hull[:, 0]), np.interp((at + 0.05) % along[-1], along, hull[:, 1])
        for side in (-1, 1):
            o = link(shoe.copy())
            o.parent, o.rotation_mode = root, "XYZ"
            o.location, o.rotation_euler = (side * track, y, z), (math.atan2(z2 - z, y2 - y) + math.pi * 0, 0, 0)
    bpy.data.objects.remove(shoe)
    return root, tower


def tank(turret=0.0):
    return tracked("hunters/tank.glb", (1.545, 0.391, -0.763, -1.917), 0.41, (2.313, 0.848, 0.275), (-2.754, 0.665, 0.30), 1.07, 0.06, 74, turret)


def spotter(turret=0.0):
    return tracked("hunters/mu6.glb", (1.085, 0.679, 0.288, -0.118, -0.509, -0.915), 0.15, (1.792, 0.623, 0.275), (-1.574, 0.326, 0.175), 0.80, 0.035, 85, turret)


def gunship():
    """The bird; its rotors keep turning about their masts."""
    root, kept = model("hunters/heli.glb", keep=("rotor", "tail-rotor"))
    return root, kept
