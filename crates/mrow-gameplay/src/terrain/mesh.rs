//! Builds one chunk's render mesh, collider, and grass maps from the height
//! field. Runs on a task-pool thread, so it only produces plain data.

use avian3d::{
    parry::{
        shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags, SharedShape},
        utils::Array2,
    },
    prelude::Collider,
};
use bevy::prelude::*;

use super::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkCoord,
    farmland::Crop,
    footing::Footing,
    height::{ASPHALT, DIRT, GRASS, MUD, ROCK, SAND, SOIL, TerrainHeight},
    openings::Openings,
    patch::{Patch, STEP},
    smoothstep,
};

/// Generated data for one chunk, in coordinates local to its centre.
pub struct ChunkData {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) normals: Vec<[f32; 3]>,
    /// Grass tint per vertex (`ground.wesl`).
    pub(super) colors: Vec<[f32; 4]>,
    /// Ground-kind weights per vertex: grass and dirt, then rock and sand.
    pub(super) weights_a: Vec<[f32; 2]>,
    pub(super) weights_b: Vec<[f32; 2]>,
    /// The field at each vertex: the direction of its rows in x and z, its
    /// crop in y, and the soil's weight less the mud's in w (`ground.wesl`).
    pub(super) fields: Vec<[f32; 4]>,
    /// How the ground drives at each vertex.
    pub(super) footing: Vec<Footing>,
    /// How much grass grows at each vertex, 0 to 1.
    grass: Vec<f32>,
    /// The same for wheat, for greens, for a town's mown lawns, and for the
    /// tall grass of shores.
    crops: [Vec<f32>; 4],
    /// Collider heights, by x and then z as the heightfield shape stores them.
    heights: Vec<f32>,
    /// Where tunnels' portals leave the ground open.
    pub(super) openings: Openings,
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
        let mut footing = Vec::with_capacity(verts * verts);
        let mut grass = Vec::with_capacity(verts * verts);
        let mut crops = [const { Vec::new() }; 4];
        let mut heights = vec![0.0; verts * verts];
        let patch = Patch::new(height, coord);
        let openings = Openings::new(height, coord);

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
                let bare = openings.bare(ix, iz);
                let grown = if bare { 0.0 } else { lush * shade };
                let grassy = smoothstep(0.4, 0.85, w[GRASS]) * grown;
                // Alpha carries the asphalt weight, or the wild flowers'
                // negated: they never share ground (`ground.wesl`).
                let mown = (built.town.as_ref()).map_or(0.0, |town| town.mown(world));
                let flowers = grassy
                    * (1.0 - 0.85 * mown)
                    * height.flowers(world.x, world.y, biome.moisture, built.road.as_ref());
                let alpha = if w[ASPHALT] > 0.0 {
                    w[ASPHALT]
                } else {
                    -flowers
                };
                colors.push(ground.tint.extend(alpha).to_array());
                weights_a.push([w[GRASS], w[DIRT]]);
                weights_b.push([w[ROCK], w[SAND]]);
                grass.push(grassy * (1.0 - mown));
                crops[2].push(smoothstep(0.55, 0.9, w[GRASS]) * mown * f32::from(!bare));
                crops[3].push(ground.sedge * (1.0 - mown) * f32::from(!bare));
                footing.push(Footing::blend(&w));
                let crop = ground.field.map(|field| field.crop);
                // Mud and soil share w: mud never lies on a field's soil.
                let soil = w[SOIL] - w[MUD];
                // In a town the tangent's direction carries its paving
                // instead of a field's rows (`ground.wesl`).
                if let Some(paving) = ground.paving {
                    // Never quite zero, so the shader knows the whole town,
                    // a road running in included, by a turn above one degree.
                    let turn = (2.0 + (28.0 + 40.0 * paving.cobbles) * paving.town).to_radians();
                    let (below, ahead) = turn.sin_cos();
                    fields.push([ahead, -below, paving.pavement * 0.8, soil]);
                } else {
                    fields.push(ground.field.map_or([1.0, 0.0, 0.0, soil], |field| {
                        // The vertex shader normalizes these three.
                        let kind = match field.crop {
                            Crop::Ploughed => 0.0,
                            Crop::Stubble => 0.25,
                            Crop::Greens => 0.5,
                            Crop::Wheat => 0.75,
                        };
                        let rows = field.rows * f32::sqrt(1.0 - kind * kind);
                        [rows.x, kind, rows.y, soil]
                    }));
                }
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

        Self {
            positions,
            normals,
            colors,
            weights_a,
            weights_b,
            fields,
            footing,
            grass,
            crops,
            heights,
            openings,
        }
    }

    /// The chunk's render meshes, finest first (`lod.rs`), and collider.
    pub fn build(self) -> (Vec<(Mesh, super::lod::GroundLevel)>, Collider) {
        let meshes = self.level_meshes();
        (meshes, ground_collider(self.heights, &self.openings))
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

    /// Density at each grass texel of wheat, then greens, lawns and tall
    /// shore grass.
    pub fn crop_density(&self, texels: usize) -> [Vec<f32>; 4] {
        [0, 1, 2, 3].map(|crop| self.resample(|index| self.crops[crop][index], texels))
    }

    /// Grass density at each grass texel.
    pub fn grass_density(&self, texels: usize) -> Vec<f32> {
        self.resample(|index| self.grass[index], texels)
    }
}

/// The collider for a chunk's `heights`, with parry's internal-edge fix so
/// wheels and the body slide across cell edges instead of catching on them.
fn ground_collider(heights: Vec<f32>, openings: &Openings) -> Collider {
    const VERTS: usize = CHUNK_CELLS + 1;
    let mut field = HeightField::with_flags(
        Array2::new(VERTS, VERTS, heights),
        Vec3::new(CHUNK_SIZE, 1.0, CHUNK_SIZE),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    );
    if !openings.is_empty() {
        for z in 0..CHUNK_CELLS {
            for x in 0..CHUNK_CELLS {
                if openings.open(x as i32, z as i32) {
                    field.set_cell_status(z, x, HeightFieldCellStatus::CELL_REMOVED);
                }
            }
        }
    }
    SharedShape::new(field).into()
}
