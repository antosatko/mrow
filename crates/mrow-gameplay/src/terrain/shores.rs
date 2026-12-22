//! What lies and grows along rivers and lakes outside the swamps: stones on
//! stony stretches, and beds of reeds in
//! patches along still and slow water. Marsh pools have their own
//! (`swamp.rs`).

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, TerrainHeight};

/// Spots tried per chunk with water near it; few of them fall on a shore.
const ATTEMPTS: u32 = 900;
/// Side of the squares that have reeds along their shores or none, and the
/// share that have, along rivers and around lakes.
const BED: f32 = 28.0;
const BEDS: [f32; 2] = [0.3, 0.85];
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
        let roll = SplitMix::new(seed ^ 0x0BED_2EED, bed).unit();
        if roll >= BEDS[1] {
            continue;
        }
        let water = height.water(world);
        let share = BEDS[usize::from(water.lake < 3.0)];
        if roll >= share
            || water.marsh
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

/// Stones tried per chunk with water near it.
const STONES: u32 = 90;

/// The stones lying on the stony stretches of shore in the chunk at `coord`
/// and in the shallows, bigger ones in rapids.
pub(super) fn stones(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    if height.water_features(coord.0).is_empty() {
        return Vec::new();
    }
    let mut rng = SplitMix::new(seed ^ 0x570E_5D0E, coord.0);
    let mut props = Vec::new();
    for _ in 0..STONES {
        let local = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * CHUNK_SIZE;
        let (yaw, size, keep) = (rng.unit() * TAU, rng.unit(), rng.unit());
        let variant = rng.next() as u32;
        let world = coord.center() + local;
        let water = height.water(world);
        if water.marsh
            || !(-3.5..3.5).contains(&water.outside)
            || keep >= 0.7 * height.shore(world, &water).stony
            || height.on_road(world)
            || height.on_site(world, 4.0)
        {
            continue;
        }
        let y = height.height(world.x, world.y);
        // None lost in deep water.
        if y < water.surface - 1.0 {
            continue;
        }
        // Mostly small ones.
        let scale = 0.22 + 0.5 * size.powi(3) + 0.6 * water.white * size;
        props.push(PropPlacement {
            kind: PropKind::Rock,
            position: Vec3::new(local.x, y - 0.25 * scale, local.y),
            yaw,
            pitch: 0.0,
            scale,
            variant,
        });
    }
    props
}
