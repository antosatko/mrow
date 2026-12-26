"""The two cabins without a glasshouse, for the car editor
(`blender_parts.py`): a roll cage with its interior on show, and a bunker."""

import math

from mathutils import Vector

from blender_bodywork import rounded
from blender_parts_kit import X, Y, Z, Skin, block, both, new, panel, shell, slab


def seat(part, x, y, surface="cloth"):
    """A bucket seat with a harness, its cushion on the floor at z 0.2."""
    put = lambda dx, dy, dz: (x + dx, y + dy, 0.2 + dz)
    part.hull(surface, [put(s * w, dy, dz) for s in (-1, 1) for w, dy, dz in ((0.19, 0.26, 0.0), (0.18, 0.26, 0.07), (0.19, -0.16, 0.0), (0.18, -0.16, 0.05))], 0.025)
    # The back, waisted under the shoulders, and its wings.
    back = [(-0.17, 0.02), (0.17, 0.02), (0.2, 0.2), (0.205, 0.31), (0.12, 0.35), (0.1, 0.45), (0.06, 0.475), (-0.06, 0.475), (-0.1, 0.45), (-0.12, 0.35), (-0.205, 0.31), (-0.2, 0.2)]
    frame = lambda d: [put(a, -0.14 - b * 0.28 + d, b) for a, b in rounded(back, 0.04, 2)]
    part.hull(surface, frame(0.0) + frame(-0.055), 0.012)
    for s in (-1, 1):
        part.hull(surface, [put(s * a, -0.14 - b * 0.28 + d, b) for a, b, d in ((0.17, 0.05, 0.12), (0.2, 0.05, 0.12), (0.2, 0.31, 0.08), (0.17, 0.31, 0.08), (0.17, 0.05, -0.05), (0.21, 0.05, -0.05), (0.21, 0.31, -0.05), (0.17, 0.31, -0.05))], 0.012)
        part.hull(surface, [put(s * a, dy, dz) for a, dy, dz in ((0.15, 0.27, 0.05), (0.2, 0.27, 0.05), (0.15, 0.25, 0.115), (0.19, 0.25, 0.115), (0.15, -0.14, 0.05), (0.2, -0.14, 0.05), (0.16, -0.14, 0.12), (0.2, -0.14, 0.12))], 0.012)
        part.beams("web", [(put(s * 0.07, -0.14 - 0.36 * 0.28 + 0.008, 0.37), put(s * 0.05, -0.1, 0.09), 0.035, 0.006, (0, 1, 0.3)), (put(s * 0.18, -0.06, 0.09), put(s * 0.03, -0.05, 0.095), 0.035, 0.006)])
    part.lathe("steel", put(0, -0.05, 0.095), Z, [(0, 0.025), (0.012, 0.024), (0.013, 0.01)], 14)


