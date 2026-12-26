"""Noses for the car editor: bonnet, front wings, grille and headlamps, from
the plane y 0.77 forward (`blender_parts.py`)."""

from blender_bodywork import curve, rounded
from blender_parts_kit import X, Y, Z, block, body, bolt_row, both, flow, louvres, new, note, pair, panel, round_lamp, slab, square_lamp

COWL = 0.21  # how far the cabin stands on a nose


def bare_front(part, y=1.8, wide=1.1):
    """What a missing bumper leaves to see: the lower opening and two irons."""
    part.box("dark", (0, y - 0.008, -0.38), (wide, 0.03, 0.2), 0.012)
    for i in range(4):
        part.box("plastic", (0, y + 0.004, -0.45 + i * 0.047), (wide - 0.04, 0.012, 0.012), 0.003, segments=1)
    pair(part, "iron", 0.42, y + 0.004, -0.3, (0.07, 0.03, 0.09), 0.006)


def hatch():
    """The stock hatchback's: a square lamp each side of a red-rimmed grille."""
    part = new("nose-hatch")
    skin = body(
        part, 0.77, 1.8, extra=(1.74,),
        width=curve([(1.0, 0.815), (1.6, 0.785), (1.8, 0.74)]),
        top=curve([(0.9, 0.17), (1.55, 0.085), (1.74, 0.045), (1.8, 0.0)]),
        sill=curve([(1.45, -0.62), (1.8, -0.55)]),
    )
    bare_front(part)

    def flank(side):
        part.box("dark", (side * 0.565, 1.795, -0.09), (0.29, 0.05, 0.17), 0.01)
        part.box("chrome", (side * 0.565, 1.805, -0.09), (0.265, 0.05, 0.148), 0.012)
        part.box("lens", (side * 0.565, 1.822, -0.09), (0.245, 0.03, 0.13), 0.014, segments=3)
        part.rod("lens", (side * 0.565, 1.83, -0.09), (side * 0.565, 1.843, -0.09), 0.045, 0.03, sides=20)
        note(part, "headlamps", side, 0.565, 1.848, -0.09, 0.245, 0.13)
        part.hull("amber", [(side * x, y, z) for z in (-0.16, -0.03) for x, y in ((0.715, 1.81), (0.715, 1.74), (0.765, 1.795), (0.798, 1.69), (0.765, 1.69))], 0.006)

    both(flank)
    skin.both("plastic", [(1.52, -0.2), (0.775, -0.2)], width=0.055, thick=0.012)
    skin.ribbon("dark", [(-0.7, 1.72), (-0.725, 1.0), (0.725, 1.0), (0.7, 1.72)], closed=True)
    for x in (-0.3, 0.3):
        skin.ribbon("paint", [(x, 1.68), (x * 1.25, 1.05)], width=0.02, thick=0.004)
    part.box("dark", (0, 1.795, -0.09), (0.84, 0.045, 0.17), 0.008)
    for i in range(6):
        part.box("plastic", (0, 1.818, -0.155 + i * 0.026), (0.82, 0.016, 0.01), 0.003)
    for z in (-0.172, -0.007):
        part.box("accent", (0, 1.823, z), (0.84, 0.012, 0.008), 0.002)
    part.lathe("chrome", (0, 1.822, -0.09), Y, [(0, 0.045), (0.012, 0.045), (0.014, 0.036), (0.01, 0.034)], 24)
    part.box("chrome", (0.28, 1.83, -0.055), (0.09, 0.008, 0.03), 0.003)
    return part


