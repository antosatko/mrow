"""Body sides and tails for the car editor (`blender_parts.py`): the sides
between the planes y -0.46 and 0.77, the tails from there back."""

import bpy

from blender_bodywork import curve, disc, rounded
from blender_kit import carve, solid
from blender_parts_kit import ARCH, AXLE, HUB, X, block, body, bolt_row, both, flow, louvres, new, note, pair, panel, round_lamp, slab
from blender_vehicles import handle, plate

GAP = [(0.766, 0.16), (0.766, -0.53), (-0.456, -0.53), (-0.456, 0.16)]


def bare_back(part, y=-1.85):
    """What a missing bumper leaves to see: a dark sill and two irons."""
    part.box("dark", (0, y + 0.008, -0.36), (1.16, 0.03, 0.16), 0.012)
    pair(part, "iron", 0.42, y - 0.004, -0.33, (0.07, 0.03, 0.09), 0.006)
    # Mudflaps behind the wheels.
    pair(part, "rubber", 0.7, -1.58, -0.6, (0.2, 0.012, 0.2), 0.003)


def sides_hatch():
    """The stock hatchback's: plain doors with a black moulding."""
    part = new("sides-hatch")
    skin = body(part, -0.46, 0.77)
    skin.both("dark", GAP)
    skin.both("plastic", [(0.75, -0.2), (-0.44, -0.2)], width=0.055, thick=0.012)
    skin.both("accent", [(0.75, -0.196), (-0.44, -0.196)], width=0.009, thick=0.0135)
    both(lambda side: handle(part, "plastic", side, 0.808, -0.3, 0.07))
    return part


def sides_sport():
    """Creased doors with vents and a scoop before the rear wheel."""
    part = new("sides-sport")

    def shape(y, half):
        w = 0.828
        return [(w - 0.075, -0.62), (w - 0.035, -0.585), (w - 0.012, -0.42), (w - 0.045, -0.14), (w - 0.035, -0.07), (w - 0.002, -0.025), (w - 0.012, 0.0), (w - 0.06, 0.165), *half[8:]]

    skin = body(part, -0.46, 0.77, step=0.1, ease=0.24, width=lambda y: 0.828, shape=shape)
    skin.both("dark", GAP)

    def flank(side):
        out = (side, 0, 0)
        # The scoop, a wedge let into the door's rear edge.
        part.hull("dark", [(side * x, y, z) for x, y, z in ((0.829, -0.43, -0.12), (0.829, -0.43, -0.36), (0.812, -0.2, -0.17), (0.812, -0.2, -0.32), (0.77, -0.43, -0.12), (0.77, -0.43, -0.36), (0.77, -0.2, -0.17), (0.77, -0.2, -0.32))], 0.003)
        for i in range(4):
            part.box("paint", (side * 0.826, -0.36 + i * 0.012, -0.16 - i * 0.052), (0.02, 0.13 - i * 0.01, 0.01), 0.003, (0, side * 0.5, 0))
        part.hull("paint", [(side * x, y, z) for x, y, z in ((0.838, -0.43, -0.1), (0.838, -0.43, -0.118), (0.81, -0.16, -0.155), (0.81, -0.16, -0.17), (0.79, -0.43, -0.1), (0.79, -0.16, -0.155))], 0.003)
        # Gills behind the front wheel.
        for i in range(4):
            y = 0.7 - i * 0.045
            part.box("dark", (side * 0.803, y, -0.2 - i * 0.01), (0.03, 0.022, 0.2 - i * 0.02), 0.004, (0.25, 0, 0), segments=1)
        # A flush handle.
        part.box("dark", (side * 0.8, -0.3, 0.075), (0.035, 0.15, 0.034), 0.008)
        part.box("paint", (side * 0.806, -0.285, 0.08), (0.03, 0.1, 0.018), 0.005)
        part.lathe("chrome", (side * 0.808, -0.39, 0.075), out, [(0, 0.012), (0.004, 0.012), (0.005, 0.004)], 12)
        part.box("accent", (side * 0.8, 0.35, -0.05), (0.03, 0.12, 0.016), 0.003)

    both(flank)
    return part


