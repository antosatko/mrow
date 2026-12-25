"""Fire, smoke, dust, sparks, tracers, rain and fireflies: meshes of cards
rebuilt for every frame from closed formulas, so any frame renders alone."""

import math

import bpy
import numpy as np
from mathutils import Vector

import stage
from air import light
from cars import WHEEL_Y
from stage import FPS, Graph

FIRE, BLAST, BALL, FLAME, PUFF, WISP, GLOW = range(7)
FX = stage.ASSETS / "textures" / "effects"


def _cells(kind, k):
    """The lower left corner and the size of frame `k` in its sheet, V up."""
    k = k.astype(int)
    u, v = np.zeros(len(k)), np.zeros(len(k))
    w, h = np.ones(len(k)), np.ones(len(k))
    for q, (x0, y0, cols, rows, sheet_w, sheet_h) in {
        FIRE: (0, 0, 5, 5, 0.5, 0.5), BLAST: (0.5, 0, 5, 5, 0.5, 0.5), BALL: (0, 0.5, 8, 8, 0.5, 0.5), FLAME: (0.5, 0.5, 8, 4, 0.5, 0.5),
        PUFF: (0, 0, 8, 4, 1, 0.5), WISP: (0, 0.5, 8, 4, 1, 0.5),
    }.items():
        m = kind == q
        c, r = k[m] % cols, (k[m] // cols) % rows
        w[m], h[m] = sheet_w / cols, sheet_h / rows
        u[m] = x0 + c * w[m]
        v[m] = 1 - (y0 + (r + 1) * h[m])
    return u, v, w, h


COUNT = {FIRE: 25, BLAST: 25, BALL: 64, FLAME: 32, PUFF: 32, WISP: 32, GLOW: 1}


class Sprites:
    """Cards that face the camera, sorted far to near."""

    KEYS = ("birth", "life", "x", "y", "z", "vx", "vy", "vz", "drag", "fall", "s0", "s1", "turn", "spin", "kind", "r", "g", "b", "a", "shine", "rise", "loop", "tall")

    def __init__(self, sun=(0, 0, 1), sun_colour=(1, 0.8, 0.6), ambient=(0.2, 0.22, 0.28), wind=(0.6, 0.2, 0)):
        self.rows = []
        self.sun, self.sun_colour, self.ambient, self.wind = Vector(sun).normalized(), np.array(sun_colour), np.array(ambient), np.array(wind)
        self.object = None

    def add(self, birth, at, kind=PUFF, life=2.0, v=(0, 0, 0), drag=1.5, fall=0.0, size=(0.5, 2.0), turn=0.0, spin=0.0, colour=(1, 1, 1), alpha=1.0, shine=1.0, rise=0.08, loop=0.0, tall=1.0):
        self.rows.append((birth, life, *at, *v, drag, fall, size[0], size[1], turn, spin, kind, *colour, alpha, shine, rise, loop, tall))

    def _material(self):
        m = bpy.data.materials.new("cards")
        n, _ = stage.nodes(m)
        g = Graph(m.node_tree)
        n.remove(n["Principled BSDF"])
        uv, uv2, own = (g.node("UVMap", uv_map=k).outputs[0] for k in ("a", "b", "own"))
        blend = g.node("Attribute", attribute_name="blend").outputs["Fac"]
        tint = g.node("Attribute", attribute_name="tint")
        sides, ends = (g.node("Attribute", attribute_name=k) for k in ("sides", "ends"))
        which = g.node("Attribute", attribute_name="which").outputs["Fac"]

        def sheet(name, data):
            p, q = (g.image(FX / name, c, data, "CLIP") for c in (uv, uv2))
            return g.mix(blend, p.outputs[0], q.outputs[0]), g.math("ADD", g.math("MULTIPLY", p.outputs[1], g.math("SUBTRACT", 1.0, blend)), g.math("MULTIPLY", q.outputs[1], blend))

        fire, fire_a = sheet("fire.webp", False)
        side, below = sheet("puff_sides.png", True)
        end, _ = sheet("puff_ends.png", True)
        s, e = g.node("SeparateColor", {0: side}), g.node("SeparateColor", {0: end})
        ws, we = g.node("SeparateColor", {0: sides.outputs["Color"]}), g.node("SeparateColor", {0: ends.outputs["Color"]})
        lit = 0.0
        for a, b in ((s.outputs[0], ws.outputs[0]), (s.outputs[1], ws.outputs[1]), (s.outputs[2], ws.outputs[2]), (below, sides.outputs["Alpha"]), (e.outputs[0], we.outputs[0]), (e.outputs[1], we.outputs[1])):
            lit = g.math("MULTIPLY_ADD", a, b, lit)
        shine = g.node("Attribute", attribute_name="shine").outputs["Fac"]
        smoke = g.vec("MULTIPLY", tint.outputs["Color"], g.vec("ADD", g.vec("SCALE", g.node("Attribute", attribute_name="sunlight").outputs["Color"], scale=lit), g.vec("SCALE", g.node("Attribute", attribute_name="skylight").outputs["Color"], scale=g.math("MULTIPLY_ADD", s.outputs[2], 0.6, 0.4))))
        # The sheet's reds would turn pink in AgX.
        raw = g.node("SeparateColor", {0: fire})
        warm = g.math("MULTIPLY", raw.outputs[0], 0.34)
        fire = g.node("CombineColor", {0: raw.outputs[0], 1: g.math("MAXIMUM", raw.outputs[1], warm), 2: g.math("MINIMUM", raw.outputs[2], g.math("MULTIPLY", raw.outputs[1], 0.8))}).outputs[0]
        hot = g.vec("SCALE", g.vec("MULTIPLY", fire, tint.outputs["Color"]), scale=shine)
        centre = g.vec("LENGTH", g.vec("SUBTRACT", own, (0.5, 0.5, 0)))
        halo = g.math("POWER", g.step(centre, 0.5, 0.0), 3.0)
        glow = g.vec("SCALE", tint.outputs["Color"], scale=shine)
        is_smoke = g.math("COMPARE", which, 1.0, 0.1)
        is_glow = g.math("COMPARE", which, 2.0, 0.1)
        colour = g.mix(is_glow, g.mix(is_smoke, hot, smoke), glow)
        alpha = g.node("Mix", {0: is_glow, 2: g.node("Mix", {0: is_smoke, 2: fire_a, 3: e.outputs[2]}), 3: halo})
        thick = g.math("MULTIPLY", alpha.outputs[0], tint.outputs["Alpha"], clamp=True)
        shader = g.node("MixShader", {0: thick, 1: g.node("BsdfTransparent"), 2: g.node("Emission", {0: colour})})
        g.put(next(x for x in n if x.type == "OUTPUT_MATERIAL").inputs[0], shader)
        m.surface_render_method = "BLENDED"
        m.show_transparent_back = True
        return m

    def update(self, frame, eye):
        """Rebuilds the cards for a frame as `eye` (a matrix) sees them."""
        if not self.rows:
            return
        if self.object is None:
            self.data = np.array(self.rows, float)
            self.skin = self._material()
            self.object = bpy.data.objects.new("cards", bpy.data.meshes.new("cards"))
            stage.scene().collection.objects.link(self.object)
            self.object.visible_shadow = False
        d = {k: self.data[:, i] for i, k in enumerate(self.KEYS)}
        t = (frame - 1) / FPS - d["birth"]
        on = (t >= 0) & (t < d["life"])
        old = self.object.data
        mesh = bpy.data.meshes.new("cards")
        mesh.materials.append(self.skin)
        self.object.data = mesh
        bpy.data.meshes.remove(old)
        if not on.any():
            return
        d = {k: v[on] for k, v in d.items()}
        t = t[on]
        p = t / d["life"]
        k = np.maximum(d["drag"], 1e-3)
        travel = (1 - np.exp(-k * t)) / k
        pos = np.stack([d["x"] + d["vx"] * travel, d["y"] + d["vy"] * travel, d["z"] + d["vz"] * travel - 0.5 * d["fall"] * t * t], 1)
        smoky = (d["kind"] == PUFF) | (d["kind"] == WISP)
        pos += self.wind[None] * (t - travel)[:, None] * smoky[:, None]
        eye = np.array(eye)
        right, up, back, at = eye[:3, 0], eye[:3, 1], eye[:3, 2], eye[:3, 3]
        depth = ((pos - at) @ -back)
        front = depth > 0.15
        order = np.flatnonzero(front)[np.argsort(-depth[front], kind="stable")]
        d = {k: v[order] for k, v in d.items()}
        t, p, pos, depth, smoky = t[order], p[order], pos[order], depth[order], smoky[order]
        n = len(order)
        if not n:
            return
        size = d["s0"] + (d["s1"] - d["s0"]) * (1 - (1 - p) ** 2.2)
        a = d["turn"] + d["spin"] * t
        ca, sa = np.cos(a)[:, None], np.sin(a)[:, None]
        ax, ay = right * ca + up * sa, up * ca - right * sa
        half = size[:, None] / 2
        tall = d["tall"][:, None]
        corner = np.stack([pos - ax * half - ay * half * tall, pos + ax * half - ay * half * tall, pos + ax * half + ay * half * tall, pos - ax * half + ay * half * tall], 1)
        kind = d["kind"].astype(int)
        total = np.array([COUNT[x] for x in kind])
        pace = np.where(d["loop"] > 0, t * d["loop"] + d["turn"] * 7, p * (total - 1))
        first = np.floor(pace).astype(int) % total
        second = np.where(d["loop"] > 0, (first + 1) % total, np.minimum(first + 1, total - 1))
        u, v, w, h = _cells(kind, first)
        u2, v2, _, _ = _cells(kind, second)
        inset = 0.004
        sx, sy = np.array([inset, 1 - inset, 1 - inset, inset]), np.array([inset, inset, 1 - inset, 1 - inset])
        uv = np.stack([u[:, None] + w[:, None] * sx, v[:, None] + h[:, None] * sy], -1)
        uv2 = np.stack([u2[:, None] + w[:, None] * sx, v2[:, None] + h[:, None] * sy], -1)
        own = np.broadcast_to(np.stack([sx, sy], -1), (n, 4, 2))
        # Smoke fades at both ends of its life and close to the lens.
        fade = np.where(smoky, np.minimum(p / np.maximum(d["rise"], 1e-3), 1) * (1 - p) ** 1.3, np.where(kind == GLOW, np.where(d["rise"] > 0, np.minimum(p / 0.12, 1) * np.minimum((1 - p) / 0.25, 1), 1), np.minimum((1 - p) / 0.25, 1)))
        alpha = d["a"] * fade * np.clip((depth - 0.2) / np.maximum(size * 0.8, 0.5), 0, 1)
        sun = np.array(self.sun)
        lx, ly, lz = ax @ sun, ay @ sun, back @ sun
        sides = np.stack([np.maximum(lx, 0), np.maximum(-lx, 0), np.maximum(ly, 0), np.maximum(-ly, 0)], 1)
        ends = np.stack([np.full(n, max(lz, 0)), np.full(n, max(-lz, 0) * 1.4), np.zeros(n), np.ones(n)], 1)
        which = np.where(smoky, 1.0, np.where(kind == GLOW, 2.0, 0.0))
        mesh.vertices.add(n * 4)
        mesh.vertices.foreach_set("co", corner.astype(np.float32).ravel())
        mesh.loops.add(n * 4)
        mesh.loops.foreach_set("vertex_index", np.arange(n * 4, dtype=np.int32))
        mesh.polygons.add(n)
        mesh.polygons.foreach_set("loop_start", np.arange(0, n * 4, 4, dtype=np.int32))
        for name, x in (("a", uv), ("b", uv2), ("own", own)):
            mesh.uv_layers.new(name=name).data.foreach_set("uv", x.astype(np.float32).ravel())

        def attribute(name, x):
            x = np.repeat(x, 4, 0).astype(np.float32)
            if x.ndim == 1:
                mesh.attributes.new(name, "FLOAT", "POINT").data.foreach_set("value", x)
            else:
                mesh.attributes.new(name, "FLOAT_COLOR", "POINT").data.foreach_set("color", x.ravel())

        one = np.ones((n, 1))
        attribute("tint", np.stack([d["r"], d["g"], d["b"], alpha], 1))
        attribute("sides", sides)
        attribute("ends", ends)
        attribute("sunlight", np.concatenate([one * self.sun_colour, one], 1))
        attribute("skylight", np.concatenate([one * self.ambient, one], 1))
        attribute("shine", d["shine"] * np.where(smoky | (d["rise"] <= 0), 1, np.maximum(1 - p, 0.0) ** 0.5))
        attribute("blend", pace - np.floor(pace))
        attribute("which", which)
        mesh.update()


class Streaks:
    """Bright lines: tracers, sparks and rain."""

    def __init__(self):
        self.rows, self.object, self.rain = [], None, None

    def add(self, birth, life, at, v, long=1.0, wide=0.03, colour=(1, 0.6, 0.2), shine=1.0, fall=0.0, drag=0.0):
        self.rows.append((birth, life, *at, *v, long, wide, *(c * shine for c in colour), fall, drag))

    def pour(self, count=2600, speed=(1.5, 0.5, -13), box=(26, 26, 13), colour=(0.55, 0.65, 0.8), shine=0.35, seed=1, long=0.42, wide=0.006):
        self.rain = (np.random.default_rng(seed).uniform(0, 1, (count, 3)), np.array(speed, float), np.array(box, float), colour, shine, long, wide)

    def _material(self):
        m = bpy.data.materials.new("streaks")
        n, _ = stage.nodes(m)
        g = Graph(m.node_tree)
        n.remove(n["Principled BSDF"])
        tint = g.node("Attribute", attribute_name="tint")
        g.put(next(x for x in n if x.type == "OUTPUT_MATERIAL").inputs[0], g.node("MixShader", {0: tint.outputs["Alpha"], 1: g.node("BsdfTransparent"), 2: g.node("Emission", {0: tint.outputs["Color"]})}))
        m.surface_render_method = "BLENDED"
        return m

    def update(self, frame, eye):
        if not self.rows and self.rain is None:
            return
        if self.object is None:
            self.data = np.array(self.rows, float).reshape(-1, 15)
            self.skin = self._material()
            self.object = bpy.data.objects.new("streaks", bpy.data.meshes.new("streaks"))
            stage.scene().collection.objects.link(self.object)
            self.object.visible_shadow = False
        now = (frame - 1) / FPS
        at = np.array(eye)[:3, 3]
        ahead = -np.array(eye)[:3, 2]
        heads, tails, wides, tints = [], [], [], []
        if len(self.data):
            t = now - self.data[:, 0]
            on = (t >= 0) & (t < self.data[:, 1])
            d, t = self.data[on], t[on]
            if len(d):
                k = np.maximum(d[:, 14:15], 1e-3)
                g_ = np.stack([np.zeros(len(d)), np.zeros(len(d)), d[:, 13]], 1)
                t_ = t[:, None]
                pos = d[:, 2:5] + d[:, 5:8] * (1 - np.exp(-k * t_)) / k - 0.5 * g_ * t_**2
                v = d[:, 5:8] * np.exp(-k * t_) - g_ * t_
                s = np.linalg.norm(v, axis=1, keepdims=True) + 1e-6
                reach = np.minimum(d[:, 8:9], s * t_ + 0.02)
                heads.append(pos)
                tails.append(pos - v / s * reach)
                wides.append(d[:, 9])
                left = np.clip((1 - t / d[:, 1]) * 2.5, 0, 1)
                tints.append(np.concatenate([d[:, 10:13], left[:, None]], 1))
        if self.rain is not None:
            seeds, speed, box, colour, shine, long, wide = self.rain
            p = seeds * box + speed * now
            middle = at + ahead * box[0] * 0.42
            p = (p - middle + box / 2) % box - box / 2 + middle
            heads.append(p)
            tails.append(p - speed / np.linalg.norm(speed) * long)
            wides.append(np.full(len(p), wide))
            near = np.clip((np.linalg.norm(p - at, axis=1) - 0.7) / 2, 0, 1)
            tints.append(np.concatenate([np.tile(np.array(colour) * shine, (len(p), 1)), (0.4 * near)[:, None]], 1))
        old = self.object.data
        mesh = bpy.data.meshes.new("streaks")
        mesh.materials.append(self.skin)
        self.object.data = mesh
        bpy.data.meshes.remove(old)
        if not heads:
            return
        a, b, w, c = np.concatenate(heads), np.concatenate(tails), np.concatenate(wides), np.concatenate(tints)
        n = len(a)
        side = np.cross(a - b, (a + b) / 2 - at)
        side /= np.linalg.norm(side, axis=1, keepdims=True) + 1e-9
        far = np.linalg.norm((a + b) / 2 - at, axis=1)
        side *= np.maximum(w, far * 0.0005)[:, None] / 2
        corner = np.stack([b - side * 0.3, b + side * 0.3, a + side, a - side], 1)
        mesh.vertices.add(n * 4)
        mesh.vertices.foreach_set("co", corner.astype(np.float32).ravel())
        mesh.loops.add(n * 4)
        mesh.loops.foreach_set("vertex_index", np.arange(n * 4, dtype=np.int32))
        mesh.polygons.add(n)
        mesh.polygons.foreach_set("loop_start", np.arange(0, n * 4, 4, dtype=np.int32))
        tail = np.repeat(c[:, None, :], 4, 1)
        tail[:, :2, 3] *= 0.15
        mesh.attributes.new("tint", "FLOAT_COLOR", "POINT").data.foreach_set("color", tail.astype(np.float32).ravel())
        mesh.update()


class Effects:
    """Everything that burns, smokes or sparks in one shot."""

    def __init__(self, sun=(0, 0, 1), sun_colour=(1, 0.8, 0.6), ambient=(0.2, 0.22, 0.28), wind=(0.6, 0.2, 0), seed=1):
        self.cards, self.lines = Sprites(sun, sun_colour, ambient, wind), Streaks()
        self.rng = np.random.default_rng(seed)
        self.flashes = []

    def update(self, frame, eye):
        self.cards.update(frame, eye)
        self.lines.update(frame, eye)

    def spark(self, birth, life, at, v, long, wide, colour, shine, fall=0.0, drag=0.0):
        self.lines.add(birth, life, at, v, long, wide, tuple(c * shine for c in colour), 1.0, fall, drag)

    def flash(self, when, at, power, colour=(1, 0.6, 0.25), life=0.4, size=0.5, frames=300, parent=None, volume=1.0):
        """A light that dies away."""
        o = light("POINT", at, power=0, colour=colour, size=size, volume=volume)
        o.parent = parent
        t = np.arange(frames) / FPS - when
        stage.curve(o.data, "energy", np.where(t >= -1e-6, power * np.exp(-np.maximum(t, 0) / life * 3), 0))
        return o

    def dust(self, car, height, frames, rate=1.0, colour=(0.62, 0.5, 0.36), size=(0.5, 3.4), alpha=0.42, life=1.7, begin=-1.0, lift=0.7, wheels=(2, 3), slow=6.0):
        """What the wheels throw up behind a driven car."""
        r = self.rng
        for i in range(frames):
            m, speed = car.mats[i], car.speed[min(i, len(car.speed) - 1)]
            if speed < slow:
                continue
            back = (m.to_3x3() @ Vector((0, -1, 0))).normalized()
            for k in wheels:
                sx, sy, _ = car.wheels[k]
                p = m @ Vector((sx * car.x, sy * car.z - 0.15, WHEEL_Y))
                ground = float(height(p.x, p.y))
                if p.z - car.r - ground > 0.14:
                    continue
                for _ in range(r.poisson(rate)):
                    j = r.normal(0, 1, 3)
                    at = (p.x + j[0] * 0.15 + back.x * r.uniform(0, speed / FPS), p.y + j[1] * 0.15 + back.y * r.uniform(0, speed / FPS), ground + 0.12)
                    v = back * speed * r.uniform(0.02, 0.22) + Vector((j[0] * 0.5, j[1] * 0.5, lift * r.uniform(0.4, 1.8)))
                    shade = r.uniform(0.8, 1.15)
                    self.cards.add(i / FPS, at, r.choice((PUFF, WISP)), life * r.uniform(0.6, 1.3), v, 1.6, -0.12, (size[0] * r.uniform(0.7, 1.3), size[1] * r.uniform(0.6, 1.3)), r.uniform(0, 6.28), r.uniform(-0.5, 0.5), [c * shade for c in colour], alpha * r.uniform(0.5, 1.1), rise=0.05)

    def clods(self, car, height, frames, rate=1.5, colour=(0.09, 0.06, 0.035), wheels=(2, 3), slow=8.0):
        """Dirt and stones off the wheels."""
        r = self.rng
        for i in range(frames):
            m, speed = car.mats[i], car.speed[min(i, len(car.speed) - 1)]
            if speed < slow:
                continue
            back = (m.to_3x3() @ Vector((0, -1, 0))).normalized()
            for k in wheels:
                sx, sy, _ = car.wheels[k]
                p = m @ Vector((sx * car.x, sy * car.z - 0.2, WHEEL_Y))
                ground = float(height(p.x, p.y))
                if p.z - car.r - ground > 0.14:
                    continue
                for _ in range(r.poisson(rate)):
                    v = back * speed * r.uniform(-0.3, 0.35) + Vector((r.normal(0, 0.9), r.normal(0, 0.9), r.uniform(1.5, 5)))
                    self.lines.add(i / FPS, r.uniform(0.4, 0.9), (p.x, p.y, ground + 0.08), v, 0.07, r.uniform(0.015, 0.05), colour, 1, 9.8)

    def shot(self, when, at, way, power=1.0, light=True, colour=(1, 0.75, 0.4), smoke=0.35, frames=300):
        """A muzzle flash at `at`, blown along `way`."""
        r = self.rng
        way = Vector(way).normalized()
        for i in range(3):
            p = Vector(at) + way * 0.18 * power * (i + 0.6)
            self.cards.add(when, p, BALL, 0.067, way * 6, 1, 0, (0.55 * power * (1 - i * 0.22),) * 2, r.uniform(0, 6.28), 0, (1, 0.8, 0.55), 1.0, 9)
        self.cards.add(when, Vector(at) + way * 0.2 * power, GLOW, 0.07, (0, 0, 0), 1, 0, (2.6 * power,) * 2, 0, 0, colour, 0.32, 3)
        for _ in range(int(4 * power)):
            v = (way + Vector(r.normal(0, 0.14, 3))) * r.uniform(12, 34)
            self.spark(when, r.uniform(0.05, 0.16), at, v, 0.35, 0.012, (1, 0.55, 0.18), 14)
        if smoke:
            self.cards.add(when, Vector(at) + way * 0.4, WISP, 0.9, way * 3.5, 3, -0.2, (0.3 * power, 1.7 * power), r.uniform(0, 6.28), 0.3, (0.75, 0.72, 0.7), smoke * 0.5)
        if light:
            self.flash(when, Vector(at) + way * 0.5, 260 * power**2, (1, 0.62, 0.28), 0.1, 0.12, frames)

    def tracer(self, when, a, b, speed=230.0, colour=(1, 0.55, 0.18), shine=26, wide=0.045, long=5.5):
        way = Vector(b) - Vector(a)
        self.spark(when, way.length / speed, a, way.normalized() * speed, long, wide, colour, shine)

    def puff_up(self, when, at, size=1.0, colour=(0.3, 0.24, 0.18), count=6, up=3.0, alpha=0.6, life=1.8):
        """Earth struck into the air."""
        r = self.rng
        for _ in range(count):
            v = (r.normal(0, 0.9) * size, r.normal(0, 0.9) * size, r.uniform(0.3, 1.2) * up * size**0.5)
            self.cards.add(when + r.uniform(0, 0.05), Vector(at) + Vector((0, 0, 0.1)), r.choice((PUFF, WISP)), life * r.uniform(0.7, 1.3), v, 2.2, 0.3, (0.3 * size, 2.2 * size * r.uniform(0.7, 1.2)), r.uniform(0, 6.28), r.uniform(-0.6, 0.6), colour, alpha, rise=0.03)
        for _ in range(count * 3):
            v = Vector((r.normal(0, 2.4), r.normal(0, 2.4), r.uniform(2, 8))) * size**0.5
            self.lines.add(when, r.uniform(0.5, 1.2), at, v, 0.1, r.uniform(0.03, 0.09) * size**0.5, tuple(c * 0.25 for c in colour), 1, 9.8)

    def explode(self, when, at, size=1.0, power=1.0, smoke=(0.16, 0.14, 0.13), earth=True, frames=300, life=1.0, linger=1.0):
        """A fireball with smoke, sparks, earth and light."""
        r = self.rng
        at = Vector(at)
        for i in range(7):
            j = Vector(r.normal(0, 0.55, 3)) * size
            j.z = abs(j.z) * 0.8
            big = 5.2 * size * (1.0 if i == 0 else r.uniform(0.45, 0.85))
            self.cards.add(when + (0 if i == 0 else r.uniform(0, 0.12)), at + (Vector((0, 0, size * 0.9)) if i == 0 else j + Vector((0, 0, 0.4))), FIRE if i % 2 == 0 else BLAST, life * r.uniform(0.75, 1.25), j * 2.2 + Vector((0, 0, 1.6 * size)), 1.8, 0, (big * 0.75, big * 1.25), r.uniform(0, 6.28), r.uniform(-0.4, 0.4), (1, 0.8, 0.58), 1.0, 4.6 * power)
        self.cards.add(when, at + Vector((0, 0, size)), GLOW, 0.3, (0, 0, 0), 1, 0, (15 * size,) * 2, 0, 0, (1, 0.5, 0.2), 0.4, 2.2)
        for i in range(12):
            a = r.uniform(0, 6.28)
            v = (math.cos(a) * r.uniform(0.5, 3.2) * size, math.sin(a) * r.uniform(0.5, 3.2) * size, r.uniform(1.2, 5) * size**0.7)
            self.cards.add(when + r.uniform(0.08, 0.35), at + Vector((v[0] * 0.2, v[1] * 0.2, 0.5 * size)), r.choice((PUFF, WISP)), linger * r.uniform(2, 3.6), v, 1.3, -0.25, (1.2 * size, 5.4 * size * r.uniform(0.7, 1.2)), r.uniform(0, 6.28), r.uniform(-0.3, 0.3), [c * r.uniform(0.75, 1.3) for c in smoke], 0.75, rise=0.1)
        for _ in range(int(60 * size**0.5)):
            v = Vector(r.normal(0, 1, 3))
            v.z = abs(v.z) + 0.25
            v = v.normalized() * r.uniform(5, 24) * size**0.5
            self.spark(when, r.uniform(0.3, 1.3), at + v * 0.03, v, 0.5, r.uniform(0.015, 0.045), (1, 0.42, 0.1), r.uniform(6, 26), 9.8, 0.7)
        if earth:
            self.puff_up(when, at, 1.5 * size, (0.24, 0.19, 0.14), 6, 5)
        self.flash(when, at + Vector((0, 0, 1.5 * size)), 9000 * power * size**2, (1, 0.5, 0.18), 0.75 * life, 0.8 * size, frames)