def retro():
    """Round lamps on soft wings, and a tall chrome grille."""
    part = new("nose-retro")
    skin = body(
        part, 0.77, 1.8, hold=COWL, extra=(1.58, 1.65, 1.7, 1.74, 1.77, 1.79), crown=0.035, shoulder=0.13, tuck=0.06, crease=-0.12,
        width=flow([(1.0, 0.815), (1.5, 0.8), (1.68, 0.76), (1.76, 0.7), (1.8, 0.6)]),
        top=flow([(1.0, 0.17), (1.35, 0.155), (1.58, 0.12), (1.7, 0.07), (1.77, 0.0), (1.8, -0.06)]),
        sill=curve([(1.45, -0.62), (1.7, -0.58), (1.8, -0.5)]),
    )
    bare_front(part, 1.8, 0.9)

    def flank(side):
        # The wing swells into the lamp's bucket.
        part.lathe("paint", (side * 0.59, 1.12, 0.03), (0, 1, -0.075), [(0, 0.03), (0.08, 0.075), (0.25, 0.115), (0.45, 0.13), (0.62, 0.132), (0.66, 0.126), (0.67, 0.1)], 28, smooth=70)
        round_lamp(part, side, 0.59, 1.806, -0.02, 0.098, kind="headlamps", sides=28)
        part.lathe("chrome", (side * 0.59, 1.775, -0.166), Y, [(0, 0.035), (0.028, 0.035), (0.03, 0.028)], 16)
        part.lathe("amber", (side * 0.59, 1.8, -0.166), Y, [(0, 0.028), (0.012, 0.022), (0.02, 0)], 16, smooth=60)
        # Whiskers from the grille to the lamps.
        for z in (-0.14, -0.09):
            part.rod("chrome", (side * 0.2, 1.806, z), (side * 0.46, 1.797, z), 0.008, 0.005, 8)
        skin.line("chrome", [(0, 1.46, -0.03), (0, 0.79, -0.01)], (-side, 0, 0), width=0.016, thick=0.007)

    both(flank)
    arch = [(-0.17, -0.19), (0.17, -0.19), (0.225, 0.0), (0.16, 0.06), (0, 0.082), (-0.16, 0.06), (-0.225, 0.0)]
    inner = [(x * 0.86, -0.065 + (z + 0.065) * 0.84) for x, z in arch]
    panel(part, "chrome", rounded(arch, 0.05), 1, 1.7, 1.83, 0.01)
    panel(part, "dark", rounded(inner, 0.04), 1, 1.8, 1.833, 0.0)
    for i in range(9):
        x = -0.152 + i * 0.038
        part.box("chrome", (x, 1.833, -0.058), (0.012, 0.016, 0.205 - abs(x) * 0.25), 0.004)
    part.lathe("accent", (0, 1.815, 0.055), Y, [(0, 0.032), (0.026, 0.032), (0.03, 0.02), (0.03, 0)], 18)
    # Bonnet: a gap that rounds with the nose, and louvres by its edges.
    skin.ribbon("dark", [(-0.38, 1.7), (-0.43, 1.45), (-0.46, 1.0), (0.46, 1.0), (0.43, 1.45), (0.38, 1.7), (0.2, 1.74), (-0.2, 1.74)], closed=True)
    skin.ribbon("chrome", [(0, 1.76), (0, 1.69)], width=0.02, thick=0.01)
    return part


def wedge():
    """Low and sharp, with slits for lamps."""
    part = new("nose-wedge")
    skin = body(
        part, 0.77, 1.8, hold=COWL, extra=(1.05, 1.12, 1.66, 1.75), ease=0.2, crown=0.012, shoulder=0.035, tuck=0.03, crease=-0.13,
        width=curve([(1.0, 0.815), (1.55, 0.805), (1.8, 0.775)]),
        top=flow([(0.98, 0.17), (1.05, 0.142), (1.13, 0.107), (1.66, 0.045), (1.76, 0.015), (1.8, -0.045)]),
        sill=curve([(1.5, -0.62), (1.8, -0.58)]),
    )
    bare_front(part, 1.8, 1.2)
    # A black band across the front, sharp-edged, holding the lamps.
    block(part, "black", [(0.76, 1.77, -0.075), (0.76, 1.77, -0.185), (0.7, 1.822, -0.085), (0.7, 1.822, -0.18), (0.795, 1.68, -0.085), (0.795, 1.68, -0.17)], 0.004)
    block(part, "paint", [(0.79, 1.7, -0.035), (0.74, 1.835, -0.06), (0.74, 1.835, -0.072), (0.79, 1.7, -0.072), (0.3, 1.845, -0.06), (0.3, 1.845, -0.072), (0.5, 1.7, -0.02)], 0.004)

    def flank(side):
        for x, wide in ((0.4, 0.13), (0.56, 0.17)):
            part.hull("lens", [(side * (x + s * wide / 2), y, z) for s in (-1, 1) for y, z in ((1.8, -0.155), (1.8, -0.095), (1.832, -0.15), (1.828, -0.1))], 0.005)
        note(part, "headlamps", side, 0.49, 1.838, -0.125, 0.31, 0.06)
        part.hull("amber", [(side * x, y, z) for z in (-0.155, -0.1) for x, y in ((0.67, 1.825), (0.715, 1.822), (0.785, 1.74), (0.79, 1.7), (0.7, 1.75))], 0.004)
        # Ducts let into the bonnet, and gills behind the wheel.
        z = skin.top(side * 0.48, 1.35)
        part.hull("dark", [(side * x, y, skin.top(side * 0.48, y) + 0.0015 - down) for down in (0, 0.012) for x, y in ((0.47, 1.18), (0.49, 1.18), (0.42, 1.5), (0.56, 1.5))], 0)
        part.hull("paint", [(side * x, y, z + up) for x, y, up in ((0.41, 1.5, -0.03), (0.57, 1.5, -0.03), (0.415, 1.5, 0.004), (0.565, 1.5, 0.004), (0.42, 1.56, -0.03), (0.56, 1.56, -0.03))], 0.003)
        # Seams of the lids that hide spare lamps.
        skin.ribbon("dark", [(side * 0.34, 1.6), (side * 0.7, 1.6), (side * 0.68, 1.73), (side * 0.34, 1.735)], closed=True)

    both(flank)
    for i in range(4):
        part.box("plastic", (0, 1.823, -0.165 + i * 0.024), (0.6, 0.012, 0.007), 0.002, segments=1)
    skin.ribbon("dark", [(-0.74, 1.57), (-0.75, 1.03), (0.75, 1.03), (0.74, 1.57)], closed=True)
    skin.both("dark", [(1.62, -0.075), (0.8, -0.045)], width=0.012)
    for i in range(3):
        part.box("dark", (0, 1.06 + i * 0.03, skin.top(0, 1.06 + i * 0.03)), (0.9, 0.014, 0.008), 0.002)
    return part