def sides_woody():
    """Doors panelled in walnut and framed in ash, like an old estate car."""
    part = new("sides-woody")
    skin = body(part, -0.46, 0.77)
    skin.both("dark", GAP)
    for i in range(5):
        skin.both("wood", [(0.71, 0.035 - i * 0.093), (-0.41, 0.035 - i * 0.093)], width=0.089, thick=0.006)
    rail = {"width": 0.05, "thick": 0.018}
    skin.both("ash", [(0.755, 0.1), (-0.445, 0.1)], **rail)
    skin.both("ash", [(0.755, -0.405), (-0.445, -0.405)], **rail)
    for y in (0.73, 0.335, -0.02, -0.42):
        skin.both("ash", [(y, 0.08), (y, -0.385)], **{**rail, "thick": 0.0165})
    skin.both("chrome", [(0.75, -0.46), (-0.44, -0.46)], width=0.016, thick=0.008)

    def flank(side):
        # Brass screws where the frames meet, and a chrome handle.
        for y in (0.73, 0.335, -0.02, -0.42):
            for z in (0.1, -0.405):
                at, normal = skin.hit((side * 0.8, y, z), (-side, 0, 0))
                part.lathe("tan", at + normal * 0.017, normal, [(0, 0.008), (0.003, 0.007), (0.004, 0)], 8)
        part.box("chrome", (side * 0.822, -0.3, 0.06), (0.012, 0.05, 0.03), 0.004)
        part.rod("chrome", (side * 0.836, -0.37, 0.06), (side * 0.836, -0.24, 0.06), 0.009, 0.007, 10)

    both(flank)
    return part


def sides_stripped():
    """Doors with nothing left in them: a hole, tubes and a net."""
    part = new("sides-stripped")
    hole = rounded([(0.62, -0.06), (0.56, -0.4), (-0.2, -0.4), (-0.33, -0.28), (-0.33, -0.06)], 0.07)
    skin = body(part, -0.46, 0.77, cuts=[_prism(hole, side, 0.5) for side in (-1, 1)])
    skin.both("dark", GAP)

    def flank(side):
        out = (side, 0, 0)
        # A bent rim round the hole.
        rim = [(side * 0.806, y, z) for y, z in hole[:: 2]]
        part.cable("bare", [*rim, rim[0]], 0.009, 6, 2)
        # Side bars of the cage, seen through it.
        for a, b in (((0.7, -0.08), (-0.4, -0.36)), ((0.7, -0.37), (-0.4, -0.1)), ((0.7, -0.24), (-0.4, -0.24))):
            part.rod("bare", (side * 0.735, *a), (side * 0.735, *b), 0.021, sides=12)
        part.lathe("bare", (side * 0.735, 0.142, -0.222), out, [(-0.01, 0.05), (0.026, 0.05), (0.03, 0.04)], 6)
        # The net, hooked on by its corners.
        for i in range(6):
            part.box("strap", (side * 0.785, 0.5 - i * 0.13, -0.225), (0.004, 0.022, 0.34), 0, segments=1)
        for i in range(3):
            part.box("strap", (side * 0.788, 0.12, -0.13 - i * 0.095), (0.004, 0.84, 0.022), 0, segments=1)
        # Lightening holes with dished rims.
        for y, z, r in ((0.68, 0.06, 0.028), (0.55, 0.05, 0.034), (0.4, 0.05, 0.034), (0.25, 0.05, 0.034), (0.1, 0.05, 0.034), (-0.05, 0.05, 0.034), (0.5, -0.475, 0.026), (0.3, -0.475, 0.026), (0.1, -0.475, 0.026), (-0.1, -0.475, 0.026), (-0.3, -0.475, 0.026), (0.69, -0.2, 0.026), (0.69, -0.35, 0.026), (-0.4, -0.12, 0.024), (-0.4, -0.3, 0.024)):
            at, normal = skin.hit((side, y, z), (-side, 0, 0))
            part.lathe("bare", at, normal, [(-0.01, r * 1.25), (0.003, r * 1.2), (0.004, r * 1.05), (0.002, r), (0.002, 0)], 18, smooth=50)
            part.lathe("dark", at, normal, [(-0.005, r * 0.98), (0.0035, r * 0.98)], 18)
        part.box("web", (side * 0.812, -0.3, 0.07), (0.008, 0.13, 0.026), 0.002)
        bolt_row(part, "iron", (side * 0.812, -0.35, 0.07), (side * 0.812, -0.25, 0.07), 2, out, 0.008)

    both(flank)
    return part


def _prism(outline, side, inner):
    return solid(outline, 0, *sorted((side * inner, side * 1.1)))