def cage():
    """No roof: a roll cage over two seats, and a plate for the gun."""
    part = new("cabin-cage")
    # The tub's edge, with a dark floor inside it.
    part.box("dark", (0, 0.05, 0.18), (1.42, 1.5, 0.05), 0.0)
    for side in (-1, 1):
        part.box("paint", (side * 0.735, 0.04, 0.185), (0.09, 1.6, 0.07), 0.02, segments=3)
        part.box("rubber", (side * 0.7, 0.02, 0.226), (0.03, 1.4, 0.016), 0.006)
    block(part, "paint", [(0.775, 0.99, 0.14), (0.74, 0.99, 0.18), (0.6, 0.985, 0.205), (0.775, 0.68, 0.14), (0.755, 0.68, 0.23), (0.6, 0.7, 0.275)], 0.02)
    deck = [(0.78, -0.72, 0.14), (0.765, -0.72, 0.21), (0.7, -0.72, 0.25), (0.765, -1.76, 0.14), (0.745, -1.76, 0.19), (0.7, -1.8, 0.225), (0.72, -1.845, 0.15), (0.68, -1.84, 0.2)]
    block(part, "paint", deck, 0.022)
    skin = Skin(part)
    skin.ribbon("dark", [(-0.6, -0.78), (0.6, -0.78), (0.6, -1.76), (-0.6, -1.76)], closed=True)
    # Tubes: hoop, windscreen frame, roof, stays and door bars.
    top, tube = 0.7, []
    for s in (-1, 1):
        tube += [
            ((s * 0.7, -0.6, 0.16), (s * 0.56, -0.62, top)), ((s * 0.71, 0.74, 0.17), (s * 0.54, 0.24, top)),
            ((s * 0.56, -0.62, top), (s * 0.54, 0.24, top)), ((s * 0.56, -0.62, top), (s * 0.63, -1.55, 0.2)),
            ((s * 0.705, -0.6, 0.2), (s * 0.668, 0.62, 0.32)), ((s * 0.66, -0.6, 0.33), (s * 0.7, 0.68, 0.225)),
            ((s * 0.56, -0.62, top), (-s * 0.66, -0.6, 0.27)), ((s * 0.54, 0.22, top), (0, -0.2, top)), ((s * 0.56, -0.6, top), (0, -0.2, top)),
        ]
    tube += [((-0.56, -0.62, top), (0.56, -0.62, top)), ((-0.54, 0.24, top), (0.54, 0.24, top)), ((-0.6, -1.2, 0.415), (0.6, -1.2, 0.415)), ((-0.67, 0.62, 0.3), (0.67, 0.62, 0.3))]
    part.rods("paint", [(a, b, 0.021) for a, b in tube], 10)
    for s in (-1, 1):
        for x, y in ((0.56, -0.62), (0.54, 0.24)):
            part.ball("paint", (s * x, y, top), 0.026, 6, 10)
        for x, y, z in ((0.7, -0.6, 0.222), (0.72, 0.755, 0.2), (0.63, -1.55, 0.232)):
            part.box("iron", (s * x, y, z), (0.09, 0.09, 0.012), 0.003)
        part.lathe("rubber", (s * 0.561, -0.3, top), Y, [(-0.22, 0.034), (0.3, 0.034)], 12)
    # The gun's plate, bolted across the roof tubes.
    ring = [(0.39 * math.cos(math.tau * (i + 0.5) / 8), -0.2 + 0.39 * math.sin(math.tau * (i + 0.5) / 8)) for i in range(8)]
    panel(part, "paint", ring, 2, top + 0.012, top + 0.03, 0.004)
    for x, y in ring:
        part.lathe("steel", (x * 0.94, -0.2 + (y + 0.2) * 0.94, top + 0.03), Z, [(0, 0.012), (0.008, 0.012), (0.01, 0.006), (0.01, 0)], 6)
    for s in (-1, 1):
        part.box("paint", (s * 0.44, -0.2, top + 0.01), (0.26, 0.07, 0.014), 0.003)
    # Inside: seats, dashboard, wheel, tunnel.
    for x in (-0.33, 0.33):
        seat(part, x, -0.16)
    part.hull("plastic", [(s * x, y, z) for s in (-1, 1) for x, y, z in ((0.68, 0.72, 0.2), (0.68, 0.5, 0.2), (0.67, 0.72, 0.29), (0.67, 0.53, 0.3), (0.66, 0.47, 0.25))], 0.015)
    part.hull("plastic", [(-0.33 + dx, y, z) for dx in (-0.14, 0.14) for y, z in ((0.5, 0.28), (0.52, 0.355), (0.64, 0.3), (0.62, 0.35))], 0.015)
    for x, r in ((-0.39, 0.042), (-0.28, 0.042), (0.0, 0.028), (0.075, 0.028), (0.15, 0.028)):
        y, z = (0.499, 0.318) if x < -0.2 else (0.478, 0.265)
        part.lathe("chrome", (x, y, z), (0, -1, 0.25), [(0, r), (0.008, r), (0.009, r * 0.85)], 18)
        part.lathe("dark", (x, y, z), (0, -1, 0.25), [(0, r * 0.86), (0.0095, r * 0.86)], 18)
        part.box("accent", (x + r * 0.2, y - 0.011, z + r * 0.25), (0.004, 0.003, r * 0.9), 0, (0, 0.6, 0), segments=1)
    hub = Vector((-0.33, 0.36, 0.36))
    axis = Vector((0, -1, 0.42)).normalized()
    part.ring("tan", hub, axis, 0.115, 0.013, 26, 8)
    part.rod("iron", hub, (-0.33, 0.52, 0.29), 0.016, sides=10)
    part.lathe("dark", hub, axis, [(-0.01, 0.03), (0.012, 0.028), (0.013, 0)], 16)
    for turn in (math.pi / 2, math.pi / 2 + math.tau / 3, math.pi / 2 - math.tau / 3):
        across, up = Vector(X), axis.cross(Vector(X))
        out = across * math.cos(turn) - up * math.sin(turn)
        part.beams("bare", [(hub, hub + out * 0.112, 0.022, 0.004, axis)])
    part.box("dark", (0, -0.02, 0.215), (0.17, 1.0, 0.05), 0.02)
    part.rod("steel", (0, 0.16, 0.22), (-0.01, 0.13, 0.36), 0.008, sides=8)
    part.ball("dark", (-0.01, 0.13, 0.37), 0.022)
    part.rod("steel", (0.06, -0.06, 0.22), (0.06, 0.08, 0.31), 0.01, sides=8)
    # A little windscreen on its brackets.
    glass = lambda x, t: (x, 0.8 - 0.13 * t, 0.225 + 0.18 * t)
    part.hull("black", [(s * p[0], p[1] + d, p[2]) for s in (-1, 1) for d in (0, 0.012) for p in (glass(0.6, 0), glass(0.5, 1))], 0.004)
    for d in (-0.003, 0.015):
        part.hull("glass", [(s * p[0], p[1] + d + e, p[2]) for s in (-1, 1) for e in (0, 0.002) for p in (glass(0.575, 0.08), glass(0.482, 0.9))], 0)
    # On the deck: a spare wheel under straps, a can, an extinguisher.
    part.lathe("rubber", (0, -1.36, 0.225), Z, [(0, 0.2), (0.01, 0.27), (0.05, 0.285), (0.1, 0.285), (0.14, 0.27), (0.15, 0.2), (0.12, 0.17), (0.0, 0.17), (0, 0.2)], 32, smooth=50)
    part.lathe("bare", (0, -1.36, 0.23), Z, [(0, 0.172), (0.1, 0.172), (0.1, 0.13), (0.05, 0.1), (0.05, 0)], 24)
    for turn in (0.7, -0.7):
        way = Vector((math.cos(turn), math.sin(turn), 0))
        part.beams("web", [(Vector((0, -1.36, 0.379)) - way * 0.28, Vector((0, -1.36, 0.379)) + way * 0.28, 0.035, 0.006)] + [(Vector((0, -1.36, 0.379)) + way * s * 0.278, Vector((0, -1.36, 0.225)) + way * s * 0.31, 0.035, 0.006, way) for s in (-1, 1)])
    part.lathe("red", (0.46, -0.93, 0.29), X, [(-0.14, 0.03), (-0.12, 0.055), (0.08, 0.055), (0.11, 0.025), (0.15, 0.02), (0.15, 0)], 18, smooth=50)
    part.box("steel", (-0.42, -0.93, 0.31), (0.34, 0.2, 0.14), 0.02)
    part.lathe("dark", (-0.5, -0.93, 0.38), Z, [(0, 0.035), (0.02, 0.035), (0.022, 0)], 14)
    # Mirrors on stalks.
    for s in (-1, 1):
        part.rod("black", (s * 0.72, 0.7, 0.22), (s * 0.83, 0.68, 0.3), 0.009, sides=8)
        part.lathe("black", (s * 0.84, 0.69, 0.32), (0, -1, 0), [(-0.03, 0.02), (0, 0.05), (0.02, 0.055), (0.021, 0.048)], 18, smooth=50)
        part.lathe("lens", (s * 0.84, 0.69, 0.32), (0, -1, 0), [(0, 0.048), (0.019, 0.048)], 18)
    part.notes.update(gun=0.73, wing=[-1.72, 0.222])
    return part


