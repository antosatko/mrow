//! What grows along rivers and lakes outside the swamps: beds of reeds in
//! patches along still and slow water. Marsh pools have their own
//! (`swamp.rs`).

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, TerrainHeight};

/// Spots tried per chunk with water near it; few of them fall on a shore.
const ATTEMPTS: u32 = 260;
/// Side of the squares that have reeds along their shores or none, and the
/// share that have.
const BED: f32 = 28.0;
const BEDS: f32 = 0.4;
/// Fastest current reeds stand in, in metres per second.
const SLOW: f32 = 1.1;

/// The reeds standing on the chunk at `coord`.
pub(super) fn reeds(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    if height.water_features(coord.0).is_empty() {
        return Vec::new();
    }
    let mut rng = SplitMix::new(seed ^ 0x2EED_BED5, coord.0);
    let mut props = Vec::new();
    for _ in 0..ATTEMPTS {
        let local = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * CHUNK_SIZE;
        let (yaw, scale, variant) = (rng.unit() * TAU, rng.unit(), rng.next() as u32);
        let world = coord.center() + local;
        let bed = (world / BED).floor().as_ivec2();
        if SplitMix::new(seed ^ 0x0BED_2EED, bed).unit() >= BEDS {
            continue;
        }
        let water = height.water(world);
        if water.marsh
            || !(-2.5..0.6).contains(&water.outside)
            || water.current.length() > SLOW
            || height.on_road(world)
            || height.on_site(world, 4.0)
        {
            continue;
        }
        let y = height.height(world.x, world.y);
        if !(-0.6..0.3).contains(&(y - water.surface)) {
            continue;
        }
        props.push(PropPlacement {
            kind: PropKind::Reeds,
            position: Vec3::new(local.x, y, local.y),
            yaw,
            pitch: 0.0,
            scale: 0.7 + scale * 0.5,
            variant,
        });
    }
    props
}
