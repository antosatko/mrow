"""The end of the trailer: the Spires from the air, the pier, and the title."""

from cast import *
from battle import *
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
        return Vector((at.x * 0.6 + k[0], at.y + k[1], DECK + k[2])), Vector((float(x), float(y), DECK + k[4] - 2.0)), k[5], None

    take.operator(lambda t: film(t)[0], lambda t: film(t)[1], 24, hand=1.0, lag=0.25, stop=8.0, focus=lambda t: 40.0)
    scene().view_settings.exposure = 1.1


def pier_land():
    """The end of the road: a pier in a black sea."""
    night(0.56, 0.0042)
    sea()
    timber, _ = model("props/pier.glb")
    for k in range(3):
        o = timber if k == 0 else link(timber.copy())
        place(o, (0, -74 + 40 * k, 1.9), math.pi / 2)
    head, _ = model("props/pier-head.glb")
    place(head, (0, 46, 1.9), math.pi / 2)
    pillar, = props("serpent-pillar")
    for s in (-1, 1):
        again(pillar, (s * 3.3, 25, 2.0), 0 if s > 0 else math.pi, 1.25)


def lanterns_out(take, out):
    """Four lanterns, the far one first; each goes out at its time in `out`."""
    post, _ = model("props/sea-lantern.glb")
    store(post)
    for i in range(4):
        side = -1 if i % 2 else 1
        o = again(post, (side * 3.75, 6 + 11 * i, 1.95), 0 if side < 0 else math.pi)
        o.data = o.data.copy()
        end = out[3 - i]
        burns = lambda t: 1.0 + 0.10 * waver(t, 6, i) if t < end - 0.13 else (0.6 if (t * 23) % 1 < 0.5 else 0.1) if t < end else 0.0
        for k, m in enumerate(o.data.materials):
            if m.name.startswith("glass"):
                glass = material(f"flame-{i}", lambda n: n.add("ShaderNodeEmission", {0: rgba(1.0, 0.50, 0.16), 1: 26.0}).outputs[0])
                o.data.materials[k] = glass
                socket = next(n for n in glass.node_tree.nodes if n.type == "EMISSION").inputs[1]
                take.value(socket, "default_value", lambda t: 26.0 * burns(t), glass.node_tree)
        l = lamp("POINT", (side * 2.9, 6 + 11 * i, 4.6), 130, (1.0, 0.55, 0.22), 0.12)
        take.value(l.data, "energy", lambda t: 130 * burns(t))


ON_DECK = lambda x, y: 0 * x + 1.96 + 0.010 * np.sin(y * 21)


def pier(take):
    """There is no more road. It calls once more."""
    pier_land()
    lanterns_out(take, [99] * 4)
    hero = Hero(4)
    calls = 1.5, 1.917
    run = Run(lambda s: (0.45 + 0 * s, s), ON_DECK, lambda t: 5.4 * max(0.0, 1 - t / 1.05) ** 0.8, 13.6, take.length, alive=0.5)
    take.drive(hero, run)
    take.lights(hero, lambda t: (1.0 if t < 1.12 else 0.0) + blink(t, calls, 0.20))
    lamp("AREA", (4.5, 9.0, 8.0), 160, (0.45, 0.62, 1.0), 3.0, (0.4, 17, 2.5))
    take.operator(lambda t: Vector((-1.15, 5.2 + 0.18 * t, 3.75)), lambda t: Vector((0.15, 22.0, 3.45)), 38, hand=0.5, lag=0.3, stop=8.0, focus=lambda t: 11.0)
    scene().view_settings.exposure = 1.6


def eyes(take, how, at, wide, power=5.5):
    """Two lights deep under the water. `how(t)` gives how bright and how open they are."""
    glow = rgba(0.42, 1.0, 0.70)
    for side in (-1, 1):
        def build(n):
            uv = n.add("ShaderNodeAttribute", attribute_name="card").outputs["Vector"]
            ripple = n.noise(n.add("ShaderNodeNewGeometry").outputs["Position"], 0.35, 4.0)
            far = n.math("ADD", n.vec("LENGTH", uv, out=1), n.math("MULTIPLY", n.math("SUBTRACT", ripple, 0.5), 0.45))
            near = n.math("MAXIMUM", n.math("SUBTRACT", 1.0, far), 0.0)
            both = n.add("ShaderNodeAddShader")
            n.set(both.inputs[0], n.add("ShaderNodeBsdfTransparent").outputs[0])
            n.set(both.inputs[1], n.add("ShaderNodeEmission", {0: glow, 1: n.math("MULTIPLY", n.math("POWER", near, 1.7), n.add("ShaderNodeValue").outputs[0])}).outputs[0])
            return both.outputs[0]
        m = material("eye", build, fog=False)
        a = np.linspace(-1, 1, 40)
        u, v = np.meshgrid(a, a, indexing="ij")
        o = mesh("eye", np.c_[u.ravel(), v.ravel(), 0 * u.ravel()], grid_faces(40, 40), m)
        o.data.attributes.new("card", "FLOAT_VECTOR", "POINT").data.foreach_set("vector", np.c_[u.ravel(), v.ravel(), 0 * u.ravel()].astype(np.float32).ravel())
        socket = next(n for n in m.node_tree.nodes if n.type == "VALUE").outputs[0]
        take.value(socket, "default_value", lambda t: power * how(t)[0], m.node_tree)
        place_ = Vector((at[0] + side * wide / 2, at[1], 1.5))
        for f in take.every():
            o.location, o.scale = place_, (wide * 0.36, max(0.02, wide * 0.62 * how(f / FPS)[1]), 1)
            o.keyframe_insert("scale", frame=f)
        ease_out(o)
        l = lamp("POINT", place_ + Vector((0, 0, 3.5)), 0, (0.42, 1.0, 0.70), 2.0)
        take.value(l.data, "energy", lambda t: 26000 * how(t)[0] * how(t)[1])


