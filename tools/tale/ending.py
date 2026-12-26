"""The end of the trailer: the Spires from the air, the pier, and the title."""

from cast import *
from meetings import NIGHT
from spires import *
from take import *
from water import Water


def far_sea(gate=True):
    """The Spires as the sea road shot has them, without its shells."""
    mood(fog={"density": 0.0022, "height": 24.0})
    sky()
    sea_road()
    crowns = spires(gate)
    forest(crowns)
    if gate:
        waterfalls(crowns)
    sea()
    lanterns()


def along(side):
    return lambda s: road(s, side)[:2]


def flight(take):
    """The whole of it at last, and the hero one small light on the road."""
    far_sea()
    level = lambda x, y: 0 * x + DECK + 0.045
    run = take.drive(Hero(4), Run(along(0.6), level, lambda t: 27.0, 138.0, take.length))
    # From just behind the car, up and up, until it is lost among the rocks.
    keys = [(0, 1.5, -9.5, 2.2, 12.0, 5.0, 22), (1.6, 3.0, -15.0, 6.0, 12.0, 4.0, 22), (4.0, 9.0, -34.0, 17.0, 24.0, 9.0, 23), (6.5, 12.0, -60.0, 30.0, 44.0, 19.0, 24)]

    def film(t):
        k, at = glide(keys, t), run.at(t)[0]
        x, y, _ = road(np.interp(at.y, COURSE[2], COURSE[0]) + k[3])
        return Vector((at.x * 0.6 + k[0], at.y + k[1], DECK + k[2])), Vector((float(x), float(y), DECK + k[4])), k[5], None

    take.camera(film, shake=0.010)
    scene().view_settings.exposure = 1.1