def muscle():
    """A tall, wide mouth with the lamps in it, and scoops on the bonnet."""
    part = new("nose-muscle")
    skin = body(
        part, 0.77, 1.8, hold=COWL, extra=(1.7, 1.76), crown=0.02, shoulder=0.05, tuck=0.045, crease=0.0,
        width=curve([(1.0, 0.82), (1.6, 0.815), (1.8, 0.79)]),
        top=curve([(1.0, 0.175), (1.6, 0.165), (1.76, 0.15), (1.8, 0.13)]),
        sill=curve([(1.45, -0.62), (1.8, -0.54)]),
        cuts=[slab((0, 1.8, -0.055), (1.44, 0.14, 0.26))],
    )
    bare_front(part)
    # A brow that leans out over the mouth, and its frame.
    block(part, "paint", [(0.79, 1.66, 0.15), (0.79, 1.66, 0.07), (0.77, 1.835, 0.128), (0.77, 1.845, 0.08), (0.4, 1.845, 0.135), (0.4, 1.7, 0.165)], 0.012)
    block(part, "paint", [(0.785, 1.7, -0.175), (0.785, 1.7, -0.2), (0.75, 1.825, -0.18), (0.75, 1.82, -0.2)], 0.006)
    pair(part, "chrome", 0.73, 1.8, -0.05, (0.014, 0.05, 0.25), 0.004)
    for z in (0.072, -0.172):
        part.box("chrome", (0, 1.822, z), (1.47, 0.014, 0.012), 0.003)
    for i in range(9):
        part.box("plastic", (0, 1.775, -0.145 + i * 0.024), (1.44, 0.02, 0.008), 0.002, segments=1)
    for x in (-0.24, 0.0, 0.24):
        part.box("plastic", (x, 1.778, -0.05), (0.01, 0.026, 0.23), 0.002, segments=1)
    part.box("accent", (0.12, 1.79, -0.05), (0.12, 0.014, 0.035), 0.004)
    part.box("chrome", (0.12, 1.787, -0.05), (0.14, 0.014, 0.05), 0.004)

    def flank(side):
        for x in (0.45, 0.61):
            round_lamp(part, side, x, 1.812, -0.05, 0.066, kind="headlamps", deep=0.06)
        part.box("amber", (side * 0.813, 1.68, -0.05), (0.014, 0.09, 0.05), 0.005)
        # The bulge, open in front.
        rise = [(0.33, 1.02, 0.17), (0.6, 1.02, 0.15), (0.33, 1.6, 0.14), (0.62, 1.6, 0.13), (0.36, 1.2, 0.235), (0.56, 1.2, 0.23), (0.36, 1.58, 0.262), (0.57, 1.58, 0.255)]
        part.hull("paint", [(side * x, y, z) for x, y, z in rise], 0.018)
        part.hull("dark", [(side * x, y, z) for y in (1.5, 1.6035) for x, z in ((0.365, 0.195), (0.575, 0.19), (0.375, 0.245), (0.56, 0.238))], 0.004)
        for x in (0.42, 0.47, 0.52):
            part.box("iron", (side * x, 1.603, 0.217), (0.006, 0.01, 0.046), 0)
        skin.line("dark", [(side * 0.7, 1.74, 0), (side * 0.72, 1.0, 0)], (0, 0, -1))
        part.lathe("chrome", (side * 0.64, 1.7, skin.top(side * 0.64, 1.7)), Z, [(0, 0.02), (0.006, 0.02), (0.008, 0.009), (0.02, 0.009)], 12)

    both(flank)
    skin.ribbon("dark", [(-0.72, 1.0), (0.72, 1.0)])
    skin.both("paint", [(1.5, 0.0), (0.79, -0.01)], width=0.03, thick=0.006)
    return part