def answer(take):
    """The lanterns die, and it is answered."""
    pier_land()
    lanterns_out(take, [0.25, 0.667, 1.083, 1.5])
    hero = Hero(4)
    first, second = 2.083, 2.75
    # At the second light it shrinks back.
    take.stand(hero, (0.45, 16.6, 1.96), 0.0, move=lambda t: (-0.05 if t > second else 0.0, 0.02 if first < t else 0.0, 0.0), idle=1.0)
    take.lights(hero, lambda t: 0.0)

    def how(t):
        once = blink(t, [first], 0.36)
        k = max(0.0, t - second)
        return max(once * 0.8, min(1.0, k * 5)), 0.62 if t < second else 0.35 + 0.65 * (1 - math.exp(-6 * k))

    eyes(take, how, (0.0, 72.0), 46.0, 9.0)
    # The sea lifts with it.
    a = np.linspace(-1, 1, 120)
    u, v = np.meshgrid(a, a, indexing="ij")
    dome = 5.0 * np.clip(1 - u**2 - v**2, 0, 1) ** 1.5 - 0.6
    p = np.c_[u.ravel() * 60 - 3, v.ravel() * 26 + 122, dome.ravel()]
    p[:, 2] += 0.35 * fbm(p * 0.2, 4, 3)
    o = mesh("swell", p, grid_faces(120, 120), bpy.data.materials["water"])
    o.data.attributes.new("foam", "FLOAT", "POINT").data.foreach_set("value", np.zeros(len(p), np.float32))
    take.key(o, lambda t: ((0, 0, -6.0 + 6.5 * float(np.clip((t - first) / 1.7, 0, 1)) ** 1.5), Euler((0, 0, 0))))
    lamp("AREA", (4.5, 9.0, 8.0), 90, (0.45, 0.62, 1.0), 3.0, (0.4, 17, 2.5))
    # From above, so that it is as small as it is.
    take.operator(lambda t: Vector((-2.5, -17 - 0.5 * t, 19.0 + 0.5 * t)), lambda t: Vector((0.0, 42.0, 2.0)), 31, hand=0.5, lag=0.3, stop=8.0, focus=lambda t: 45.0, jolts=[(second, 0.9)])
    scene().view_settings.exposure = 1.6


def title(take):
    """The name stands in the black sea, with that light behind it."""
    night(0.52, 0.0035)
    sea()
    curve = bpy.data.curves.new("title", "FONT")
    curve.body, curve.align_x, curve.align_y = "MROW", "CENTER", "BOTTOM"
    curve.font = bpy.data.fonts.load("C:/Windows/Fonts/georgiab.ttf")
    curve.size, curve.extrude, curve.bevel_depth, curve.space_character = 26, 2.6, 0.30, 1.12
    o = link(bpy.data.objects.new("title", curve))
    o.data.materials.append(rock_material())
    o.location, o.rotation_euler = (0, 130, -1.2), (math.pi / 2, 0, 0)
    pulse = lambda t: 0.62 + 0.38 * math.exp(-2.2 * t) + 0.05 * waver(t, 0.8, 2)
    eyes(take, lambda t: (pulse(t), 1.0), (0, 172.0), 46.0, 5.0)
    back = lamp("AREA", (0, 190, 16), 0, (0.42, 1.0, 0.70), 60, (0, 60, 6))
    take.value(back.data, "energy", lambda t: 420000 * pulse(t))
    front = lamp("AREA", (-46, 30, 34), 0, (0.62, 0.78, 1.0), 14, (0, 130, 12))
    strike = lambda t: math.exp(-t * 5) + 0.7 * math.exp(-(t - 0.16) * 6) * (t > 0.16)
    take.value(front.data, "energy", lambda t: 34000 + 900000 * strike(t))
    take.operator(lambda t: Vector((0.0, 20 + 1.3 * t, 7.0)), lambda t: Vector((0, 130, 8.5)), 36, hand=0.3, lag=0.4, stop=8.0, focus=lambda t: 105.0, jolts=[(0, 1.0)])
    scene().view_settings.exposure = 0.7