def sides_plated():
    """Doors of thick steel, riveted on in slabs."""
    part = new("sides-plated")
    skin = body(part, -0.46, 0.77, surface="worn")
    slabs = [
        [(0.74, 0.12), (0.76, -0.03), (0.72, -0.3), (0.62, -0.53), (0.27, -0.53), (0.27, 0.12)],
        [(0.255, 0.12), (0.255, -0.53), (-0.36, -0.53), (-0.44, -0.4), (-0.44, 0.02), (-0.4, 0.03), (-0.2, 0.03), (-0.17, 0.12)],
    ]

    def flank(side):
        out = (side, 0, 0)
        for outline in slabs:
            panel(part, "worn", outline, 0, *sorted((side * 0.74, side * 0.832)), 0.005)
        for a, b, count in (((0.7, 0.09), (0.31, 0.09), 6), ((0.6, -0.5), (0.31, -0.5), 5), ((0.3, 0.03), (0.3, -0.44), 6), ((0.72, 0.03), (0.69, -0.28), 4), ((0.225, 0.09), (-0.14, 0.09), 5), ((0.225, -0.5), (-0.33, -0.5), 7), ((0.225, 0.03), (0.225, -0.44), 6), ((-0.41, -0.02), (-0.41, -0.38), 5)):
            bolt_row(part, "iron", (side * 0.832, *a), (side * 0.832, *b), count, out, 0.0105)
        # A cross brace, hinges and a drop latch.
        part.beams("worn", [((side * 0.834, 0.66, -0.22), (side * 0.834, 0.33, -0.06), 0.045, 0.012, out), ((side * 0.834, 0.56, -0.43), (side * 0.834, 0.33, -0.3), 0.045, 0.012, out)])
        for z in (0.0, -0.38):
            part.rod("iron", (side * 0.834, 0.262, z - 0.045), (side * 0.834, 0.262, z + 0.045), 0.013, sides=10)
            part.box("iron", (side * 0.833, 0.2, z), (0.012, 0.11, 0.04), 0.003)
        part.box("iron", (side * 0.812, -0.3, 0.075), (0.012, 0.17, 0.05), 0.004)
        part.rod("steel", (side * 0.828, -0.37, 0.075), (side * 0.828, -0.23, 0.075), 0.009, sides=8)
        # A shooting port with its cover swung shut.
        part.lathe("worn", (side * 0.83, 0.02, -0.12), out, [(0, 0.06), (0.012, 0.058), (0.012, 0)], 20, 0.002)
        part.box("iron", (side * 0.839, 0.02, -0.055), (0.012, 0.03, 0.05), 0.003)

    both(flank)
    skin.both("dark", [(0.766, 0.16), (0.766, -0.6)])
    return part


def hatch():
    """The stock hatchback's: tail lamps of three colours, stacked."""
    part = new("tail-hatch")
    skin = body(
        part, -1.85, -0.46, extra=(-1.74,),
        width=curve([(-1.85, 0.74), (-1.74, 0.79), (-1.2, 0.815)]),
        top=curve([(-1.85, 0.13), (-1.72, 0.187), (-0.46, 0.17)]),
        sill=curve([(-1.85, -0.5), (-1.5, -0.62)]),
    )
    bare_back(part)

    def flank(side):
        for z, tall, colour in ((0.08, 0.075, "amber"), (-0.01, 0.1, "red"), (-0.09, 0.05, "lens")):
            part.box(colour, (side * 0.64, -1.85, z), (0.24, 0.05, tall), 0.008)
        part.box("dark", (side * 0.64, -1.838, 0.0), (0.262, 0.045, 0.27), 0.01)
        note(part, "tail lamps", side, 0.64, -1.88, -0.01, 0.24, 0.1)

    both(flank)
    skin.both("plastic", [(-0.47, -0.2), (-1.55, -0.2)], width=0.055, thick=0.012)
    skin.line("dark", [(0, -1.08, 0.04), (0, -1.08, 0.13), (0, -1.21, 0.13), (0, -1.21, 0.04)], (-1, 0, 0), closed=True)
    plate(part, -1.872, 0.0, -1)
    part.box("chrome", (-0.4, -1.868, 0.13), (0.2, 0.008, 0.026), 0.003)
    return part


