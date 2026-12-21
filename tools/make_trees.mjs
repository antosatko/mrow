// Builds assets/props/tree*.glb and bush*.glb with EZ-Tree (MIT, github.com/dgreenheck/ez-tree):
// procedural trees with ambientCG bark (CC0) and the package's leaf cards.
// Each tree is scaled to a height, stands on the origin, and keeps two
// primitives: bark (colour and normal maps) and alpha-tested leaves.
//
// Usage (Node 18 or later):
//     npm install --prefix <dir> @dgreenheck/ez-tree three
//     node tools/make_trees.mjs <dir>
//
// Textures load through a stub, since Node has no image decoder: the
// package embeds them as data URIs, which go into the GLB unchanged.

import { writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const OUT = join(resolve(dirname(fileURLToPath(import.meta.url)), ".."), "assets", "props");

// output name: [preset, height in metres, seed, leaf count scale, leaf tint]
// (the tint, optional, multiplies the preset's leaf colour)
// The game picks a tree's model by species from its name (`Species::of_model`
// in crates/mrow-gameplay/src/terrain/vegetation.rs): keep the two in step.
const TREES = {
  tree: ["Oak Medium", 7.5, 11, 0.6],
  "tree-1": ["Ash Medium", 8.0, 23, 0.6],
  "tree-2": ["Pine Medium", 9.0, 37, 0.7],
  "tree-3": ["Aspen Medium", 8.5, 41, 0.6],
  "tree-4": ["Pine Small", 6.5, 53, 0.8],
  "tree-5": ["Oak Small", 5.5, 67, 0.7],
  "tree-6": ["Aspen Small", 6.0, 89, 0.7],
  "tree-7": ["Pine Large", 11.0, 97, 0.6],
  "tree-8": ["Aspen Medium", 9.5, 101, 0.6],
  "tree-9": ["Ash Small", 6.0, 103, 0.7],
  // Bushes, in the order of `Shrub` in vegetation.rs: hazel, juniper,
  // thorn, willow.
  bush: ["Bush 1", 1.7, 71, 1.0],
  "bush-1": ["Bush 2", 1.1, 73, 1.0, [0.6, 0.75, 0.7]],
  "bush-2": ["Bush 3", 1.5, 79, 1.0, [1.1, 1.05, 0.85]],
  "bush-3": ["Bush 1", 2.3, 83, 1.0, [0.95, 1.0, 0.85]],
};

const dir = process.argv[2];
if (!dir) {
  console.error("usage: node tools/make_trees.mjs <dir with node_modules>");
  process.exit(1);
}
const load = (path) => import(pathToFileURL(join(resolve(dir), "node_modules", path)).href);
const THREE = await load("three/build/three.module.js");

// Record each texture's data URI instead of decoding it. EZ-Tree loads its
// textures as it is imported, so this comes first.
THREE.TextureLoader.prototype.load = function (url) {
  const texture = new THREE.Texture();
  texture.userData.src = url;
  return texture;
};
const { Tree } = await load("@dgreenheck/ez-tree/build/ez-tree.es.js");

class Glb {
  constructor() {
    this.chunks = [];
    this.length = 0;
    this.json = {
      asset: { version: "2.0", generator: "tools/make_trees.mjs" },
      scene: 0,
      scenes: [{ nodes: [0] }],
      nodes: [{ name: "tree", mesh: 0 }],
      meshes: [{ name: "tree", primitives: [] }],
      accessors: [],
      bufferViews: [],
      materials: [],
      images: [],
      textures: [],
      samplers: [{ magFilter: 9729, minFilter: 9987 }],
    };
    this.imageIndex = new Map();
  }

  view(bytes, target) {
    const pad = (4 - (this.length % 4)) % 4;
    if (pad) this.push(new Uint8Array(pad));
    const view = { buffer: 0, byteOffset: this.length, byteLength: bytes.byteLength };
    if (target) view.target = target;
    this.push(bytes);
    this.json.bufferViews.push(view);
    return this.json.bufferViews.length - 1;
  }

  push(bytes) {
    this.chunks.push(Buffer.from(bytes.buffer ?? bytes, bytes.byteOffset ?? 0, bytes.byteLength));
    this.length += bytes.byteLength;
  }

  accessor(array, type, index = false) {
    const width = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[type];
    const accessor = {
      bufferView: this.view(array, index ? 34963 : 34962),
      componentType: index ? 5125 : 5126,
      count: array.length / width,
      type,
    };
    if (type === "VEC3" && !index) {
      const min = [Infinity, Infinity, Infinity];
      const max = [-Infinity, -Infinity, -Infinity];
      for (let i = 0; i < array.length; i += 3) {
        for (let k = 0; k < 3; k++) {
          min[k] = Math.min(min[k], array[i + k]);
          max[k] = Math.max(max[k], array[i + k]);
        }
      }
      Object.assign(accessor, { min, max });
    }
    this.json.accessors.push(accessor);
    return this.json.accessors.length - 1;
  }

  texture(src) {
    if (!src) return undefined;
    if (!this.imageIndex.has(src)) {
      const [, mime, data] = src.match(/^data:([^;]+);base64,(.*)$/);
      const image = { bufferView: this.view(Buffer.from(data, "base64")), mimeType: mime };
      this.json.images.push(image);
      this.json.textures.push({ source: this.json.images.length - 1, sampler: 0 });
      this.imageIndex.set(src, this.json.textures.length - 1);
    }
    return { index: this.imageIndex.get(src) };
  }

  primitive(geometry, material) {
    const attributes = {
      POSITION: this.accessor(new Float32Array(geometry.attributes.position.array), "VEC3"),
      NORMAL: this.accessor(new Float32Array(geometry.attributes.normal.array), "VEC3"),
      TEXCOORD_0: this.accessor(new Float32Array(geometry.attributes.uv.array), "VEC2"),
    };
    const indices = this.accessor(new Uint32Array(geometry.index.array), "SCALAR", true);
    this.json.materials.push(material);
    this.json.meshes[0].primitives.push({
      attributes,
      indices,
      material: this.json.materials.length - 1,
    });
  }

  write(path) {
    const pad = (4 - (this.length % 4)) % 4;
    if (pad) this.push(new Uint8Array(pad));
    this.json.buffers = [{ byteLength: this.length }];
    let text = Buffer.from(JSON.stringify(this.json));
    text = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, 0x20)]);
    const header = Buffer.alloc(12);
    header.writeUInt32LE(0x46546c67, 0);
    header.writeUInt32LE(2, 4);
    header.writeUInt32LE(12 + 8 + text.length + 8 + this.length, 8);
    const chunk = (length, type) => {
      const b = Buffer.alloc(8);
      b.writeUInt32LE(length, 0);
      b.writeUInt32LE(type, 4);
      return b;
    };
    writeFileSync(
      path,
      Buffer.concat([header, chunk(text.length, 0x4e4f534a), text, chunk(this.length, 0x004e4942), ...this.chunks]),
    );
  }
}

