"""The buggy of `blender_vehicles.py`: an open tube frame round two seats and
an engine, with nothing over its wheels."""

import math

from mathutils import Vector

from blender_kit import Part


def spring(part, low, high, radius, surface="accent", turns=7):
    """A coil-over damper from its lower eye to its upper one."""
    low, high = Vector(low), Vector(high)
    way = high - low
    part.rod("chrome", low, high, radius * 0.32, sides=10)
    part.rod("iron", low.lerp(high, 0.5), high, radius * 0.62, sides=12)
    side = way.orthogonal().normalized() * radius
    up = way.normalized().cross(side)
    coil = []
    for i in range(turns * 6 + 1):
        a = math.tau * i / 6
        coil.append(low.lerp(high, 0.16 + 0.7 * i / (turns * 6)) + side * math.cos(a) + up * math.sin(a))
    part.cable(surface, coil, radius * 0.2, 6, 2)
    for t in (0.14, 0.88):
        part.rod("steel", low.lerp(high, t - 0.012), low.lerp(high, t + 0.012), radius * 1.22, sides=16)


def lamp(part, at, size):
    """A round lamp facing forward, its glass at `at`."""
    at = Vector(at)
    part.lathe("dark", at, (0, 1, 0), [(-size * 1.1, size * 0.45), (-size * 0.5, size * 0.98), (-0.004, size * 1.1), (0.006, size * 1.1), (0.006, size * 0.97), (-0.01, size * 0.97)], 24, smooth=40)
    part.lathe("chrome", at, (0, 1, 0), [(-0.006, size), (0.008, size * 0.99), (0.008, size * 0.92), (-0.006, size * 0.92), (-0.006, size)], 24)
    part.lathe("lens", at - Vector((0, 0.012, 0)), (0, 1, 0), [(0, size * 0.95), (0.009, size * 0.65), (0.014, 0)], 24, smooth=60)


def driver(part, x):
    """Someone in a race suit and a helmet, hands on the wheel."""
    part.hull("second", [(x + sx * w, y, z) for sx in (-1, 1) for w, y, z in ((0.15, -0.34, -0.12), (0.14, -0.12, -0.12), (0.2, -0.38, 0.3), (0.17, -0.2, 0.3), (0.09, -0.36, 0.38), (0.08, -0.24, 0.37))], 0.03)
    for sx in (-1, 1):
        shoulder, elbow, hand = Vector((x + sx * 0.18, -0.28, 0.29)), Vector((x + sx * 0.235, -0.06, 0.12)), Vector((x + sx * 0.125, 0.2, 0.2))
        hip, knee, foot = Vector((x + sx * 0.09, -0.16, -0.12)), Vector((x + sx * 0.12, 0.26, 0.02)), Vector((x + sx * 0.1, 0.56, -0.2))
        for a, b, thick in ((shoulder, elbow, 0.058), (elbow, hand, 0.045), (hip, knee, 0.08), (knee, foot, 0.06)):
            part.rod("second", a, b, thick, thick * 0.82, sides=12)
        for at, size in ((shoulder, 0.068), (elbow, 0.052), (knee, 0.076)):
            part.ball("second", at, size, 6, 12)
        part.ball("dark", hand, 0.05, 6, 10)
        # Harness.
        part.beams("accent", [((x + sx * 0.075, -0.195, 0.36), (x + sx * 0.06, -0.105, -0.06), 0.045, 0.012, (0, 1, 0))])
    part.rod("dark", (x, -0.3, 0.34), (x, -0.3, 0.44), 0.055, sides=12)
    head = Vector((x, -0.28, 0.53))
    part.ball("accent", head, 0.142, 10, 24)
    part.hull("dark", [head + Vector((sx * dx, dy, dz)) for sx in (-1, 1) for dx, dy, dz in ((0.112, 0.082, 0.05), (0.112, 0.082, -0.03), (0.055, 0.126, 0.045), (0.055, 0.13, -0.03), (0.1, 0.03, 0.045), (0.1, 0.03, -0.03))], 0.014)
    part.hull("accent", [head + Vector((sx * dx, dy, dz)) for sx in (-1, 1) for dx, dy, dz in ((0.112, 0.03, -0.035), (0.055, 0.132, -0.04), (0.045, 0.118, -0.105), (0.09, 0.02, -0.12))], 0.02)