def boot(part, skin, half=0.6, low=-0.17):
    """The gap round a boot lid on the tail's face."""
    skin.line("dark", [(-half, 0, 0.13), (-half + 0.03, 0, low), (half - 0.03, 0, low), (half, 0, 0.13)], (0, 1, 0))


def retro():
    """Swelling wings, tucked in below, with little round lamps."""
    part = new("tail-retro")
    skin = body(
        part, -1.85, -0.46, extra=(-1.62, -1.7, -1.77, -1.81), shoulder=0.065, crown=0.035, crease=-0.08,
        width=flow([(-1.85, 0.75), (-1.8, 0.785), (-1.7, 0.8), (-1.45, 0.812), (-1.0, 0.815)]),
        top=curve([(-1.85, 0.135), (-1.75, 0.165), (-0.6, 0.17)]),
        tuck=curve([(-1.85, 0.22), (-1.7, 0.11), (-1.5, 0.05)]),
        sill=flow([(-1.85, -0.42), (-1.78, -0.5), (-1.6, -0.6), (-1.4, -0.62)]),
    )
    part.box("dark", (0, -1.845, -0.33), (1.0, 0.03, 0.12), 0.012)
    pair(part, "iron", 0.42, -1.853, -0.31, (0.07, 0.03, 0.08), 0.006)
    pair(part, "rubber", 0.7, -1.58, -0.6, (0.2, 0.012, 0.2), 0.003)

    def flank(side):
        # A long blister over the wheel runs back into the lamps.
        blister = part.lathe("paint", (side * 0.68, -0.72, -0.045), (0, -1, 0.0), [(0, 0.02), (0.06, 0.075), (0.2, 0.125), (0.4, 0.152), (0.65, 0.156), (0.9, 0.142), (1.05, 0.122), (1.1, 0.108), (1.11, 0.09)], 28, smooth=70)
        bpy.context.view_layer.objects.active = blister
        carve(blister, disc(-AXLE, HUB, ARCH, *sorted((side * 0.5, side * 1.1))), part.names.index("dark"))
        for z, r, colour, kind in ((0.035, 0.04, "red", "tail lamps"), (-0.055, 0.04, "red", "tail lamps"), (-0.132, 0.026, "amber", None)):
            round_lamp(part, side, 0.665, -1.876, z, r, colour, kind=kind, facing=-1, deep=0.07, sides=20)
        part.box("chrome", (side * 0.35, -1.853, -0.16), (0.5, 0.012, 0.014), 0.004)
        skin.line("chrome", [(0, -0.47, -0.01), (0, -0.74, -0.01)], (-side, 0, 0), width=0.016, thick=0.007)

    both(flank)
    boot(part, skin, 0.52, -0.14)
    plate(part, -1.868, -0.03, -1)
    # The plate's lamp and a turning handle.
    part.box("chrome", (0, -1.862, 0.06), (0.2, 0.03, 0.02), 0.008)
    part.rod("chrome", (0, -1.85, 0.1), (0, -1.875, 0.1), 0.014, sides=12)
    part.box("chrome", (0, -1.876, 0.1), (0.08, 0.01, 0.016), 0.004)
    part.lathe("dark", (0.815, -1.1, 0.02), X, [(-0.03, 0.05), (0.008, 0.05)], 24)
    part.lathe("chrome", (0.815, -1.1, 0.02), X, [(-0.03, 0.044), (0.014, 0.042), (0.018, 0.02), (0.018, 0)], 24)
    return part


