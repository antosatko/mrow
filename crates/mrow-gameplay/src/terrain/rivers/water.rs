//! The water surface one chunk draws: a grid laid over its rivers and lakes
//! at the height `WaterSample` gives the water, which is also where cars
//! float, so confluences, mouths and chunks meet without gaps or overlaps;
//! and a strip over each length of roadside canal. The grid reaches a little
//! past the water's edge, under the bank.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{Feature, WaterSample};
use crate::terrain::{CHUNK_SIZE, ChunkCoord, WATER_LEVEL, roads::Channel, smoothstep};

/// How far a surface reaches past the water's edge, under the bank.
const OVERLAP: f32 = 0.8;
/// Squares of the grid along a chunk, 2 m each.
const SQUARES: usize = 32;

/// Water surface triangles for one chunk, in coordinates local to its
/// centre.
#[derive(Default)]
pub struct WaterData {
    positions: Vec<[f32; 3]>,
    /// What the shader needs to know (`sea.wesl`): 0 for the sea's water
    /// and 1 for water above it, how murky it is, how white, and 1.
    looks: Vec<[f32; 4]>,
    /// The current, in metres per second along X and Z.
    currents: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl WaterData {
    /// The surface over `features`, those of the chunk at `coord`, and its
    /// canals, or `None` if it has no water.
    pub fn build(features: &[Feature], canals: &[Channel], coord: ChunkCoord) -> Option<Self> {
        let mut data = Self::default();
        if !features.is_empty() {
            data.sheet(features, coord.center() - CHUNK_SIZE / 2.0);
        }
        for canal in canals {
            data.strip(
                canal
                    .ends
                    .map(|(middle, half)| (middle.xz(), half, middle.y)),
                coord.center(),
            );
        }
        (!data.indices.is_empty()).then_some(data)
    }

    fn vertex(&mut self, position: Vec3, look: [f32; 4], current: Vec2) -> u32 {
        self.positions.push(position.to_array());
        self.looks.push(look);
        self.currents.push(current.to_array());
        self.positions.len() as u32 - 1
    }

    /// The grid over the water of the chunk whose lowest corner is `corner`.
    fn sheet(&mut self, features: &[Feature], corner: Vec2) {
        const SIDE: usize = SQUARES + 1;
        let step = CHUNK_SIZE / SQUARES as f32;
        let local = |i: usize| Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) * step;
        let samples: Vec<WaterSample> = (0..SIDE * SIDE)
            .map(|i| WaterSample::among(features, corner + local(i)))
            .collect();
        let mut vertices = vec![None; SIDE * SIDE];
        for square in 0..SQUARES * SQUARES {
            let first = square / SQUARES * SIDE + square % SQUARES;
            let corners = [first, first + SIDE, first + 1, first + SIDE + 1];
            let near = (corners.iter()).any(|&i| samples[i].outside < OVERLAP);
            // The sea covers what lies as low as it does.
            let above_sea = (corners.iter()).any(|&i| samples[i].surface > WATER_LEVEL + 0.04);
            if !near || !above_sea {
                continue;
            }
            let [a, b, c, d] = corners.map(|i| {
                *vertices[i].get_or_insert_with(|| {
                    let sample = &samples[i];
                    let at = local(i) - CHUNK_SIZE / 2.0;
                    let inland = smoothstep(WATER_LEVEL, WATER_LEVEL + 1.2, sample.surface);
                    let murk = if sample.marsh { 1.0 } else { 0.0 };
                    self.vertex(
                        Vec3::new(at.x, sample.edge(features, corner + local(i)), at.y),
                        [inland, murk, sample.white, 1.0],
                        sample.current,
                    )
                })
            });
            self.indices.extend_from_slice(&[a, b, c, c, b, d]);
        }
    }

    /// A strip between two ends, each a middle, the way from there to its
    /// edge, and a height.
    fn strip(&mut self, ends: [(Vec2, Vec2, f32); 2], center: Vec2) {
        let mut corners = [0; 4];
        for (i, (middle, half, height)) in ends.into_iter().enumerate() {
            let local = middle - center;
            for (j, edge) in [local - half, local + half].into_iter().enumerate() {
                corners[i * 2 + j] = self.vertex(
                    Vec3::new(edge.x, height, edge.y),
                    [1.0, 0.0, 0.0, 1.0],
                    Vec2::ZERO,
                );
            }
        }
        // Counter-clockwise seen from above, whichever way it runs.
        let [left_a, right_a, left_b, right_b] = corners;
        let along = ends[1].0 - ends[0].0;
        if along.perp_dot(ends[0].1) > 0.0 {
            self.indices
                .extend_from_slice(&[left_a, right_a, left_b, left_b, right_a, right_b]);
        } else {
            self.indices
                .extend_from_slice(&[left_a, left_b, right_a, left_b, right_b, right_a]);
        }
    }

    pub fn mesh(self) -> Mesh {
        let count = self.positions.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.currents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.looks)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