def offroad():
    """Upright, with a slotted grille between flat, lower wings."""
    part = new("nose-offroad")
    top = curve([(1.0, 0.185), (1.7, 0.175), (1.8, 0.16)])

    def shape(y, half):
        w = 0.815
        return [(w - 0.03, -0.62), (w - 0.005, -0.58), (w, -0.3), (w, -0.07), (w, 0.0), (w, 0.03), (w - 0.012, 0.045), (0.6, 0.055), (0.575, top(y) - 0.012), (0.545, top(y))]

    skin = body(part, 0.77, 1.8, hold=COWL, extra=(1.0, 1.76), ease=0.2, crown=0.012, width=lambda y: 0.815, top=top, sill=curve([(1.5, -0.62), (1.8, -0.55)]), shape=shape)
    bare_front(part)
    # The grille panel: slots pressed in a painted sheet.
    slots = [slab((x * 0.082, 1.83, -0.03), (0.042, 0.06, 0.2)) for x in range(-3, 4)]
    panel(part, "paint", rounded([(-0.59, -0.19), (0.59, -0.19), (0.59, 0.09), (0.55, 0.155), (-0.55, 0.155), (-0.59, 0.09)], 0.03), 1, 1.77, 1.832, 0.008, cuts=slots)
    for x in range(-3, 4):
        part.box("iron", (x * 0.082, 1.806, -0.03), (0.036, 0.004, 0.19), 0)

    def flank(side):
        round_lamp(part, side, 0.45, 1.843, -0.02, 0.092, bezel="black", kind="headlamps", deep=0.045, sides=28)
        part.box("black", (side * 0.71, 1.8, -0.04), (0.15, 0.03, 0.09), 0.008)
        part.lathe("amber", (side * 0.71, 1.812, -0.04), Y, [(0, 0.034), (0.012, 0.03), (0.02, 0)], 18, smooth=60)
        # Rubber catches hold the bonnet down.
        for y in (1.18, 1.62):
            part.box("iron", (side * 0.598, y, 0.09), (0.02, 0.05, 0.03), 0.004)
            part.box("rubber", (side * 0.598, y, 0.135), (0.02, 0.026, 0.09), 0.005, (0, side * -0.25, 0))
            part.box("iron", (side * 0.572, y, 0.185), (0.05, 0.045, 0.014), 0.004)
        # The wing's lip, with a tread plate to stand on.
        part.box("black", (side * 0.71, 1.38, 0.056), (0.17, 0.62, 0.012), 0.003)
        for i in range(8):
            part.box("steel", (side * 0.71, 1.12 + i * 0.075, 0.064), (0.13, 0.018, 0.008), 0.002, (0, 0, side * (0.5 if i % 2 else -0.5)), segments=1)
        part.rod("black", (side * 0.78, 1.7, 0.04), (side * 0.78, 1.7, 0.2), 0.007, sides=6)
        part.ball("amber", (side * 0.78, 1.7, 0.21), 0.016, 5, 8)
        for i in range(5):
            part.box("dark", (side * 0.8155, 0.93 - i * 0.026, -0.03 - i * 0.004), (0.006, 0.012, 0.075), 0.001, segments=1)

    both(flank)
    skin.ribbon("dark", [(-0.52, 1.0), (0.52, 1.0)], width=0.01)
    for x in (-0.36, 0.36):
        part.box("black", (x, 1.02, 0.194), (0.05, 0.12, 0.012), 0.004)
        part.rod("black", (x - 0.03, 1.0, 0.2), (x + 0.03, 1.0, 0.2), 0.01, sides=8)
    return part