def sport():
    """One strip of light from side to side over a sharply creased tail."""
    part = new("tail-sport")

    def shape(y, half):
        w, t = half[3][0] + 0.013, half[7][1] + 0.004
        return [(w - 0.09, half[0][1]), (w - 0.05, half[0][1] + 0.04), (w - 0.012, -0.36), (w - 0.035, -0.14), (w - 0.028, -0.07), (w, -0.025), (w - 0.012, 0.0), (w - 0.055, t - 0.006), *half[8:]]

    skin = body(
        part, -1.85, -0.46, extra=(-1.76, -1.82), ease=0.24, shape=shape,
        width=curve([(-1.85, 0.77), (-1.8, 0.8), (-1.5, 0.815)]),
        top=curve([(-1.85, 0.16), (-1.8, 0.178), (-0.6, 0.17)]),
        sill=curve([(-1.85, -0.46), (-1.5, -0.62)]),
    )
    bare_back(part)
    # The strip.
    block(part, "black", [(0.775, -1.79, 0.125), (0.775, -1.79, 0.015), (0.74, -1.862, 0.12), (0.74, -1.862, 0.02)], 0.006)
    part.box("red", (0, -1.86, 0.07), (0.84, 0.016, 0.066), 0.005)
    pair(part, "red", 0.545, -1.86, 0.07, (0.23, 0.02, 0.07), 0.005)
    pair(part, "amber", 0.695, -1.857, 0.07, (0.056, 0.02, 0.07), 0.005)
    for i in range(19):
        part.box("black", (-0.72 + i * 0.08, -1.8712, 0.07), (0.005, 0.004, 0.072), 0, segments=1)
    for side in (-1, 1):
        note(part, "tail lamps", side, 0.545, -1.876, 0.07, 0.23, 0.07)
    # Below it a folded panel, the plate, and vents behind the wheels.
    block(part, "paint", [(0.74, -1.84, 0.012), (0.74, -1.862, 0.004), (0.74, -1.84, -0.03)], 0.003)
    plate(part, -1.866, -0.09, -1)
    part.box("chrome", (0.5, -1.856, -0.06), (0.16, 0.012, 0.022), 0.003)
    for side in (-1, 1):
        louvres(part, "paint", (side * 0.62, -1.846, -0.13), 0.2, 0.09, 4, (0, -1, 0))
        for i in range(3):
            part.hull("dark", [(side * x, y - i * 0.035, z) for x in (0.76, skin_x(skin, side, -1.6, -0.2) + 0.002) for y, z in ((-1.6, -0.1), (-1.585, -0.1), (-1.63, -0.27), (-1.615, -0.27))], 0)
        skin.line("dark", [(0, -1.08, 0.04), (0, -1.08, 0.12), (0, -1.2, 0.12), (0, -1.2, 0.04)], (-side, 0, 0), closed=True)
    return part


def skin_x(skin, side, y, z):
    """How far out the skin stands at a spot seen from the side."""
    return abs(skin.hit((side, y, z), (-side, 0, 0))[0].x)


def utility():
    """Flat steel with truck lamps, made to be dented and bent straight."""
    part = new("tail-utility")

    def shape(y, half):
        w, t = half[3][0], half[7][1] + 0.004
        return [(w - 0.02, half[0][1]), (w - 0.004, half[0][1] + 0.02), (w, -0.3), (w, -0.07), (w, -0.05), (w, t - 0.05), (w - 0.006, t - 0.02), (w - 0.025, t - 0.002), *half[8:]]

    skin = body(
        part, -1.85, -0.46, extra=(-1.8,), step=0.2, shape=shape, width=lambda y: 0.815, top=lambda y: 0.17, crown=0.02,
        sill=curve([(-1.85, -0.52), (-1.5, -0.62)]),
    )
    bare_back(part)
    # Pressed ribs along the flank, and capped corners.
    for z in (0.09, 0.02, -0.05):
        skin.both("paint", [(-0.55, z), (-1.72, z)], width=0.026, thick=0.009)

    def flank(side):
        block_ = [(side * x, y, z) for z in (-0.5, 0.14) for x, y in ((0.7, -1.855), (0.822, -1.855), (0.822, -1.77), (0.7, -1.77))]
        part.hull("black", block_, 0.006)
        for z, r, colour, kind in ((0.075, 0.042, "red", "tail lamps"), (-0.025, 0.042, "amber", None), (-0.125, 0.042, "lens", None)):
            part.lathe("rubber", (side * 0.635, -1.846, z), (0, -1, 0), [(0, 0.05), (0.02, 0.05), (0.024, 0.044)], 20)
            round_lamp(part, side, 0.635, -1.882, z, r, colour, bezel="black", kind=kind, facing=-1, deep=0.03, sides=20)
        bolt_row(part, "steel", (side * 0.763, -1.856, 0.1), (side * 0.763, -1.856, -0.42), 5, (0, -1, 0), 0.01)
        # Strap hinges at the foot of the drop gate, and its pins.
        part.box("black", (side * 0.32, -1.857, -0.14), (0.05, 0.012, 0.13), 0.003)
        part.rod("black", (side * 0.27, -1.862, -0.205), (side * 0.37, -1.862, -0.205), 0.013, sides=10)
        part.box("steel", (side * 0.545, -1.856, 0.09), (0.05, 0.016, 0.03), 0.004)
        part.cable("steel", [(side * 0.545, -1.862, 0.08), (side * 0.53, -1.868, 0.02), (side * 0.5, -1.862, 0.05)], 0.004, 5, 3)

    both(flank)
    boot(part, skin, 0.57, -0.19)
    for z in (0.075, -0.115):
        part.box("paint", (0, -1.853, z), (0.8, 0.012, 0.022), 0.005)
    plate(part, -1.862, -0.02, -1)
    part.lathe("black", (-0.815, -1.0, 0.03), (-1, 0, 0), [(-0.02, 0.045), (0.02, 0.045), (0.028, 0.036), (0.028, 0)], 18, 0.002)
    return part


