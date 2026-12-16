//! Builds one chunk's render mesh, collider, and grass maps from the height
//! field. Runs on a task-pool thread, so it only produces plain data.

use avian3d::{
    parry::{
        shape::{HeightFieldFlags, SharedShape},
        utils::Array2,
    },
    prelude::Collider,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkCoord,
    farmland::Crop,
    height::{ASPHALT, DIRT, GRASS, ROCK, SAND, SOIL, TerrainHeight},
    patch::{Patch, STEP},
    smoothstep,
};

/// Generated data for one chunk, in coordinates local to its centre.
pub struct ChunkData {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Grass tint per vertex (`ground.wesl`).
    colors: Vec<[f32; 4]>,
    /// Ground-kind weights per vertex: grass and dirt, then rock and sand.
    weights_a: Vec<[f32; 2]>,
    weights_b: Vec<[f32; 2]>,
    /// The field at each vertex: the direction of its rows in x and z, its
    /// crop in y, and the soil's weight in w (`ground.wesl`).
    fields: Vec<[f32; 4]>,
    /// How much grass grows at each vertex, 0 to 1.
    grass: Vec<f32>,
    /// The same for wheat and for greens.
    crops: [Vec<f32>; 2],
    indices: Vec<u32>,
    /// Collider heights, by x and then z as the heightfield shape stores them.
    heights: Vec<f32>,
}

impl ChunkData {
    pub fn generate(height: &TerrainHeight, coord: ChunkCoord) -> Self {
        let center = coord.center();
        let verts = CHUNK_CELLS + 1;
        let mut positions = Vec::with_capacity(verts * verts);
        let mut normals = Vec::with_capacity(verts * verts);
        let mut colors = Vec::with_capacity(verts * verts);
        let mut weights_a = Vec::with_capacity(verts * verts);
        let mut weights_b = Vec::with_capacity(verts * verts);
        let mut fields = Vec::with_capacity(verts * verts);
        let mut grass = Vec::with_capacity(verts * verts);
        let mut crops = [const { Vec::new() }; 2];
        let mut heights = vec![0.0; verts * verts];
        let patch = Patch::new(height, coord);

        // Row-major in z, then x.
        for iz in 0..verts {
            for ix in 0..verts {
                let local = Vec2::new(ix as f32, iz as f32) * STEP - CHUNK_SIZE * 0.5;
                let world = center + local;
                let y = patch.height(ix, iz);
                let normal = patch.normal(ix, iz);
                positions.push([local.x, y, local.y]);
                normals.push(normal.to_array());
                let (land, built) = (patch.land(ix, iz), patch.built(ix, iz));
                let biome = land.biome();
                let ground = height.ground(world, y, normal, land, built);
                let w = ground.weights;
                // Sparse where it is dry, thinner in the shade of forests,
                // and only where the ground is mostly grass.
                let lush = smoothstep(0.05, 0.45, biome.moisture);
                let shade = 1.0 - 0.45 * smoothstep(0.6, 0.9, biome.moisture);
                let grassy = smoothstep(0.4, 0.85, w[GRASS]) * lush * shade;
                // Alpha carries the asphalt weight, or the wild flowers'
                // negated: they never share ground (`ground.wesl`).
                let flowers =
                    grassy * height.flowers(world.x, world.y, biome.moisture, built.road.as_ref());
                let alpha = if w[ASPHALT] > 0.0 {
                    w[ASPHALT]
                } else {
                    -flowers
                };
                colors.push(ground.tint.extend(alpha).to_array());
                weights_a.push([w[GRASS], w[DIRT]]);
                weights_b.push([w[ROCK], w[SAND]]);
                grass.push(grassy);
                let crop = ground.field.map(|field| field.crop);
                fields.push(ground.field.map_or([1.0, 0.0, 0.0, 0.0], |field| {
                    // The vertex shader normalizes these three.
                    let kind = match field.crop {
                        Crop::Ploughed => 0.0,
                        Crop::Stubble => 0.25,
                        Crop::Greens => 0.5,
                        Crop::Wheat => 0.75,
                    };
                    let rows = field.rows * f32::sqrt(1.0 - kind * kind);
                    [rows.x, kind, rows.y, w[SOIL]]
                }));
                for (densities, kind) in crops.iter_mut().zip([Crop::Wheat, Crop::Greens]) {
                    let grows = crop == Some(kind);
                    densities.push(if grows {
                        smoothstep(0.4, 0.9, w[SOIL])
                    } else {
                        0.0
                    });
                }
                heights[ix * verts + iz] = y;
            }
        }

        let mut indices = Vec::with_capacity(CHUNK_CELLS * CHUNK_CELLS * 6);
        for iz in 0..CHUNK_CELLS {
            for ix in 0..CHUNK_CELLS {
                let a = (iz * verts + ix) as u32;
                let b = a + 1;
                let c = a + verts as u32;
                let d = c + 1;
                // Counter-clockwise seen from above.
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }

        Self {
            positions,
            normals,
            colors,
            weights_a,
            weights_b,
            fields,
            grass,
            crops,
            indices,
            heights,
        }
    }

    /// The chunk's render mesh and collider.
    pub fn build(self) -> (Mesh, Collider) {
        let collider = ground_collider(self.heights);
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.fields)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.weights_a)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.weights_b)
        .with_inserted_indices(Indices::U32(self.indices));
        (mesh, collider)
    }

    /// A per-vertex value sampled bilinearly at the centre of each of
    /// `texels` x `texels` cells, first row at the chunk's -Z edge: the
    /// layout grass fields read.
    pub fn resample(&self, values: impl Fn(usize) -> f32, texels: usize) -> Vec<f32> {
        let verts = CHUNK_CELLS + 1;
        let mut out = Vec::with_capacity(texels * texels);
        for j in 0..texels {
            for i in 0..texels {
                let fx = (i as f32 + 0.5) / texels as f32 * CHUNK_CELLS as f32;
                let fz = (j as f32 + 0.5) / texels as f32 * CHUNK_CELLS as f32;
                let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
                let (x1, z1) = ((x0 + 1).min(verts - 1), (z0 + 1).min(verts - 1));
                let (tx, tz) = (fx.fract(), fz.fract());
                let at = |x: usize, z: usize| values(z * verts + x);
                let near = at(x0, z0) + (at(x1, z0) - at(x0, z0)) * tx;
                let far = at(x0, z1) + (at(x1, z1) - at(x0, z1)) * tx;
                out.push(near + (far - near) * tz);
            }
        }
        out
    }

    /// Ground height at each grass texel.
    pub fn grass_heights(&self, texels: usize) -> Vec<f32> {
        self.resample(|index| self.positions[index][1], texels)
    }

    /// Crop density at each grass texel: wheat, then greens.
    pub fn crop_density(&self, texels: usize) -> [Vec<f32>; 2] {
        [0, 1].map(|crop| self.resample(|index| self.crops[crop][index], texels))
    }

    /// Grass density at each grass texel.
    pub fn grass_density(&self, texels: usize) -> Vec<f32> {
        self.resample(|index| self.grass[index], texels)
    }
}

/// The collider for a chunk's `heights`, with parry's internal-edge fix so
/// wheels and the body slide across cell edges instead of catching on them.
fn ground_collider(heights: Vec<f32>) -> Collider {
    const VERTS: usize = CHUNK_CELLS + 1;
    SharedShape::heightfield_with_flags(
        Array2::new(VERTS, VERTS, heights),
        Vec3::new(CHUNK_SIZE, 1.0, CHUNK_SIZE),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    )
    .into()
}
