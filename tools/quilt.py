"""Makes a larger tile out of a small one, so that its repeats show less.

`quilt` lays the tile out `times` x `times` and covers it with patches from
elsewhere in it, each cut out along the joints between the stones. It also
evens out the broad light and dark areas, which give repeats away from afar.
"""

import numpy as np
from PIL import Image, ImageFilter

ANGLES = 720
RINGS = 90


def blurred(plane, radius):
    """`plane` (0..255) blurred as if it repeated."""
    pad = int(radius * 3)
    wide = Image.fromarray(np.pad(plane, pad, mode="wrap").clip(0, 255).astype(np.uint8))
    soft = np.asarray(wide.filter(ImageFilter.GaussianBlur(radius)), np.float32)
    return soft[pad:-pad, pad:-pad]


def even(color, radius=110, share=0.85):
    """Colour without most of its broad differences."""
    out = color.astype(np.float32)
    for channel in range(3):
        plane = out[..., channel]
        broad = blurred(plane, radius)
        plane *= (plane.mean() / np.maximum(broad, 1.0)) ** share
    return out.clip(0, 255)


def outline(cost):
    """The cheapest closed way around: a ring for each angle (rows)."""
    def walk(first):
        total = np.full(cost.shape, np.inf)
        total[0, first] = cost[0, first]
        back = np.zeros(cost.shape, int)
        for row in range(1, len(cost)):
            before = np.pad(total[row - 1], 1, constant_values=np.inf)
            near = np.stack([before[:-2], before[1:-1], before[2:]])
            step = near.argmin(0)
            back[row] = np.arange(cost.shape[1]) + step - 1
            total[row] = near.min(0) + cost[row]
        ends = total[-1, max(first - 1, 0) : first + 2]
        ring = max(first - 1, 0) + int(ends.argmin())
        path = [ring]
        for row in range(len(cost) - 1, 0, -1):
            path.append(back[row][path[-1]])
        return ends.min(), path[::-1]

    return np.array(min((walk(first) for first in range(0, cost.shape[1], 10)), key=lambda w: w[0])[1])


def quilt(maps, depth, times=2, seed=5, radius=(150, 290)):
    """`maps` (H x W x C arrays of one square size) enlarged alike. `depth`
    (0..255, high in the joints) steers the cuts."""
    rng = np.random.default_rng(seed)
    size = depth.shape[0]
    whole = size * times
    maps = [m.astype(np.float32) for m in maps]
    out = [np.tile(m, (times, times, 1)) for m in maps]
    guide = np.dstack([maps[0], depth * 1.5])
    laid = np.tile(guide, (times, times, 1))
    angle = np.arange(ANGLES) / ANGLES * 2 * np.pi
    ring = np.linspace(radius[0], radius[1], RINGS)
    ring_x = (np.cos(angle)[:, None] * ring).round().astype(int)
    ring_y = (np.sin(angle)[:, None] * ring).round().astype(int)
    reach = radius[1] + 4
    y, x = np.mgrid[-reach : reach + 1, -reach : reach + 1]
    away = np.hypot(x, y)
    turn = (np.arctan2(y, x) / (2 * np.pi) * ANGLES).round().astype(int) % ANGLES
    step = whole // (times * 3)
    spots = [(i * step + (j % 2) * step // 2, j * step) for j in range(times * 3) for i in range(times * 3)]
    used = []
    for index in rng.permutation(len(spots)):
        cx, cy = np.array(spots[index]) + rng.integers(-step // 5, step // 5 + 1, 2)
        under = laid[(cy + ring_y) % whole, (cx + ring_x) % whole]
        best = None
        for _ in range(60):
            sx, sy = rng.integers(0, size, 2)
            shift = np.abs((np.array([sx - cx, sy - cy]) + size // 2) % size - size // 2)
            if shift.max() < size // 6:
                continue
            over = guide[(sy + ring_y) % size, (sx + ring_x) % size]
            cost = np.abs(over - under).mean(-1) + 0.9 * (255 - np.minimum(over, under)[..., 3] / 1.5)
            cheap = np.sort(cost, axis=1)[:, :8].mean()
            # Rather a part of the tile that has not been laid yet.
            for ux, uy in used:
                gap = np.hypot(*((np.array([sx - ux, sy - uy]) + size // 2) % size - size // 2))
                cheap += 25 * max(0.0, 1 - gap / radius[0])
            if best is None or cheap < best[0]:
                best = (cheap, sx, sy, cost)
        _, sx, sy, cost = best
        used.append((sx, sy))
        edge = ring[outline(cost)]
        # Blended over a few texels, so that the cut has no hard edge.
        weight = np.clip((edge[turn] - away) / 5.0 + 0.5, 0, 1)[..., None]
        to = ((cy + y) % whole, (cx + x) % whole)
        of = ((sy + y) % size, (sx + x) % size)
        for target, source in [*zip(out, maps), (laid, guide)]:
            target[to] = target[to] * (1 - weight) + source[of] * weight
    return out