def plated():
    """Welded and riveted plate, with the lamps behind bars."""
    part = new("tail-plated")

    def shape(y, half):
        w, t = half[3][0], half[7][1] + 0.004
        return [(w - 0.09, half[0][1]), (w - 0.07, half[0][1] + 0.03), (w - 0.015, -0.3), (w, -0.07), (w, -0.05), (w - 0.004, t - 0.08), (w - 0.008, t - 0.04), (w - 0.03, t - 0.004), *half[8:]]

    body(
        part, -1.85, -0.46, surface="worn", extra=(-1.7,), step=0.25, shape=shape, crown=0.02, crease=-0.05,
        width=curve([(-1.85, 0.71), (-1.7, 0.805), (-0.6, 0.815)]), top=curve([(-1.85, 0.15), (-1.7, 0.17), (-0.6, 0.17)]),
        sill=curve([(-1.85, -0.46), (-1.45, -0.62)]),
    )
    bare_back(part)

    def flank(side):
        out = (side, 0, 0)
        plate_ = [(-0.49, 0.12), (-0.49, -0.44), (-0.7, -0.52), (-0.78, -0.36), (-0.9, -0.16), (-1.1, -0.055), (-1.3, -0.055), (-1.5, -0.17), (-1.6, -0.36), (-1.68, -0.4), (-1.68, 0.12)]
        panel(part, "worn", plate_, 0, *sorted((side * 0.75, side * 0.83)), 0.005)
        for a, b, count in (((-0.55, 0.09), (-1.62, 0.09), 11), ((-0.53, 0.02), (-0.53, -0.4), 5), ((-1.64, 0.02), (-1.64, -0.34), 4)):
            bolt_row(part, "iron", (side * 0.83, *a), (side * 0.83, *b), count, out, 0.011)
        # Lamps in a box of plate.
        frame = [(side * x, z) for x, z in ((0.47, 0.115), (0.71, 0.115), (0.71, -0.115), (0.47, -0.115))]
        panel(part, "worn", frame, 1, -1.89, -1.78, 0.005, cuts=[slab((side * 0.59, -1.88, 0), (0.19, 0.08, 0.18))])
        for x, colour, wide in ((0.558, "red", 0.115), (0.651, "amber", 0.06)):
            part.box(colour, (side * x, -1.846, 0), (wide, 0.03, 0.165), 0.006)
        note(part, "tail lamps", side, 0.558, -1.866, 0, 0.115, 0.165)
        for z in (-0.05, 0.0, 0.05):
            part.rod("iron", (side * 0.485, -1.882, z), (side * 0.695, -1.882, z), 0.007, sides=6)
        # Tow eyes.
        part.box("iron", (side * 0.32, -1.86, -0.24), (0.1, 0.02, 0.09), 0.004)
        part.ring("iron", (side * 0.32, -1.85, -0.25), X, 0.034, 0.011, 16, 6)

    both(flank)
    part.box("worn", (0, -1.853, -0.04), (0.88, 0.016, 0.3), 0.005)
    bolt_row(part, "iron", (-0.41, -1.861, 0.09), (0.41, -1.861, 0.09), 8, (0, -1, 0), 0.0095)
    bolt_row(part, "iron", (-0.41, -1.861, -0.17), (0.41, -1.861, -0.17), 8, (0, -1, 0), 0.0095)
    plate(part, -1.868, -0.02, -1)
    return part


SIDES = {"hatch": sides_hatch, "sport": sides_sport, "woody": sides_woody, "stripped": sides_stripped, "plated": sides_plated}
TAILS = {"hatch": hatch, "retro": retro, "sport": sport, "utility": utility, "plated": plated}
