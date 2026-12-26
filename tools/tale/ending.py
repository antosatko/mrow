"""The end of the trailer: the Spires from the air, the pier, and the title."""

from cast import *
from hero import Hero
from meetings import NIGHT
from spires import *
from water import Water


def flight(shot, gate=True):
    """The whole of it at last, and the hero one small light on the road."""
    mood(fog={"density": 0.0022, "height": 24.0})
    sky()
    sea_road()
    crowns = spires(gate)
    forest(crowns)
    if gate:
        waterfalls(crowns)
    sea()
    lanterns()
    hero = Hero(4)
    x, y, h = road(196, 0.6)
    hero.body.location, hero.body.rotation_quaternion = (x, y, DECK + 0.05 + hero.STANDS), Euler((0, 0, h)).to_quaternion()
    look((24, 118, 30), (-6, 262, 27), 24)
    scene().view_settings.exposure = 1.1


def pier(shot):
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
    post, kept = model("props/sea-lantern.glb", keep=())
    store(post)
    for i in range(4):
        side = -1 if i % 2 else 1
        again(post, (side * 3.75, 6 + 11 * i, 1.95), 0 if side < 0 else math.pi)
        lamp("POINT", (side * 2.9, 6 + 11 * i, 4.6), 130, (1.0, 0.55, 0.22), 0.12)
    for path, at, yaw, light, target in (
        ("ships/president-masaryk.glb", (-34, 112, -0.4), 1.20, (-27, 108, 10.4), (16, 84, 0)),
        ("ships/omd.glb", (36, 104, -0.2), -0.9, (32, 101, 7.2), (12, 82, 0)),
        ("ships/omd.glb", (86, 215, -0.2), -1.4, (82, 212, 7.0), (20, 150, 0)),
    ):
        o, _ = model(path)
        place(o, at, yaw)
        light, target = Vector(light), Vector(target)
        beam(light, target, (target - light).length * 1.15, 3.6, (0.82, 0.90, 1.0), 1.5)
        lamp("SPOT", light, 900000, (0.82, 0.90, 1.0), 0.2, target, 7.5, 0.4)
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
    for s in (-1, 1):
        g, = props("serpent-pillar")
        again(g, (s * 3.3, 25, 2.0), 0 if s > 0 else math.pi, 1.25)
    hero = Hero(4)
    hero.body.location, hero.body.rotation_quaternion = (0.4, 15.5, 1.98 + hero.STANDS), Euler((0, 0, 0.04)).to_quaternion()
    look((-2.3, 4.0, 4.1), (3.2, 60, 5.6), 29, focus=12, stop=8.0)
    scene().view_settings.exposure = 1.5


def title(shot):
    """The name, as tall as the rocks, and the road goes on behind it."""
    flight(shot, gate=False)
    curve = bpy.data.curves.new("title", "FONT")
    curve.body, curve.align_x, curve.align_y = "MROW", "CENTER", "BOTTOM"
    curve.font = bpy.data.fonts.load("C:/Windows/Fonts/georgiab.ttf")
    curve.size, curve.extrude, curve.bevel_depth, curve.space_character = 62, 5.0, 0.5, 1.10
    o = link(bpy.data.objects.new("title", curve))
    o.data.materials.append(rock_material())
    o.location, o.rotation_euler = (-14, 330, -1), (math.pi / 2, 0, 0)
    look((1, 150, 15), (-14, 330, 27), 25)