def pier(take):
    """Lights search the water. It is not the ships they are afraid of."""
    mood(sun=(0.12, 1.0, 0.30), sky={**NIGHT, "low": (rgba(0.030, 0.045, 0.075), rgba(0.14, 0.20, 0.28)), "clear": 0.47}, fog={"density": 0.0045, "height": 14.0, "gold": rgba(0.16, 0.25, 0.34), "cool": rgba(0.040, 0.060, 0.090), "bright": 0.45, "base": 0.36})
    sky()
    sea()
    rng = np.random.default_rng(12)
    timber, _ = model("props/pier.glb")
    for k in range(3):
        o = timber if k == 0 else link(timber.copy())
        place(o, (0, -74 + 40 * k, 1.9), math.pi / 2)
    head, _ = model("props/pier-head.glb")
    place(head, (0, 46, 1.9), math.pi / 2)
    # One after another, from the far end, the lanterns go out.
    post, _ = model("props/sea-lantern.glb")
    store(post)
    for i in range(4):
        side = -1 if i % 2 else 1
        o = again(post, (side * 3.75, 6 + 11 * i, 1.95), 0 if side < 0 else math.pi)
        o.data = o.data.copy()
        out = 3.3 + 0.55 * (3 - i)
        burns = lambda t: 1.0 if t < out - 0.25 else (0.5 if (t * 17) % 1 < 0.5 else 0.05) if t < out else 0.0
        for k, m in enumerate(o.data.materials):
            if m.name.startswith("glass"):
                glass = material(f"flame-{i}", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.50, 0.16), 1: 26.0}).outputs[0])
                o.data.materials[k] = glass
                socket = next(n for n in glass.node_tree.nodes if n.type == "EMISSION").inputs[1]
                take.value(socket, "default_value", lambda t: 26.0 * burns(t), glass.node_tree)
        l = lamp("POINT", (side * 2.9, 6 + 11 * i, 4.6), 130, (1.0, 0.55, 0.22), 0.12)
        take.value(l.data, "energy", lambda t: 130 * burns(t))
    for path, at, yaw, light, target in (
        ("ships/president-masaryk.glb", (-34, 112, -0.4), 1.20, (-27, 108, 10.4), (-16, 62, 0)),
        ("ships/omd.glb", (36, 104, -0.2), -0.9, (32, 101, 7.2), (-14, 60, 0)),
        ("ships/omd.glb", (86, 215, -0.2), -1.4, (82, 212, 7.0), (20, 150, 0)),
    ):
        o, _ = model(path)
        place(o, at, yaw)
        light, target = Vector(light), Vector(target)
        # They search, each in its own way, then all find the same place.
        phase = at[0] * 0.1

        def seeks(t):
            w = 1 - min(1, max(0, (t - 2.2) / 1.1)) ** 0.5
            return target + Vector((26 * w * math.sin(t * 1.1 + phase), 16 * w * math.cos(t * 0.8 + phase), 0)) + Vector((-(t - 3.3) * 2.0, -(t - 3.3) * 2.2, 0)) * (t > 3.3)

        for o in (beam(light, target, (target - light).length * 1.15, 3.6, (0.82, 0.90, 1.0), 1.5), lamp("SPOT", light, 900000, (0.82, 0.90, 1.0), 0.2, target, 7.5, 0.4)):
            take.key(o, lambda t: (light, (seeks(t) - light).to_track_quat("-Z", "Y")))
        lamp("POINT", light, 900, (0.85, 0.92, 1.0), 0.3)
    # Something moves under the light: a long swell where there is no wind.
    a = np.linspace(-1, 1, 160)
    u, v = np.meshgrid(a, a, indexing="ij")
    lift = 3.4 * np.exp(-((v / 0.20) ** 2)) * np.clip(1 - u**2, 0, 1) ** 1.2 * (0.72 + 0.28 * np.cos(u * 11)) - 1.35
    p = np.c_[(u * 34).ravel() + 26, (v * 24 + 6 * np.sin(u * 2.4)).ravel() + 80, lift.ravel()]
    p[:, 2] += 0.35 * fbm(p * 0.22, 4, 3)
    o = mesh("swell", p, grid_faces(160, 160), bpy.data.materials["water"])
    foam = np.clip(lift.ravel() * 0.16, 0, 0.42) * (np.abs(v.ravel()) > 0.09)
    o.data.attributes.new("foam", "FLOAT", "POINT").data.foreach_set("value", foam.astype(np.float32))
    # It rises under the lights, and comes this way.
    take.key(o, lambda t: ((-54 + 2.2 * t, -12 - 3.0 * t, -2.6 + 2.8 * float(np.clip((t - 1.6) / 1.8, 0, 1)) - 2.0 * float(np.clip((t - 4.4) / 1.6, 0, 1))), Euler((0, 0, 0.10))))
    for s in (-1, 1):
        g, = props("serpent-pillar")
        again(g, (s * 3.3, 25, 2.0), 0 if s > 0 else math.pi, 1.25)
    hero = Hero(4)
    take.drive(hero, Run(lambda s: (0.4 + 0 * s, s), lambda x, y: 0 * x + 1.96 + 0.012 * np.sin(y * 21), lambda t: 3.4 * max(0.0, 1 - t / 3.0) ** 0.7, 9.6, take.length))
    take.key(hero.mount, lambda t: (hero.mount.location.copy(), Euler((0, 0, glide([(0, 0.0), (2.6, 0.0), (3.6, -0.42), (6.6, -0.16)], t)[0]))))
    # Its own lamps falter last.
    take.lights(hero, lambda t: 1.0 if t < 5.3 else (0.25 if (t * 15) % 1 < 0.5 else 0.9) if t < 5.9 else 0.12)
    keys = [(0, -2.6, 2.4, 4.5, 2.4, 60, 5.3, 28), (6.6, -1.9, 6.2, 3.7, 3.4, 60, 5.4, 31)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], 12), stop=8.0)
    scene().view_settings.exposure = 1.5


def title(take):
    """The name, as tall as the rocks, and the road goes on behind it."""
    far_sea(gate=False)
    level = lambda x, y: 0 * x + DECK + 0.045
    take.drive(Hero(4), Run(along(0.6), level, lambda t: 21.0, 172.0, take.length))
    curve = bpy.data.curves.new("title", "FONT")
    curve.body, curve.align_x, curve.align_y = "MROW", "CENTER", "BOTTOM"
    curve.font = bpy.data.fonts.load("C:/Windows/Fonts/georgiab.ttf")
    curve.size, curve.extrude, curve.bevel_depth, curve.space_character = 62, 5.0, 0.5, 1.10
    o = link(bpy.data.objects.new("title", curve))
    o.data.materials.append(rock_material())
    o.location, o.rotation_euler = (-14, 330, -1), (math.pi / 2, 0, 0)
    keys = [(0, 2.5, 140, 9.0, -14, 330, 24, 24), (6.6, 0.0, 166, 17.0, -14, 330, 28, 25)]
    take.camera(lambda t: ((k := glide(keys, t))[:3], k[3:6], k[6], None))
    scene().view_settings.exposure = 1.15
