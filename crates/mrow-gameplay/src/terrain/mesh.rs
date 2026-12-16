//! Builds one chunk's render mesh, collider heights, and grass maps from
//! the height field. Runs on a task-pool thread, so it only produces plain
//! data.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkCoord,
    height::{ASPHALT, DIRT, GRASS, ROCK, SAND, TerrainHeight},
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
    /// How much grass grows at each vertex, 0 to 1.
    grass: Vec<f32>,
    indices: Vec<u32>,
    /// Collider heights, indexed `[x][z]` as `Collider::heightfield` expects.
    pub heights: Vec<Vec<f32>>,
}

/// The collider for a chunk's `heights`, with parry's internal-edge fix so
/// wheels and the body slide across cell edges instead of catching on them.
pub fn ground_collider(heights: Vec<Vec<f32>>) -> avian3d::prelude::Collider {
    use avian3d::parry::{
        shape::{HeightFieldFlags, SharedShape},
        utils::Array2,
    };
    let rows = heights.len();
    let columns = heights[0].len();
    let data: Vec<f32> = heights.into_iter().flatten().collect();
    SharedShape::heightfield_with_flags(
        Array2::new(rows, columns, data),
        Vec3::new(CHUNK_SIZE, 1.0, CHUNK_SIZE),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    )
    .into()
}

impl ChunkData {
    pub fn generate(height: &TerrainHeight, coord: ChunkCoord) -> Self {
        let center = coord.center();
        let verts = CHUNK_CELLS + 1;
        let step = CHUNK_SIZE / CHUNK_CELLS as f32;
        let mut positions = Vec::with_capacity(verts * verts);
        let mut normals = Vec::with_capacity(verts * verts);
        let mut colors = Vec::with_capacity(verts * verts);
        let mut weights_a = Vec::with_capacity(verts * verts);
        let mut weights_b = Vec::with_capacity(verts * verts);
        let mut grass = Vec::with_capacity(verts * verts);
        let mut heights = vec![vec![0.0; verts]; verts];

        // Heights with a one-cell border, so normals come from the grid
        // (the same central differences `TerrainHeight::normal` takes)
        // instead of four more samples per vertex.
        let border = verts + 2;
        let grid: Vec<f32> = (0..border * border)
            .map(|index| {
                let (ix, iz) = (index % border, index / border);
                let x = center.x + (ix as f32 - 1.0) * step - CHUNK_SIZE * 0.5;
                let z = center.y + (iz as f32 - 1.0) * step - CHUNK_SIZE * 0.5;
                height.height(x, z)
            })
            .collect();
        let at = |ix: usize, iz: usize| grid[(iz + 1) * border + ix + 1];

        // Row-major in z, then x.
        for iz in 0..verts {
            for ix in 0..verts {
                let local_x = ix as f32 * step - CHUNK_SIZE * 0.5;
                let local_z = iz as f32 * step - CHUNK_SIZE * 0.5;
                let x = center.x + local_x;
                let z = center.y + local_z;
                let y = at(ix, iz);
                let dx = grid[(iz + 1) * border + ix + 2] - grid[(iz + 1) * border + ix];
                let dz = grid[(iz + 2) * border + ix + 1] - grid[iz * border + ix + 1];
                let normal = Vec3::new(-dx, 2.0 * step, -dz).normalize();
                positions.push([local_x, y, local_z]);
                normals.push(normal.to_array());
                let biome = height.biomes.params(x, z);
                let ground = height.ground(x, z, y, normal, &biome);
                let w = ground.weights;
                // Sparse where it is dry, thinner in the shade of forests,
                // and only where the ground is mostly grass.
                let lush = smoothstep(0.05, 0.45, biome.moisture);
                let shade = 1.0 - 0.45 * smoothstep(0.6, 0.9, biome.moisture);
                let grassy = smoothstep(0.4, 0.85, w[GRASS]) * lush * shade;
                // Alpha carries the asphalt weight, or the wild flowers'
                // negated: they never share ground (`ground.wesl`).
                let flowers = grassy * height.flowers(x, z, biome.moisture);
                let alpha = if w[ASPHALT] > 0.0 {
                    w[ASPHALT]
                } else {
                    -flowers
                };
                colors.push(ground.tint.extend(alpha).to_array());
                weights_a.push([w[GRASS], w[DIRT]]);
                weights_b.push([w[ROCK], w[SAND]]);
                grass.push(grassy);
                heights[ix][iz] = y;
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
            grass,
            indices,
            heights,
        }
    }

    pub fn mesh(&self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.weights_a.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.weights_b.clone())
        .with_inserted_indices(Indices::U32(self.indices.clone()))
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

    /// Grass density at each grass texel.
    pub fn grass_density(&self, texels: usize) -> Vec<f32> {
        self.resample(|index| self.grass[index], texels)
    }
}
