//! The water surfaces one chunk draws: a strip over each river reach and each
//! length of roadside canal whose middle lies in the chunk, and a disc for each lake centred in it. Reaches
//! share their end points' cross-river edges, so strips from neighbouring
//! chunks meet without gaps or overlaps. Edges reach a little past the
//! water's edge, under the bank.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{Feature, Lake, RiverPoint};
use crate::terrain::{CHUNK_SIZE, ChunkCoord, WATER_LEVEL, roads::Channel};

/// How far a surface reaches past the water's edge, under the bank.
const OVERLAP: f32 = 0.8;
const LAKE_SEGMENTS: u32 = 48;

/// Water surface triangles for one chunk, in coordinates local to its
/// centre.
#[derive(Default)]
pub struct WaterData {
    positions: Vec<[f32; 3]>,
    /// How murky the water is at each vertex: 1 in marsh pools.
    murk: Vec<f32>,
    indices: Vec<u32>,
}

impl WaterData {
    /// The surfaces of `features` that belong to the chunk at `coord` and of
    /// its canals, or `None` if it has none.
    pub fn build(features: &[Feature], canals: &[Channel], coord: ChunkCoord) -> Option<Self> {
        let center = coord.center();
        let owns = |point: Vec2| {
            let local = point - center;
            local.x.abs() <= CHUNK_SIZE / 2.0
                && local.y.abs() <= CHUNK_SIZE / 2.0
                && ChunkCoord::containing(point.extend(0.0).xzy()) == coord
        };
        // River water inside a lake is drawn by the lake.
        let in_lake = |point: Vec2| {
            features
                .iter()
                .any(|feature| matches!(feature, Feature::Lake(lake) if lake.outside(point) < 0.0))
        };
        // Where a deeper river or lake carves below a reach (a confluence),
        // the deeper water is the one that shows.
        let undercut = |point: Vec2, bed: f32| {
            features
                .iter()
                .any(|feature| feature.shape(point).0 < bed - 0.3)
        };
        let mut data = Self::default();
        for feature in features {
            match *feature {
                Feature::Reach(a, b, _) => {
                    let above_sea = a.surface().max(b.surface()) > WATER_LEVEL + 0.05;
                    // Where a river has fallen into lower water and its own
                    // course climbs back out, the climb holds no water.
                    let rising = b.surface() > a.surface() + 0.3;
                    let middle = (a.position + b.position) / 2.0;
                    if above_sea
                        && !rising
                        && owns(middle)
                        && !in_lake(middle)
                        && !undercut(middle, a.bed.min(b.bed))
                    {
                        data.reach(a, b, center);
                    }
                }
                Feature::Lake(lake) => {
                    if owns(lake.center) {
                        let local = lake.center - center;
                        data.lake(&lake, local, lake.level - 0.15);
                    }
                }
            }
        }
        for canal in canals {
            data.strip(
                canal
                    .ends
                    .map(|(middle, half)| (middle.xz(), half, middle.y)),
                center,
            );
        }
        (!data.indices.is_empty()).then_some(data)
    }

    fn reach(&mut self, a: RiverPoint, b: RiverPoint, center: Vec2) {
        let ends = [a, b].map(|point| {
            let half = point.side * (point.width + OVERLAP);
            (point.position, half, point.surface())
        });
        self.strip(ends, center);
    }

    /// A strip between two ends, each a middle, the way from there to its
    /// edge, and a height.
    fn strip(&mut self, ends: [(Vec2, Vec2, f32); 2], center: Vec2) {
        let first = self.positions.len() as u32;
        for (middle, half, height) in ends {
            let local = middle - center;
            for edge in [local - half, local + half] {
                self.positions.push([edge.x, height, edge.y]);
                self.murk.push(0.0);
            }
        }
        // Counter-clockwise seen from above, whichever way it runs.
        let (left_a, right_a, left_b, right_b) = (first, first + 1, first + 2, first + 3);
        let along = ends[1].0 - ends[0].0;
        if along.perp_dot(ends[0].1) > 0.0 {
            self.indices
                .extend_from_slice(&[left_a, right_a, left_b, left_b, right_a, right_b]);
        } else {
            self.indices
                .extend_from_slice(&[left_a, left_b, right_a, left_b, right_b, right_a]);
        }
    }

    /// A fan over `lake`, centred at `center` in chunk coordinates.
    fn lake(&mut self, lake: &Lake, center: Vec2, height: f32) {
        let middle = self.positions.len() as u32;
        let murk = if lake.marsh { 1.0 } else { 0.0 };
        self.positions.push([center.x, height, center.y]);
        self.murk.push(murk);
        for i in 0..LAKE_SEGMENTS {
            let angle = i as f32 / LAKE_SEGMENTS as f32 * std::f32::consts::TAU;
            let out = Vec2::from_angle(angle);
            let rim = center + out * (lake.shore(out) + OVERLAP);
            self.positions.push([rim.x, height, rim.y]);
            self.murk.push(murk);
        }
        for i in 0..LAKE_SEGMENTS {
            let a = middle + 1 + i;
            let b = middle + 1 + (i + 1) % LAKE_SEGMENTS;
            self.indices.extend_from_slice(&[middle, b, a]);
        }
    }

    pub fn mesh(self) -> Mesh {
        let count = self.positions.len();
        let colors: Vec<[f32; 4]> = self
            .murk
            .iter()
            .map(|&murk| [1.0, murk, 1.0, 1.0])
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        // The sea shader fades by vertex alpha (river water is fully shown)
        // and reads murk from green.
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