const linear = (color) => color.clone().convertSRGBToLinear();

for (const [name, [preset, height, seed, leafScale, leafTint]] of Object.entries(TREES)) {
  const tree = new Tree();
  tree.loadPreset(preset);
  tree.options.seed = seed;
  tree.options.leaves.count = Math.round(tree.options.leaves.count * leafScale);
  tree.generate();

  // Stand the tree on the origin and scale it to its height.
  const box = new THREE.Box3().setFromObject(tree);
  const scale = height / (box.max.y - box.min.y);
  const fit = new THREE.Matrix4()
    .makeScale(scale, scale, scale)
    .multiply(new THREE.Matrix4().makeTranslation(-(box.min.x + box.max.x) / 2, -box.min.y, -(box.min.z + box.max.z) / 2));

  const glb = new Glb();
  let triangles = 0;
  for (const [mesh, leaves] of [
    [tree.branchesMesh, false],
    [tree.leavesMesh, true],
  ]) {
    const geometry = mesh.geometry.clone().applyMatrix4(fit);
    triangles += geometry.index.count / 3;
    const source = mesh.material;
    const tint = source.color ? linear(source.color) : new THREE.Color(1, 1, 1);
    if (leaves && leafTint) tint.multiply(new THREE.Color(...leafTint));
    const material = {
      name: leaves ? "leaves" : "bark",
      pbrMetallicRoughness: {
        baseColorFactor: [tint.r, tint.g, tint.b, 1],
        baseColorTexture: glb.texture(source.map?.userData.src),
        metallicFactor: 0,
        roughnessFactor: leaves ? 0.7 : 0.95,
      },
    };
    const normal = glb.texture(source.normalMap?.userData.src);
    if (normal) material.normalTexture = normal;
    if (leaves) {
      material.alphaMode = "MASK";
      material.alphaCutoff = source.alphaTest || 0.5;
      material.doubleSided = true;
    }
    glb.primitive(geometry, material);
  }
  const path = join(OUT, `${name}.glb`);
  glb.write(path);
  console.log(`wrote ${name}.glb: ${preset}, ${triangles} triangles`);
}
