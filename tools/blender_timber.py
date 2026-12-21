"""Windows and shingled roofs of the wooden buildings (`blender_landmarks.py`,
`blender_buildings.py`). Palettes need the surfaces "glass" and "trim"."""

from mathutils import Vector

X, Z = (1, 0, 0), (0, 0, 1)


def window(part, centre, out, wide, tall, panes=(2, 2)):
    """A framed window of dark glass, facing `out` (along X or Y)."""
    centre, out = Vector(centre), Vector(out)
    side, up = out.cross(Vector(Z)), Vector(Z)
    put = lambda s, h, d=0.0: centre + side * s + up * h + out * d
    w, h = wide / 2, tall / 2
    part.beams("glass", [(put(0, -h), put(0, h), wide, 0.02, out)])
    part.beams("trim", [
        (put(-w - 0.05, -h - 0.1, 0.03), put(-w - 0.05, h + 0.1, 0.03), 0.11, 0.09, out),
        (put(w + 0.05, -h - 0.1, 0.03), put(w + 0.05, h + 0.1, 0.03), 0.11, 0.09, out),
        (put(-w - 0.12, h + 0.05, 0.035), put(w + 0.12, h + 0.05, 0.035), 0.12, 0.1, out),
        (put(-w - 0.16, -h - 0.05, 0.06), put(w + 0.16, -h - 0.05, 0.06), 0.09, 0.16, out),
    ])
    bars = [(put(-w + wide * i / panes[0], -h, 0.015), put(-w + wide * i / panes[0], h, 0.015), 0.035, 0.03, out) for i in range(1, panes[0])]
    bars += [(put(-w, -h + tall * i / panes[1], 0.015), put(w, -h + tall * i / panes[1], 0.015), 0.035, 0.03, out) for i in range(1, panes[1])]
    part.beams("trim", bars)


def courses(part, surface, low, high, x0, x1, row=0.3, wide=0.24, thick=0.035):
    """Shingles laid in overlapping rows between two eave points (y, z),
    from `low` up to `high`."""
    rnd = part.random
    low, high = Vector((0, *low)), Vector((0, *high))
    slope = high - low
    along = slope.normalized()
    up = Vector(X).cross(along)
    up = up if up.z > 0 else -up
    rows = max(round(slope.length / row), 1)
    step = slope.length / rows
    count = round((x1 - x0) / wide)
    each = (x1 - x0) / count
    items = []
    for i in range(rows):
        for k in range(-1, count):
            a = max(x0 + (k + 0.5 * (i % 2)) * each, x0)
            b = min(x0 + (k + 1 + 0.5 * (i % 2)) * each, x1)
            if b - a < 0.03:
                continue
            start = low + along * (i * step - rnd.uniform(0, 0.03)) + up * (thick * 1.1 + rnd.uniform(0, 0.008))
            end = low + along * ((i + 1.25) * step) + up * thick * 0.2
            middle = Vector(((a + b) / 2, 0, 0))
            items.append((start + middle, end + middle, b - a - 0.008, thick, up))
    part.beams(surface, items)