def rally():
    """A stubby works nose: four round lamps in a low pod, and vents."""
    part = new("nose-rally")
    skin = body(
        part, 0.77, 1.8, hold=COWL, extra=(1.6, 1.68, 1.74, 1.78), crown=0.02, shoulder=0.07, tuck=0.035, crease=-0.04,
        width=flow([(1.0, 0.815), (1.55, 0.815), (1.72, 0.78), (1.8, 0.7)]),
        top=flow([(1.0, 0.17), (1.5, 0.12), (1.66, 0.09), (1.76, 0.03), (1.8, -0.02)]),
        sill=curve([(1.45, -0.62), (1.8, -0.54)]),
    )
    bare_front(part, 1.8, 1.2)
    # The pod, a painted tray with the lamps sunk into it.
    holes = [(x, -0.095) for x in (-0.48, -0.165, 0.165, 0.48)]
    outline = rounded([(-0.66, -0.2), (0.66, -0.2), (0.68, -0.08), (0.62, 0.02), (-0.62, 0.02), (-0.68, -0.08)], 0.06)
    panel(part, "paint", outline, 1, 1.7, 1.838, 0.016)
    for x, z in holes:
        part.lathe("dark", (x, 1.8, z), Y, [(0, 0.103), (0.04, 0.103), (0.043, 0.097), (0.026, 0.094), (0.026, 0)], 26)
        kind = "headlamps" if x > 0 else None
        round_lamp(part, 1 if x > 0 else -1, abs(x), 1.846, z, 0.084, kind=kind, deep=0.03, sides=26)
        for turn in (0.6, -0.6):
            part.box("plastic", (x, 1.847, z), (0.008, 0.004, 0.15), 0.001, (0, turn, 0), segments=1)
    part.box("accent", (0, 1.8395, -0.095), (0.05, 0.004, 0.15), 0)

    def flank(side):
        part.hull("amber", [(side * x, y, z) for z in (-0.075, -0.03) for x, y in ((0.712, 1.798), (0.762, 1.75), (0.796, 1.69), (0.7, 1.7))], 0.004)
        # Bonnet: hot air out by the wings, pins, and a strap.
        for i in range(6):
            y = 1.12 + i * 0.05
            part.box("dark", (side * 0.5, y, skin.top(side * 0.5, y) + 0.001), (0.3, 0.03, 0.01), 0.002, (-0.12, 0, 0), segments=1)
            part.box("paint", (side * 0.5, y + 0.02, skin.top(side * 0.5, y + 0.02) + 0.005), (0.3, 0.016, 0.008), 0.002, (0.45, 0, 0), segments=1)
        z = skin.top(side * 0.52, 1.6)
        part.lathe("chrome", (side * 0.52, 1.6, z), Z, [(-0.01, 0.026), (0.004, 0.026), (0.007, 0.011), (0.026, 0.01)], 14)
        part.ring("chrome", (side * 0.52, 1.6, z + 0.018), X, 0.014, 0.003, 10, 5)
        for i in range(3):
            part.box("dark", (side * 0.814, 0.93 - i * 0.05, -0.1), (0.008, 0.022, 0.15), 0.002, (0.35, 0, 0), segments=1)
        part.box("web", (side * 0.3, 1.8, 0.0), (0.03, 0.09, 0.006), 0.001, (-0.9, 0, 0), segments=1)

    both(flank)
    skin.ribbon("dark", [(-0.68, 1.69), (-0.73, 1.0), (0.73, 1.0), (0.68, 1.69)], closed=True)
    # A roof-fed scoop at the back of the bonnet, clear of the mount.
    block(part, "dark", [(0.2, 1.08, 0.18), (0.2, 1.04, 0.18), (0.17, 1.075, 0.225), (0.17, 1.03, 0.225)], 0.004)
    return part