def seat(part, x):
    part.hull("plastic", [(x + sx * w, y, z) for sx in (-1, 1) for w, y, z in ((0.21, 0.08, -0.24), (0.21, 0.08, -0.13), (0.22, -0.36, -0.24), (0.22, -0.36, -0.16))], 0.03)
    part.hull("plastic", [(x + sx * w, y, z) for sx in (-1, 1) for w, y, z in ((0.23, -0.34, -0.2), (0.23, -0.42, -0.2), (0.24, -0.42, 0.28), (0.24, -0.5, 0.28), (0.13, -0.44, 0.52), (0.13, -0.5, 0.52))], 0.03)
    for sx in (-1, 1):
        part.hull("plastic", [(x + sx * w, y, z) for w in (0.19, 0.245) for y, z in ((-0.4, -0.16), (-0.24, -0.16), (-0.28, 0.24), (-0.45, 0.28))], 0.018)
        part.hull("plastic", [(x + sx * w, y, z) for w in (0.18, 0.235) for y, z in ((0.07, -0.2), (0.07, -0.09), (-0.32, -0.2), (-0.32, -0.07))], 0.018)


def buggy(palette, lacquer, hub):
    palette = dict(palette)
    palette["paint"] = lacquer((0.03, 0.4, 0.42), chips=0.3, wear=0.45, grime=0.85)
    palette["second"] = lacquer((0.8, 0.77, 0.7), chips=0.1, rough=1.2, grime=0.7)
    palette["accent"] = lacquer((0.9, 0.3, 0.03), chips=0.15, grime=0.5)
    # The frame's powder coat.
    palette["frame"] = lacquer((0.1, 0.105, 0.115), chips=0.35, wear=0.6, grime=0.7)
    palette["alloy"] = palette["steel"]
    part = Part("body", palette)
    axle = 1.22

    def tubes(points, radius=0.026, ends=True):
        """Bars through `points`, with a ball in every joint."""
        points = [Vector(p) for p in points]
        for a, b in zip(points, points[1:]):
            part.rod("frame", a, b, radius, sides=12)
        for p in points if ends else points[1:-1]:
            part.ball("frame", p, radius * 1.1, 4, 10)

    def across(x, y, z, radius=0.024):
        part.rod("frame", (-x, y, z), (x, y, z), radius, sides=12)

    # Floor, and a skid plate rising to the nose.
    part.box("steel", (0, -0.28, -0.305), (1.16, 1.9, 0.014), 0.004)
    part.hull("steel", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.5, 0.66, -0.312), (0.5, 0.66, -0.298), (0.27, 1.56, -0.13), (0.27, 1.56, -0.116))], 0.004)
    # Nose: a box between the front wheels, a flat lid with louvres.
    nose = ((0.72, 0.5, -0.27, 0.185), (0.9, 0.41, -0.24, 0.17), (1.3, 0.34, -0.18, 0.115), (1.5, 0.29, -0.13, 0.03))
    for (y0, w0, s0, t0), (y1, w1, s1, t1) in zip(nose, nose[1:]):
        part.hull("paint", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((w0, y0, s0), (w0, y0, t0 - 0.05), (w0 - 0.05, y0, t0), (w1, y1, s1), (w1, y1, t1 - 0.05), (w1 - 0.05, y1, t1))], 0.0)
    part.hull("plastic", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.27, 0.86, 0.17), (0.27, 0.86, 0.186), (0.2, 1.28, 0.115), (0.2, 1.28, 0.132))], 0.006)
    for x in (-0.33, 0.33):
        part.lathe("chrome", (x, 0.93, 0.162), (0, 0, 1), [(0, 0.018), (0.008, 0.018), (0.01, 0.008), (0.024, 0.008)], 12)
    # Dashboard, dials, wheel, lever.
    part.hull("plastic", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.52, 0.72, 0.06), (0.5, 0.72, 0.215), (0.5, 0.5, 0.225), (0.5, 0.46, 0.17), (0.5, 0.52, 0.06))], 0.02)
    for x, size in ((-0.36, 0.036), (-0.27, 0.05), (-0.17, 0.036), (0.06, 0.03), (0.14, 0.03)):
        part.lathe("chrome", (x, 0.478, 0.195), (0, -1, 0.32), [(0, size), (0.012, size), (0.012, size * 0.84)], 18)
        part.lathe("lens", (x, 0.476, 0.196), (0, -1, 0.32), [(0, size * 0.84), (0.008, size * 0.84)], 18)
    part.rod("iron", (-0.27, 0.52, 0.12), (-0.27, 0.24, 0.215), 0.02, sides=10)
    part.ring("dark", (-0.27, 0.235, 0.217), (0, -1, 0.34), 0.135, 0.015, 28, 8)
    for a in (0.5, math.pi - 0.5, -math.pi / 2):
        tip = Vector((-0.27, 0.235, 0.217)) + 0.13 * (Vector((1, 0, 0)) * math.cos(a) + Vector((0, 0.32, 0.947)) * math.sin(a))
        part.rod("steel", (-0.27, 0.235, 0.217), tip, 0.01, sides=6)
    part.rod("chrome", (0, 0.2, -0.29), (0.0, 0.12, 0.02), 0.011, sides=8)
    part.ball("dark", (0, 0.12, 0.03), 0.028)
    part.box("frame", (0, 0.05, -0.26), (0.13, 1.1, 0.1), 0.02)
    for x in (-0.27, 0.27):
        seat(part, x)
    driver(part, -0.27)
    # Extinguisher by the empty seat, bulkhead behind both.
    part.lathe("red", (0.27, 0.2, -0.24), (1, 0, 0), [(-0.14, 0.03), (-0.12, 0.055), (0.12, 0.055), (0.14, 0.03), (0.17, 0.018)], 18, smooth=50)
    part.box("steel", (0, -0.6, -0.02), (1.08, 0.014, 0.52), 0.004)
    # A low wind deflector.
    part.hull("glass", [(sx * x, y, z) for sx in (-1, 1) for x, y, z in ((0.47, 0.68, 0.2), (0.47, 0.668, 0.2), (0.43, 0.535, 0.4), (0.43, 0.523, 0.4))], 0.004)
    part.rod("dark", (-0.435, 0.528, 0.4), (0.435, 0.528, 0.4), 0.01, sides=8)

    for side in (-1, 1):
        s = side

        def at(x, y, z):
            return (s * x, y, z)

        # Lower rail, waist rail, and the painted panel between them.
        tubes([at(0.29, 1.52, -0.13), at(0.5, 0.74, -0.27), at(0.63, 0.6, -0.27), at(0.63, -0.66, -0.27), at(0.36, -1.44, -0.2)], 0.028)
        tubes([at(0.5, 0.74, 0.19), at(0.63, 0.58, 0.1), at(0.63, -0.6, 0.12), at(0.4, -1.42, 0.12)], 0.026)
        for y, x in ((0.59, 0.63), (0.0, 0.63), (-0.62, 0.63)):
            tubes([at(x, y, -0.27), at(x, y, 0.11)], 0.022, False)
        part.hull("paint", [at(x, y, z) for x in (0.66, 0.685) for y, z in ((0.54, -0.25), (0.6, -0.16), (0.57, 0.07), (0.5, 0.095), (-0.56, 0.115), (-0.62, 0.08), (-0.62, -0.2), (-0.56, -0.25))], 0.012)
        part.box("accent", at(0.688, -0.01, -0.19), (0.006, 1.1, 0.028), 0.001)
        part.lathe("second", at(0.682, 0.27, -0.045), at(1, 0, 0), [(0, 0.11), (0.008, 0.11)], 32, 0.002)
        # A seven.
        part.box("dark", at(0.692, 0.27, 0.01), (0.005, 0.095, 0.026), 0)
        part.beams("dark", [(at(0.6922, 0.27 + s * 0.034, 0.005), at(0.6922, 0.27 - s * 0.014, -0.115), 0.027, 0.005, (1, 0, 0))])
        for y in (0.48, 0.02, -0.52):
            for z in (-0.13, 0.075):
                part.lathe("chrome", at(0.683, y, z), at(1, 0, 0), [(0, 0.011), (0.004, 0.009), (0.006, 0)], 8)
        # Cage: screen pillar, roof rail, main hoop, stays to the tail.
        screen, front, back, foot, tail = at(0.5, 0.72, 0.19), at(0.45, 0.3, 0.755), at(0.46, -0.46, 0.765), at(0.63, -0.6, 0.12), at(0.4, -1.42, 0.12)
        tubes([screen, front, back, foot], 0.029)
        tubes([back, tail], 0.027)
        tubes([at(0.63, 0.56, 0.1), at(0.6, 0.2, 0.3), at(0.565, -0.52, 0.36)], 0.021)
        tubes([at(0.43, -0.94, 0.45), at(0.52, -0.64, -0.26)], 0.02)
        tubes([at(0.43, -0.94, 0.45), at(0.38, -1.36, -0.21)], 0.02)
        # Gussets where the hoop meets the roof.
        part.hull("frame", [at(x, y, z) for x in (0.452, 0.462) for y, z in ((0.27, 0.75), (0.12, 0.755), (0.36, 0.67))], 0)
        part.hull("frame", [at(x, y, z) for x in (0.456, 0.466) for y, z in ((-0.44, 0.76), (-0.29, 0.76), (-0.47, 0.64))], 0)
        # Front wishbones, steering arm and coil-over.
        for z_in, z_out in ((-0.02, hub + 0.09), (-0.2, hub - 0.08)):
            for y in (axle - 0.17, axle + 0.15):
                part.rod("frame", at(0.3, y, z_in), at(0.69, axle, z_out), 0.016, sides=10)
            part.ball("steel", at(0.69, axle, z_out), 0.026)
        part.box("iron", at(0.705, axle, hub), (0.05, 0.08, 0.24), 0.012)
        part.rod("steel", at(0.3, axle - 0.24, -0.1), at(0.69, axle - 0.12, hub + 0.02), 0.012, sides=8)
        spring(part, at(0.6, axle - 0.02, hub + 0.07), at(0.38, axle - 0.06, 0.27), 0.047)
        # Rear trailing arm, half shaft and coil-over.
        for x, z in ((0.6, -0.25), (0.42, -0.24)):
            part.rod("frame", at(x, -0.66, z), at(0.68, -axle, hub), 0.024, sides=10)
        part.rod("steel", at(0.16, -axle, -0.3), at(0.7, -axle, hub), 0.022, sides=10)
        part.lathe("rubber", at(0.16, -axle, -0.3), Vector(at(0.54, 0, hub + 0.3)), [(0, 0.06), (0.03, 0.05), (0.04, 0.056), (0.06, 0.044), (0.07, 0.05), (0.1, 0.03)], 14)
        part.box("iron", at(0.7, -axle, hub), (0.05, 0.1, 0.16), 0.012)
        spring(part, at(0.62, -axle + 0.06, hub + 0.04), at(0.435, -0.98, 0.4), 0.052, turns=8)
        # Shock towers' brace over the nose.
        tubes([at(0.4, axle - 0.06, 0.29), at(0.46, 0.74, 0.21)], 0.02)
        tubes([at(0.4, axle - 0.06, 0.29), at(0.3, 1.5, -0.02)], 0.02)
        # Headlamps, tail lamps, mirrors.
        lamp(part, at(0.2, 1.565, 0.1), 0.085)
        part.rod("frame", at(0.2, 1.51, 0.02), at(0.2, 1.51, -0.08), 0.016, sides=8)
        part.box("dark", at(0.41, -1.455, 0.08), (0.13, 0.05, 0.12), 0.012)
        part.box("red", at(0.41, -1.478, 0.08), (0.1, 0.03, 0.09), 0.01)
        part.rod("frame", at(0.485, 0.62, 0.34), at(0.6, 0.6, 0.4), 0.01, sides=8)
        part.hull("plastic", [at(x, y, z) for x, z in ((0.58, 0.36), (0.58, 0.44), (0.72, 0.36), (0.72, 0.44)) for y in (0.58, 0.61)], 0.012)
        part.box("lens", at(0.65, 0.578, 0.4), (0.12, 0.005, 0.062), 0.002)
        # Exhaust: from the head, round, and out at the tail.
        part.cable("chrome", [at(0.2, -1.06, -0.05), at(0.3, -1.1, -0.1), at(0.27, -1.24, -0.18), at(0.2, -1.36, -0.2)], 0.024, 10, 6)
        part.tube("chrome", at(0.2, -1.34, -0.2), at(0.23, -1.68, -0.13), 0.046, 0.038, 18, 0.12)

    # Bars across, and the roof with its gun plate.
    for x, y, z in ((0.45, 0.3, 0.755), (0.46, -0.46, 0.765), (0.45, -0.08, 0.76), (0.5, 0.72, 0.19), (0.43, -0.94, 0.45), (0.4, -1.42, 0.12), (0.36, -1.44, -0.2), (0.565, -0.52, 0.36), (0.4, axle - 0.06, 0.29), (0.63, -0.66, -0.27)):
        across(x, y, z)
    part.box("paint", (0, -0.08, 0.782), (0.86, 0.72, 0.016), 0.006)
    part.lathe("steel", (0, -0.12, 0.788), (0, 0, 1), [(0, 0.2), (0.012, 0.2)], 36, 0.003)
    part.bolts("iron", (0, -0.12, 0.8), (0, 0, 1), 0.175, 10, 0.012)
    for x in (-0.36, 0.36):
        part.box("accent", (x, -0.08, 0.791), (0.05, 0.7, 0.004), 0)
    # Work lamps under the roof's front edge.
    for x in (-0.3, -0.1, 0.1, 0.3):
        lamp(part, (x, 0.385, 0.735), 0.062)
    part.rod("frame", (-0.36, 0.33, 0.735), (0.36, 0.33, 0.735), 0.012, sides=8)
    # Front hoop with a tow eye.
    for z in (-0.12, 0.0):
        tubes([(-0.29, 1.48, z), (-0.27, 1.62, z), (0.27, 1.62, z), (0.29, 1.48, z)], 0.024)
    for x in (-0.14, 0.14):
        part.rod("frame", (x, 1.62, -0.12), (x, 1.62, 0.0), 0.018, sides=8)
    part.ring("accent", (0, 1.65, -0.13), (1, 0, 0), 0.038, 0.012, 16, 6)
    # Engine: crankcase, finned barrels to the sides, fan shroud, filter.
    part.box("iron", (0, -1.04, -0.14), (0.3, 0.5, 0.26), 0.03)
    part.lathe("iron", (0, -1.22, -0.26), (0, -1, 0), [(-0.1, 0.13), (0.05, 0.13), (0.16, 0.08)], 20, smooth=40)
    for sx in (-1, 1):
        for y in (-0.94, -1.12):
            part.rod("steel", (sx * 0.14, y, -0.1), (sx * 0.3, y, -0.09), 0.055, sides=16)
            for i in range(6):
                x = sx * (0.165 + i * 0.022)
                part.box("alloy", (x, y, -0.095), (0.007, 0.155, 0.15), 0.002)
        part.box("accent", (sx * 0.325, -1.03, -0.09), (0.05, 0.36, 0.12), 0.018)
        # Carburettor stack on each side.
        part.rod("steel", (sx * 0.12, -1.0, 0.0), (sx * 0.12, -1.0, 0.1), 0.028, sides=12)
        part.lathe("accent", (sx * 0.12, -1.0, 0.1), (0, 0, 1), [(0, 0.05), (0.09, 0.044)], 20, 0.004)
        part.lathe("chrome", (sx * 0.12, -1.0, 0.19), (0, 0, 1), [(0, 0.048), (0.014, 0.046), (0.02, 0)], 20)
    part.lathe("second", (0, -1.17, 0.08), (0, -1, 0), [(0, 0.05), (0.0, 0.12), (0.12, 0.135), (0.12, 0.115), (0.03, 0.1), (0.03, 0.05)], 28, smooth=40)
    part.lathe("iron", (0, -1.2, 0.08), (0, -1, 0), [(0, 0.045), (0.09, 0.04), (0.1, 0)], 16)
    for i in range(9):
        a = math.tau * i / 9
        out = Vector((math.cos(a), 0, math.sin(a)))
        part.beams("steel", [(Vector((0, -1.25, 0.08)) + out * 0.035, Vector((0, -1.25, 0.08)) + out * 0.11, 0.04, 0.005, out.cross(Vector((0, 1, 0))) + Vector((0, 0.8, 0)))])
    # Carrier on the tail for a utility, plate below it, tank behind the seats.
    part.box("steel", (0, -1.545, 0.0), (0.5, 0.012, 0.26), 0.004)
    for x in (-0.2, 0.2):
        for z, y in ((0.12, -1.42), (-0.1, -1.44)):
            part.rod("frame", (x, y, z), (x, -1.545, z * 0.8), 0.016, sides=8)
        part.bolts("iron", (x, -1.551, 0.0), (0, -1, 0), 0.03, 3, 0.009)
    part.lathe("paint", (-0.36, -0.74, 0.2), (1, 0, 0), [(0, 0.07), (0.02, 0.115), (0.7, 0.115), (0.72, 0.07)], 24, smooth=50)
    for x in (-0.22, 0.22):
        part.lathe("dark", (x - 0.012, -0.74, 0.2), (1, 0, 0), [(0, 0.119), (0.024, 0.119)], 24)
    part.lathe("chrome", (0, -0.74, 0.31), (0, 0, 1), [(0, 0.035), (0.02, 0.035), (0.024, 0.026)], 16)
    # Whip aerial with a pennant.
    part.lathe("dark", (0.42, -1.4, 0.14), (0.04, -0.12, 1), [(0, 0.014), (0.04, 0.007), (1.05, 0.003)], 8)
    part.hull("accent", [(0.461 + dx, -1.525 + y, z) for dx in (-0.0015, 0.0015) for y, z in ((0.0, 1.16), (0.02, 0.98), (-0.24, 1.06))], 0)
    return part, ("beadlock", 6)
