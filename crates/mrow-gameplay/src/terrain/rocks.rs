//! Where rocks lie: in clusters around one big boulder (on steep, rocky
//! ground most often, as outcrops weather out of slopes), and now and then a
//! lone boulder out in the open. Each sits at the lowest ground under its
//! footprint, a little sunk, so no edge hangs over a slope. Clusters belong to
//! chunk-sized cells and may reach into neighbouring chunks, so each chunk
//! looks at the cells around it and keeps the rocks inside it.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, height::TerrainHeight,
    scatter::in_field,
};

/// No rock reaches further than this from its cluster's centre.
const CLUSTER_REACH: f32 = 14.0;
/// No rocks this close to the world origin, where the car starts.
const CLEAR_START_RADIUS: f32 = 35.0;
/// Half the width of a rock model at scale 1, in metres.
const FOOTPRINT: f32 = 0.85;

/// The rocks of one chunk.
pub fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    let mut rocks = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            let cell = ChunkCoord(coord.0 + IVec2::new(dx, dz));
            for (at, scale, yaw, variant) in cluster(height, seed, cell) {
                if at.cmplt(low).any() || at.cmpge(high).any() {
                    continue;
                }
                if let Some(rock) = seat(height, coord, at, scale, yaw, variant) {
                    rocks.push(rock);
                }
            }
        }
    }
    rocks
}

/// The rocks of the cluster in `cell`, if it has one: where each lies, its
/// scale, yaw and variant.
fn cluster(height: &TerrainHeight, seed: u32, cell: ChunkCoord) -> Vec<(Vec2, f32, f32, u32)> {
    let mut rng = SplitMix::new(seed ^ 0x0B0C_4D3E, cell.0);
    let (roll, jx, jz, lone) = (rng.unit(), rng.unit(), rng.unit(), rng.unit());
    let inner = CHUNK_SIZE / 2.0 - CLUSTER_REACH;
    let center = cell.center() + (Vec2::new(jx, jz) * 2.0 - 1.0) * inner;
    let density = height.biomes.params(center.x, center.y).rock_density;
    // Lone boulders are rare everywhere; clusters follow the biome, and
    // twice as often where the ground is steep.
    let chance = 0.3 * density;
    if roll >= chance * 2.0 {
        return if lone < 0.02 + 0.03 * density {
            vec![(
                center,
                1.6 + rng.unit() * 0.8,
                rng.unit() * TAU,
                rng.next() as u32,
            )]
        } else {
            Vec::new()
        };
    }
    let steep = height.normal(center.x, center.y, 3.0).y < 0.9;
    if roll >= chance && !steep {
        return Vec::new();
    }
    // One big boulder, then smaller rocks around it, the smallest furthest.
    let count = 2 + (rng.unit() * (3.0 + 4.0 * density)) as usize;
    let mut rocks = vec![(
        center,
        1.3 + rng.unit() * 0.7,
        rng.unit() * TAU,
        rng.next() as u32,
    )];
    for _ in 1..count {
        let out = rng.unit();
        let at = center + Vec2::from_angle(rng.unit() * TAU) * (2.5 + out * (CLUSTER_REACH - 3.0));
        let scale = (1.0 - 0.6 * out) * (0.45 + rng.unit() * 0.5);
        rocks.push((at, scale, rng.unit() * TAU, rng.next() as u32));
    }
    rocks
}

/// The rock at `at` placed in `coord`, seated at the lowest ground under its
/// footprint; `None` where rocks may not lie.
fn seat(
    height: &TerrainHeight,
    coord: ChunkCoord,
    at: Vec2,
    scale: f32,
    yaw: f32,
    variant: u32,
) -> Option<PropPlacement> {
    if at.length() < CLEAR_START_RADIUS
        || height.on_site(at, 4.0)
        || height.on_road(at)
        || height.near_water(at, 1.0)
        || in_field(height, at)
        || !height.landmarks.clear(height, at)
    {
        return None;
    }
    let reach = FOOTPRINT * scale;
    let mut lowest = height.height(at.x, at.y);
    for step in 0..6 {
        let around = at + Vec2::from_angle(step as f32 * TAU / 6.0) * reach;
        lowest = lowest.min(height.height(around.x, around.y));
    }
    // Too steep for a rock to rest on: it would stand half buried in a cliff.
    if height.height(at.x, at.y) - lowest > reach * 1.6 {
        return None;
    }
    let local = at - coord.center();
    Some(PropPlacement {
        kind: PropKind::Rock,
        position: Vec3::new(local.x, lowest - 0.12 * scale, local.y),
        yaw,
        pitch: 0.0,
        scale,
        variant,
    })
}
