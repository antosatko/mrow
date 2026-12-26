"""Spray, columns of water and smoke, thrown once and then left to gravity and drag."""

from spires import COURSE, DECK, HALF, road
from stage import *

def puffs():
    """The look of one soft puff of spray or smoke on a card. Its corner
    attribute `puff` holds a seed, how solid it is and how much it glows: a
    little for sunlight that has wandered through water, a lot for fire."""
    def build(n):
        uv = n.add("ShaderNodeAttribute", attribute_name="card").outputs["Vector"]
        info = n.add("ShaderNodeSeparateXYZ", {0: n.add("ShaderNodeAttribute", attribute_name="puff").outputs["Vector"]}).outputs
        far = n.vec("LENGTH", uv, out=1)
        shift = n.add("ShaderNodeCombineXYZ")
        n.set(shift.inputs[2], n.math("MULTIPLY", info[0], 91.0))
        at = n.vec("ADD", uv, shift.outputs[0])
        cloud = n.noise(at, 1.5, 7.0, 0.62, 0.35)
        body = n.math("ADD", n.math("SUBTRACT", 1.0, far), n.math("MULTIPLY", n.math("SUBTRACT", cloud, 0.5), 2.3))
        solid = n.math("MULTIPLY", n.math("MULTIPLY", n.ramp(body, 0.05, 0.95), n.math("SUBTRACT", 1.0, n.ramp(far, 0.6, 1.0))), info[1])
        white = n.add("ShaderNodeBsdfDiffuse", {0: rgba(0.84, 0.88, 0.91)})
        through = n.add("ShaderNodeBsdfTranslucent", {0: rgba(0.84, 0.88, 0.91)})
        water = n.add("ShaderNodeMixShader", {0: 0.55})
        n.set(water.inputs[1], white.outputs[0])
        n.set(water.inputs[2], through.outputs[0])
        fire = n.add("ShaderNodeEmission", {0: n.mix(n.ramp(info[2], 0.04, 0.12), rgba(1.0, 0.76, 0.55), rgba(1.0, 0.42, 0.10)), 1: n.math("MULTIPLY", info[2], 30.0)})
        lit = n.add("ShaderNodeAddShader")
        n.set(lit.inputs[0], water.outputs[0])
        n.set(lit.inputs[1], fire.outputs[0])
        fogged = n.add("ShaderNodeGroup")
        fogged.node_tree = fog_group()
        n.set(fogged.inputs[0], lit.outputs[0])
        mixed = n.add("ShaderNodeMixShader", {0: solid})
        n.set(mixed.inputs[1], n.add("ShaderNodeBsdfTransparent").outputs[0])
        n.set(mixed.inputs[2], fogged.outputs[0])
        return mixed.outputs[0]
    return bpy.data.materials.get("puff") or material("puff", build, fog=False)


def drops(name, colour=(0.80, 0.86, 0.90)):
    """A cloud of water drops, filled anew each frame with `pour`."""
    def build(n):
        thin = n.add("ShaderNodeBsdfTranslucent", {0: rgba(*colour)})
        body = n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(*colour), "Roughness": 0.18, "IOR": 1.33})
        mixed = n.add("ShaderNodeMixShader", {0: 0.55})
        n.set(mixed.inputs[1], body.outputs[0])
        n.set(mixed.inputs[2], thin.outputs[0])
        return mixed.outputs[0]
    cloud = bpy.data.pointclouds.new(name)
    cloud.materials.append(bpy.data.materials.get("drops") or material("drops", build))
    return link(bpy.data.objects.new(name, cloud))


def pour(o, at, radius, velocity=None):
    """Puts the drops at `at`; `velocity` in m/s blurs them."""
    cloud = o.data
    cloud.resize(len(at))
    if len(at) == 0:
        return
    cloud.attributes["position"].data.foreach_set("vector", at.astype(np.float32).ravel())
    r = cloud.attributes.get("radius") or cloud.attributes.new("radius", "FLOAT", "POINT")
    r.data.foreach_set("value", radius.astype(np.float32))
    if velocity is not None:
        v = cloud.attributes.get("velocity") or cloud.attributes.new("velocity", "FLOAT_VECTOR", "POINT")
        v.data.foreach_set("vector", velocity.astype(np.float32).ravel())
    cloud.update_tag()


WIND = np.array([2.0, 0.5, 0.0])