def bunker():
    """A casemate of sloped plate: slits for windows, rivets and hatches."""
    part = new("cabin-bunker")
    corners = [
        (0.785, 0.97, 0.14), (0.785, -1.83, 0.14), (0.77, 0.86, 0.3), (0.77, -1.8, 0.34), (0.45, 0.99, 0.14), (0.45, 0.88, 0.3),
        (0.56, 0.3, 0.72), (0.56, -1.42, 0.72), (0.4, 0.33, 0.72), (0.4, -1.45, 0.72), (0.785, 0.3, 0.3),
    ]
    flanks = [(0.12, 0.4), (-0.5, 0.4), (-1.05, 0.28)]
    cuts = [slab((s * 0.27, 0.7, 0.51), (0.4, 0.6, 0.06)) for s in (-1, 1)] + [slab((0, -1.75, 0.54), (0.5, 0.5, 0.05))]
    cuts += [slab((s * 0.72, y, 0.53), (0.24, wide, 0.055)) for s in (-1, 1) for y, wide in flanks]
    skin = shell(part, corners, "worn", 0.006, cuts)
    part.box("glass", (0, -1.54, 0.54), (0.48, 0.02, 0.048), 0)
    # Splash rails before the windscreen slits, and the shutter over each.
    at, normal = skin.hit((0.3, 0, 0.62), (0, -1, 0))
    lean = -math.atan2(normal.z, normal.y)

    def rivets(way, points):
        for point in points:
            spot, out = skin.hit(point, way)
            if spot is not None:
                part.lathe("iron", spot, out, [(-0.004, 0.0125), (0.008, 0.008)], 6)

    def flank(side):
        way = (-side, 0, 0)
        part.box("glass", (side * 0.27, 0.46, 0.51), (0.38, 0.02, 0.058), 0)
        part.box("worn", (side * 0.27, skin.hit((side * 0.27, 0, 0.592), (0, -1, 0))[0].y + 0.012, 0.6), (0.44, 0.095, 0.014), 0.004, (lean + 1.571, 0, 0))
        for x in (0.14, 0.4):
            part.rod("iron", (side * (x - 0.035), 0.4, 0.655), (side * (x + 0.035), 0.4, 0.655), 0.013, sides=8)
        part.box("worn", (side * 0.27, skin.hit((side * 0.27, 0, 0.45), (0, -1, 0))[0].y + 0.012, 0.455), (0.42, 0.035, 0.022), 0.004, (lean + 1.571, 0, 0))
        tilt = side * 0.46
        for y, wide in flanks:
            part.box("glass", (side * 0.625, y, 0.53), (0.02, wide - 0.02, 0.053), 0)
            part.box("worn", (side * 0.633, y, 0.592), (0.016, wide + 0.05, 0.06), 0.004, (0, -tilt, 0))
            part.box("worn", (side * 0.692, y, 0.478), (0.024, wide + 0.05, 0.02), 0.004, (0, -tilt, 0))
        # The door, its hinges and lever.
        skin.line("dark", [(0, 0.4, 0.17), (0, 0.4, 0.42), (0, 0.36, 0.67), (0, -0.2, 0.67), (0, -0.2, 0.17)], way, width=0.012)
        for z in (0.26, 0.42):
            spot, _ = skin.hit((side, 0.4, z), way)
            part.box("iron", (spot.x, 0.36, z), (0.03, 0.14, 0.04), 0.005, (0, -0.0 if z < 0.35 else -tilt, 0))
            part.rod("iron", (spot.x + side * 0.012, 0.41, z - 0.03), (spot.x + side * 0.012, 0.41, z + 0.03), 0.014, sides=8)
        part.rod("steel", (side * 0.79, -0.12, 0.23), (side * 0.79, -0.02, 0.26), 0.01, sides=8)
        part.lathe("iron", (side * 0.775, -0.13, 0.227), X, [(-0.02, 0.022), (0.02, 0.022)], 12)
        rivets(way, [(side, y, 0.2) for y in (0.75, 0.6, 0.47, -0.3, -0.45, -0.6, -0.75, -0.9, -1.05, -1.2, -1.35, -1.5, -1.65, -1.77)])
        rivets(way, [(side, y, 0.385) for y in (-0.3, -0.45, -0.6, -0.75, -0.9, -1.05, -1.2, -1.35, -1.5, -1.65)])
        rivets((0, 0, -1), [(side * 0.525, y, 0) for y in (0.2, 0.05, -0.1, -0.25, -0.4, -0.55, -0.7, -0.85, -1.0, -1.15, -1.3)])
        rivets((0, -1, 0), [(side * x, 0, z) for x, z in ((0.55, 0.42), (0.57, 0.36), (0.53, 0.66), (0.54, 0.54), (0.1, 0.36), (0.25, 0.36), (0.4, 0.36))])
        skin.line("worn", [(0, -0.28, 0.27), (0, -1.6, 0.27)], way, width=0.09, thick=0.012)
        # Rear door leaf.
        for z in (0.25, 0.42):
            spot, _ = skin.hit((side * 0.45, 0, z), (0, 1, 0))
            part.box("iron", (side * 0.45, spot.y, z), (0.16, 0.03, 0.035), 0.004)
            part.rod("iron", (side * 0.535, spot.y - 0.012, z - 0.03), (side * 0.535, spot.y - 0.012, z + 0.03), 0.013, sides=8)
        # Periscopes in the front corners of the roof.
        part.box("worn", (side * 0.43, 0.16, 0.738), (0.12, 0.09, 0.044), 0.006)
        part.box("glass", (side * 0.43, 0.207, 0.742), (0.09, 0.008, 0.026), 0.002)
        # Lifting eyes and stowed wire.
        part.cable("iron", [(side * 0.46, -1.27, 0.715), (side * 0.46, -1.27, 0.755), (side * 0.46, -1.36, 0.755), (side * 0.46, -1.36, 0.715)], 0.009, 6, 3)
        part.cable("iron", [(side * 0.79, -0.95, 0.44 - 0.08), (side * 0.835, -0.95, 0.35), (side * 0.835, -0.65, 0.35), (side * 0.79, -0.65, 0.36)], 0.009, 6, 3)
        # Mirrors on iron arms.
        part.rod("iron", (side * 0.74, 0.74, 0.3), (side * 0.85, 0.72, 0.36), 0.01, sides=8)
        part.box("iron", (side * 0.86, 0.715, 0.4), (0.1, 0.024, 0.11), 0.006)
        part.box("lens", (side * 0.86, 0.702, 0.4), (0.085, 0.004, 0.094), 0.002)

    both(flank)
    skin.line("dark", [(-0.55, 0, 0.17), (-0.5, 0, 0.45), (0.5, 0, 0.45), (0.55, 0, 0.17)], (0, 1, 0), width=0.012)
    skin.line("dark", [(0, 0, 0.17), (0, 0, 0.45)], (0, 1, 0), width=0.012)
    spot, _ = skin.hit((0.1, 0, 0.3), (0, 1, 0))
    part.box("iron", (0.0, spot.y - 0.012, 0.3), (0.3, 0.022, 0.03), 0.004)
    # The hatch in the roof, shut, and a second skin of plate round it.
    part.lathe("worn", (0, -0.98, 0.715), Z, [(0, 0.24), (0.02, 0.24), (0.022, 0.215), (0.04, 0.21), (0.046, 0.19), (0.046, 0)], 28, 0.002)
    for turn in range(8):
        a = math.tau * (turn + 0.5) / 8
        part.lathe("iron", (0.228 * math.cos(a), -0.98 + 0.228 * math.sin(a), 0.735), Z, [(0, 0.01), (0.006, 0.01), (0.008, 0)], 6)
    part.box("iron", (0, -1.2, 0.744), (0.2, 0.06, 0.02), 0.005)
    part.cable("iron", [(-0.06, -0.9, 0.752), (-0.05, -0.9, 0.762), (0.05, -0.9, 0.762), (0.06, -0.9, 0.752)], 0.006, 6, 3)
    part.notes.update(gun=0.72, wing=[-1.4, 0.72])
    return part
