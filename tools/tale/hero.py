"""The hero of the trailer, put together from the game's parts for each stage of its journey."""

from stage import *

# What the hero wears at each stage of its journey, by slot; every stage keeps
# what the ones before it brought unless it brings something better.
STAGES = [
    {k: "hatch" for k in ("nose", "sides", "tail", "cabin", "front-bumper", "rear-bumper", "arches", "skirts")} | {"rims": "steel", "tyres": "road", "engine": "stock", "wing": "hatch"},
    {"gun": "machine-gun", "front-bumper": "bullbar"},
    {"rims": "beadlock", "tyres": "mud", "arches": "fenders", "skirts": "sliders", "back": None},
    {"nose": "plated", "sides": "plated", "armour": "slat", "gun": "cannon"},
    {"tail": "plated", "engine": "turbine", "rear-bumper": "bar", "armour": "heavy", "arches": "bolted", "wing": None, "back": "rocket-boost"},
]
TEAL, CREAM = rgba(0.010, 0.235, 0.300), rgba(0.78, 0.65, 0.43)


def wearing(stage):
    worn = {}
    for step in STAGES[: stage + 1]:
        worn |= step
    return {slot: key for slot, key in worn.items() if key}


class Hero:
    """The little blue and cream hatchback, at a stage of its journey."""

    AXLE = (0.73, 1.16)
    WHEEL = 0.31
    # From the ground to the model's middle when it stands.
    STANDS = 0.80

    def __init__(self, stage=4, dirt=None):
        self.stage, self.worn = stage, wearing(stage)
        self.dirt = 0.12 + 0.13 * stage if dirt is None else dirt
        self.body = link(bpy.data.objects.new("hero", None))
        self.body.rotation_mode = "QUATERNION"
        big = self.worn["tyres"] == "mud"
        self.radius = self.WHEEL * (1.12 if big else 1.0)
        for slot, key in self.worn.items():
            if slot in ("gun", "rims", "tyres", "back"):
                continue
            path = f"parts/{slot}-{key}.glb"
            if (ASSETS / path).exists():
                for o in self._part(path):
                    o.parent = self.body
                    if slot == "wing":
                        o.location = (0, -1.62, 0.62)
        self.wheels = []
        wheel = [(o, o.data) for slot in ("rims", "tyres") for o in self._part(f"parts/{slot}-{self.worn[slot]}.glb")]
        for i, (side, end) in enumerate(((-1, 1), (1, 1), (-1, -1), (1, -1))):
            hub = link(bpy.data.objects.new(f"hub-{i}", None))
            hub.parent, hub.rotation_mode = self.body, "XYZ"
            hub.location = (side * (self.AXLE[0] + 0.03 * big), end * self.AXLE[1], self.WHEEL - self.STANDS)
            spin = link(bpy.data.objects.new(f"spin-{i}", None))
            spin.parent, spin.rotation_mode = hub, "XYZ"
            for o, data in wheel:
                w = link(bpy.data.objects.new("wheel", data))
                w.parent = spin
                w.rotation_euler, w.scale = (0, 0, math.pi if side < 0 else 0), (self.radius,) * 3
            self.wheels.append((hub, spin, side))
        for o, _ in wheel:
            bpy.data.objects.remove(o)
        self.mount = link(bpy.data.objects.new("mount", None))
        self.mount.parent, self.mount.location = self.body, (0, -0.2, 0.72)
        if "gun" in self.worn:
            for o in self._part(f"weapons/{self.worn['gun']}.glb"):
                if not o.data.materials:  # The barrels the game heats up.
                    o.data.materials.append(material("barrel", lambda n: n.add("ShaderNodeBsdfPrincipled", {"Base Color": rgba(0.045, 0.045, 0.050), "Metallic": 0.9, "Roughness": 0.34}).outputs[0]))
                o.parent = self.mount
                if not o.name.startswith("0"):
                    o.location = (0, 0, 0.32) if self.worn["gun"] == "machine-gun" else (0, 0.35, 0.22)
        if "back" in self.worn:
            for o in self._part(f"utilities/{self.worn['back']}.glb"):
                o.parent, o.location, o.scale = self.body, (0, -1.93, 0.08), (0.72,) * 3
        self._lamps()

    def _part(self, path):
        parts = [o for o in load(path) if o.type == "MESH"]
        done = {}
        for o in parts:
            o.matrix_world = Matrix.Identity(4)
            painted = "paint" in o.name.lower() and "rims" not in path
            for i, m in enumerate(o.data.materials):
                if (m.name, painted) not in done:
                    done[m.name, painted] = self._finish(m.copy(), painted)
                o.data.materials[i] = done[m.name, painted]
        return parts

    def _finish(self, m, painted):
        """The two colours where there is paint, and the road's dirt over all."""
        n = Nodes(m.node_tree)
        bsdf = next(x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED")
        socket = bsdf.inputs["Base Color"]
        colour = socket.links[0].from_socket if socket.links else tuple(socket.default_value)
        at = n.add("ShaderNodeTexCoord").outputs["Object"]
        z = n.add("ShaderNodeSeparateXYZ", {0: at}).outputs[2]
        if painted:
            coat = n.mix(n.ramp(z, -0.058, -0.052), CREAM, TEAL)
            shade = n.add("ShaderNodeMix", {0: 1.0, 6: colour, 7: rgba(1.66, 1.66, 1.66)}, data_type="RGBA", blend_type="MULTIPLY").outputs[2]
            coated = n.add("ShaderNodeMix", {0: 1.0, 6: coat, 7: shade}, data_type="RGBA", blend_type="MULTIPLY").outputs[2]
            metal = bsdf.inputs["Metallic"].links
            colour = n.mix(metal[0].from_socket, coated, colour) if metal else coated
            bsdf.inputs["Coat Weight"].default_value = 0.6 - 0.09 * self.stage
            bsdf.inputs["Coat Roughness"].default_value = 0.05
        dirt = n.math("MULTIPLY", n.ramp(n.math("ADD", n.noise(at, 3.4, 8.0, 0.66), n.math("MULTIPLY", z, -0.32)), 0.46, 0.80), self.dirt, clamp=True)
        n.set(socket, n.mix(dirt, colour, rgba(0.060, 0.045, 0.032)))
        return in_fog(m)

    def _lamps(self):
        self.glows, self.beams = [], []
        glow = lambda name, colour, power: material(name, lambda n: n.add("ShaderNodeEmission", {0: colour, 1: power}).outputs[0])
        left, right = (glow(f"head-glow-{k}", rgba(1.0, 0.86, 0.62), 34.0) for k in range(2))
        red = glow("tail-glow", rgba(1.0, 0.03, 0.015), 6.0)
        for m in (left, right, red):
            node = next(n for n in m.node_tree.nodes if n.type == "EMISSION")
            self.glows.append((node.inputs[1], m.node_tree, node.inputs[1].default_value))
        for side in (-1, 1):
            for at, size, m in (((side * 0.60, 1.835, -0.03), (0.100, 0.004, 0.050), left if side < 0 else right), ((side * 0.66, -1.90, -0.02), (0.085, 0.008, 0.045), red)):
                corner = np.array([[a, b, c] for c in (-1, 1) for b in (-1, 1) for a in (-1, 1)], float) * size
                box = mesh("lamp", corner, [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]], m, smooth=False)
                box.parent, box.location = self.body, at
            data = bpy.data.lights.new("beam", "SPOT")
            data.energy, data.color, data.spot_size, data.spot_blend, data.shadow_soft_size = 700, (1.0, 0.84, 0.60), math.radians(58), 0.8, 0.06
            self.beams.append((data, data.energy))
            o = link(bpy.data.objects.new("beam", data))
            o.parent, o.location = self.body, (side * 0.60, 1.95, -0.03)
            o.rotation_euler = (math.radians(84), 0, side * math.radians(-3))