class Water:
    """All drops and puffs of a shot, each known by its birth; where they are at
    any time follows from that alone, so frames can be rendered in any order."""

    def __init__(self, seed=3, floor=None, rise=-1.1):
        """`floor` is the height drops die at; without it, that of the sea and the
        sea road. Puffs gather speed upwards by `rise`."""
        self.floor, self.rise = floor, rise
        self.rng = np.random.default_rng(seed)
        self.drops, self.puffs = [], []
        self.object = drops("spray")
        self.cards = None

    def throw(self, born, at, velocity, radius, drag):
        n = len(at)
        self.drops.append(np.c_[np.broadcast_to(born, n), at, velocity, np.broadcast_to(radius, n), np.broadcast_to(drag, n)])

    def puff(self, born, at, velocity, size, grow, drag, solid, life, glow=0.0):
        n = len(at)
        wide = lambda v: np.broadcast_to(v, n)
        self.puffs.append(np.c_[wide(born), at, velocity, wide(size), wide(grow), wide(drag), wide(solid), wide(life), wide(glow), self.rng.random(n), self.rng.uniform(0, 6.28, n)])

    def column(self, born, s, side, height, lean=(0, 0), drops=70000, spread=1.0):
        """A shell strikes the sea: a tall jet of thick strands in a low skirt."""
        r = self.rng
        x, y, h = road(s, side)
        up = math.sqrt(2 * 9.81 * height) * 1.22
        right = np.array([math.cos(h), math.sin(h), 0])
        ahead = np.array([-math.sin(h), math.cos(h), 0])
        lean = right * lean[0] + ahead * lean[1]
        # Water leaves in jets, not evenly.
        jets = 130
        turn, out = r.uniform(0, 6.28, jets), np.abs(r.normal(0, 0.13, jets)) * spread
        skirt = r.random(jets) < 0.42
        out = np.where(skirt, r.uniform(0.32, 0.8, jets) * spread, out)
        power = np.where(skirt, r.uniform(0.25, 0.62, jets), r.uniform(0.55, 1.05, jets) * (1 - 0.6 * out))
        k = r.integers(0, jets, drops)
        share = r.random(drops) ** 0.65
        speed = up * power[k] * (0.12 + 0.88 * share)
        way = np.c_[np.cos(turn[k]) * out[k], np.sin(turn[k]) * out[k], np.ones(drops)] + r.normal(0, 0.035, (drops, 3))
        velocity = way * speed[:, None] + lean * (0.4 + 0.6 * share[:, None]) + r.normal(0, 0.35, (drops, 3))
        base = np.array([x, y, 0.0]) + np.c_[np.cos(turn[k]), np.sin(turn[k]), 0 * turn[k]] * (out[k] * 2.2 + 0.3)[:, None] + r.normal(0, 0.18, (drops, 3)) * (1, 1, 0.3)
        self.throw(born + r.random(drops) * 0.10, base, velocity, 0.011 + 0.075 * r.random(drops) ** 5, r.uniform(0.15, 0.75, drops))
        m = 110
        a = r.uniform(0, 6.28, m)
        o = np.abs(r.normal(0, 0.16, m)) * spread
        o[: m // 3] = r.uniform(0.3, 0.8, m // 3) * spread
        p = r.uniform(0.15, 0.95, m) * (1 - 0.6 * o)
        v = np.c_[np.cos(a) * o, np.sin(a) * o, np.ones(m)] * (up * p)[:, None] + lean
        self.puff(born + r.random(m) * 0.08, np.tile([x, y, 0.4], (m, 1)) + r.normal(0, 0.6, (m, 3)) * (1, 1, 0.2), v, r.uniform(0.5, 1.4, m), r.uniform(1.4, 3.0, m), 0.75, r.uniform(0.25, 0.65, m), r.uniform(2.0, 4.0, m))
        # The burst under the water, for an instant.
        self.puff(born, np.array([[x, y, 0.9]] * 7) + r.normal(0, 0.7, (7, 3)), np.tile([0, 0, 6.0], (7, 1)), 1.1, 5.0, 2.0, 0.9, 0.16, glow=1.0)

    def wall(self, born, s, length):
        """A sea that breaks over the road from the left, `length` metres of it."""
        r = self.rng
        def crest(n, wide):
            u = r.random(n)
            x, y, h = road(s + u * length, -5.2 + r.normal(0, wide, n))
            # Higher in some places than in others.
            peak = 0.72 + 0.28 * np.sin(u * 17 + 1) * np.sin(u * 7.3)
            share = r.random(n) ** 0.6
            right, up = r.uniform(4.0, 13.5, n), (3.0 + 8.5 * share) * peak
            along = r.normal(5.0, 1.8, n)
            c, d = np.cos(h), np.sin(h)
            v = np.c_[c * right - d * along, d * right + c * along, up]
            return np.c_[x, y, r.uniform(0.5, 3.2, n)], v, born + 0.10 * u + r.random(n) * 0.16
        at, v, when = crest(190000, 0.5)
        self.throw(when, at, v, 0.008 + 0.055 * r.random(len(at)) ** 5, r.uniform(0.2, 0.8, len(at)))
        at, v, when = crest(270, 0.8)
        self.puff(when, at, v * 0.95, r.uniform(0.4, 1.1, 270), r.uniform(0.9, 1.9, 270), 0.8, r.uniform(0.35, 0.8, 270), r.uniform(1.0, 1.9, 270), glow=0.017)

    def tyres(self, run, step, until, hero):
        """What the wheels throw up from the wet road."""
        r = self.rng
        n = int(until * 26000)
        born = np.sort(r.uniform(0, until, n))
        i = np.minimum((born / step).astype(int), len(run["x"]) - 1)
        wheel = r.integers(0, 4, n)
        side, end = np.where(wheel % 2, 1, -1), np.where(wheel < 2, 1.16, -1.16)
        h, v = run["heading"][i], run["speed"][i]
        c, s = np.cos(h), np.sin(h)
        lx, ly = side * 0.76 + r.normal(0, 0.07, n), end - 0.22
        at = np.c_[run["x"][i] + c * lx - s * ly, run["y"][i] + s * lx + c * ly, np.full(n, DECK + 0.10)]
        slide = np.abs(run["slip"][i])
        back, up = v * r.uniform(0.25, 0.85, n), v * r.uniform(0.02, 0.13, n) * (1 + 3 * slide)
        out = side * v * np.abs(r.normal(0, 0.035, n)) - v * np.sin(run["slip"][i]) * 0.5
        velocity = np.c_[c * out - s * back, s * out + c * back, up] + r.normal(0, 0.3, (n, 3))
        self.throw(born, at, velocity, 0.004 + 0.014 * r.random(n) ** 3, 2.2)
        m = int(until * 95)
        pick = np.sort(r.integers(0, n, m))
        self.puff(born[pick], at[pick] + (0, 0, 0.12), velocity[pick] * (0.75, 0.75, 0.6) + (0, 0, 0.6), 0.22, 1.7, 2.4, r.uniform(0.10, 0.26, m) * (1 + 3 * slide[pick]), r.uniform(0.5, 1.1, m))

    def ready(self):
        self.drops = np.concatenate([np.zeros((0, 9)), *self.drops])
        self.puffs = np.concatenate([np.zeros((0, 15)), *self.puffs])

    @staticmethod
    def _fly(p, v, k, age):
        """Falls through moving air that holds it back by `k` a second."""
        end = WIND + np.array([0, 0, -9.81]) / k[:, None]
        fade = np.exp(-k * age)[:, None]
        return p + end * age[:, None] + (v - end) * (1 - fade) / k[:, None], end + (v - end) * fade

    def show(self, time, eye):
        """Puts everything where it is at `time`, for a camera at `eye`."""
        d = self.drops
        age = time - d[:, 0]
        d = d[(age > 0) & (age < 5)]
        at, velocity = self._fly(d[:, 1:4], d[:, 4:7], d[:, 8], time - d[:, 0])
        near = np.linalg.norm(at - eye, axis=1)
        keep = (at[:, 2] > (self.floor or 0)) & (near > 0.35)
        low = keep & (at[:, 2] < DECK) & (self.floor is None)
        if low.any():
            # On the road, not beside it: the road never turns back on itself.
            i = np.flatnonzero(low)
            s = np.interp(at[i, 1], COURSE[2], COURSE[0])
            x, _, h = road(s)
            keep[i[np.abs(at[i, 0] - x) * np.cos(h) < HALF + 1]] = False
        pour(self.object, at[keep], d[keep, 7], velocity[keep])
        p = self.puffs
        age = time - p[:, 0]
        p = p[(age > 0) & (age < p[:, 11])]
        age = time - p[:, 0]
        # Puffs are light: they rise fast, hang and drift.
        k = p[:, 9]
        fade = np.exp(-k * age)[:, None]
        at = p[:, 1:4] + (p[:, 4:7] - WIND) * (1 - fade) / k[:, None] + WIND * age[:, None] + np.c_[0 * age, 0 * age, self.rise * age**2]
        size = p[:, 7] + p[:, 8] * (1 - np.exp(-1.6 * age))
        to_eye = eye - at
        far = np.linalg.norm(to_eye, axis=1)
        solid = p[:, 10] * np.clip(1 - age / p[:, 11], 0, 1) * np.clip(age / 0.05, 0, 1) * np.clip((far - 0.4) / (0.6 * size + 0.4), 0, 1)
        to_eye /= far[:, None]
        right = np.cross([0, 0, 1.0], to_eye)
        right /= np.linalg.norm(right, axis=1, keepdims=True) + 1e-6
        up = np.cross(to_eye, right)
        a = p[:, 14] + age * 0.35 * np.sign(p[:, 13] - 0.5)
        u = right * np.cos(a)[:, None] + up * np.sin(a)[:, None]
        w = np.cross(to_eye, u)
        corners = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]], float)
        v = at[:, None] + size[:, None, None] * (u[:, None] * corners[None, :, :1] + w[:, None] * corners[None, :, 1:])
        if self.cards:
            import bpy
            old = self.cards.data
            bpy.data.objects.remove(self.cards)
            bpy.data.meshes.remove(old)
        n = len(p)
        self.cards = mesh("puffs", v.reshape(-1, 3), np.arange(n * 4).reshape(n, 4), puffs())
        card = np.tile(np.c_[corners, np.zeros(4)], (n, 1))
        info = np.repeat(np.c_[p[:, 13], solid, p[:, 12] * np.clip(1 - age / p[:, 11], 0, 1)], 4, axis=0)
        for name, data in (("card", card), ("puff", info)):
            self.cards.data.attributes.new(name, "FLOAT_VECTOR", "POINT").data.foreach_set("vector", data.astype(np.float32).ravel())