def plated():
    """Armour plate over everything, the lamps looking out through bars."""
    part = new("nose-plated")

    def shape(y, half):
        w, t = half[3][0], half[7][1] + 0.004
        return [(w - 0.09, half[0][1]), (w - 0.07, half[0][1] + 0.03), (w - 0.015, -0.3), (w, -0.07), (w, -0.05), (w - 0.005, min(0.0, t - 0.07)), (w - 0.03, min(0.05, t - 0.05)), (w - 0.13, t - 0.012), (w - 0.18, t), (0.3, t + 0.004)]

    skin = body(
        part, 0.77, 1.8, hold=COWL, surface="worn", extra=(1.0, 1.6), step=0.2, ease=0.2, crown=0.008, shape=shape,
        width=curve([(1.0, 0.805), (1.6, 0.8), (1.8, 0.7)]),
        top=curve([(1.0, 0.17), (1.6, 0.145), (1.8, 0.03)]),
        sill=curve([(1.5, -0.62), (1.8, -0.55)]),
    )
    bare_front(part, 1.8, 0.96)
    # Glacis: a thick sloped plate, ribbed with splash rails.
    tilt = -0.52
    part.box("worn", (0, 1.712, 0.092), (1.0, 0.2, 0.02), 0.005, (tilt, 0, 0))
    part.box("worn", (0, 1.81, -0.09), (0.62, 0.028, 0.2), 0.006)
    louvres(part, "worn", (0, 1.823, -0.09), 0.5, 0.13, 4, (0, 1, 0), 0.7)
    for x in (-0.42, 0.42):
        bolt_row(part, "iron", (x, 1.65, 0.137), (x, 1.77, 0.069), 3, (0, 0.5, 0.86), 0.011)
    bolt_row(part, "iron", (-0.28, 1.826, 0.0), (0.28, 1.826, 0.0), 6, Y, 0.01)
    bolt_row(part, "iron", (-0.28, 1.826, -0.18), (0.28, 1.826, -0.18), 6, Y, 0.01)

    def flank(side):
        # A steel box round each lamp.
        frame = [(0.385, -0.185), (0.655, -0.185), (0.655, 0.015), (0.385, 0.015)]
        panel(part, "worn", [(side * x, z) for x, z in frame], 1, 1.72, 1.84, 0.006, cuts=[slab((side * 0.52, 1.83, -0.085), (0.22, 0.1, 0.15))])
        part.lathe("chrome", (side * 0.52, 1.782, -0.085), Y, [(0, 0.074), (0.012, 0.072), (0.014, 0.066)], 24)
        part.lathe("lens", (side * 0.52, 1.79, -0.085), Y, [(0, 0.067), (0.01, 0.045), (0.016, 0)], 24, smooth=60)
        note(part, "headlamps", side, 0.52, 1.811, -0.085, 0.134, 0.134)
        for i in range(4):
            part.box("iron", (side * (0.445 + i * 0.05), 1.836, -0.085), (0.01, 0.012, 0.16), 0.002, segments=1)
        # Wing plates, riveted on, with a step cut for the wheel.
        plate = [(0.8, -0.12), (0.8, 0.035), (1.58, 0.03), (1.72, -0.03), (1.72, -0.18), (1.56, -0.18), (1.5, -0.1), (1.3, -0.06), (1.02, -0.06), (0.86, -0.12)]
        panel(part, "worn", plate, 0, *sorted((side * 0.77, side * 0.822)), 0.004)
        bolt_row(part, "iron", (side * 0.822, 0.84, 0.012), (side * 0.822, 1.56, 0.008), 8, (side, 0, 0), 0.011)
        # Bonnet plates either side of the mount, a hinge along each.
        skin.line("worn", [(side * 0.47, 1.56, 0), (side * 0.47, 1.06, 0)], (0, 0, -1), width=0.24, thick=0.014)
        for y in (1.1, 1.31, 1.52):
            for x in (0.38, 0.56):
                z = skin.top(side * x, y)
                part.lathe("iron", (side * x, y, z + 0.01), Z, [(0, 0.012), (0.01, 0.012), (0.014, 0.006), (0.014, 0)], 6)
        part.cable("iron", [(side * 0.62, 1.5, 0.12), (side * 0.62, 1.49, 0.18), (side * 0.62, 1.41, 0.18), (side * 0.62, 1.4, 0.125)], 0.009, 6, 3)
        part.box("amber", (side * 0.71, 1.785, -0.03), (0.05, 0.03, 0.03), 0.004, (0, 0, side * -0.5))

    both(flank)
    skin.ribbon("dark", [(-0.32, 1.02), (0.32, 1.02)], width=0.01)
    for i in range(4):
        part.box("dark", (0, 1.045 + i * 0.02, skin.top(0, 1.045 + i * 0.02) + 0.001), (0.4, 0.009, 0.006), 0, segments=1)
    return part


NOSES = {"hatch": hatch, "retro": retro, "wedge": wedge, "muscle": muscle, "offroad": offroad, "rally": rally, "plated": plated}
