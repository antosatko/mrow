//! Marshes: shallow pools over swamp country, lakes whose floor is a field
//! of mounds and tussocks standing in water half a metre deep. They are
//! placed on a grid per river tile wherever the Swamp biome holds, and are
//! settled with the rivers like any lake.

use bevy::prelude::*;

use super::{Lake, TILE, trace::lake_at};
use crate::terrain::{SplitMix, biome::Biome, biome::BiomeMap, smoothstep};

/// Side of the grid cells that hold at most one pool each.
const CELL: f32 = 128.0;
/// Swamp weight from which pools form, and where they are fullest.
const SWAMPY: f32 = 0.45;
/// Share of fully swampy cells that hold a pool.
const CHANCE: f32 = 0.9;

/// The pools of the river tile `tile`.
pub(super) fn pools(
    seed: u32,
    tile: IVec2,
    biomes: &BiomeMap,
    base: &impl Fn(Vec2) -> f32,
) -> Vec<Lake> {
    let per_tile = (TILE / CELL) as i32;
    let mut pools = Vec::new();
    for x in 0..per_tile {
        for z in 0..per_tile {
            let cell = tile * per_tile + IVec2::new(x, z);
            let mut rng = SplitMix::new(seed ^ 0x3A55_0F17, cell);
            let center = (cell.as_vec2() + Vec2::new(rng.unit(), rng.unit()) * 0.6 + 0.2) * CELL;
            let swamp = biomes.weights(center.x, center.y)[Biome::SWAMP];
            let fill = smoothstep(SWAMPY, 0.8, swamp);
            if rng.unit() >= fill * CHANCE {
                continue;
            }
            let radius = (34.0 + rng.unit() * 30.0) * (0.6 + 0.4 * fill);
            pools.extend(lake_at(center, radius, base).map(|lake| Lake {
                marsh: true,
                ..lake
            }));
        }
    }
    pools
}

/// Where marsh pools overlap, they share the lowest of their levels, so
/// their water meets without a step.
pub(super) fn level_overlaps(lakes: &mut [Lake]) {
    loop {
        let mut changed = false;
        for i in 0..lakes.len() {
            for j in i + 1..lakes.len() {
                let (a, b) = (lakes[i], lakes[j]);
                let touch = (a.radius + b.radius) * Lake::SPREAD;
                if !(a.marsh && b.marsh)
                    || a.center.distance(b.center) > touch
                    || a.level == b.level
                {
                    continue;
                }
                let level = a.level.min(b.level);
                lakes[i].level = level;
                lakes[j].level = level;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// The floor of `marsh` at `point`, `distance` from its centre and `shore`
/// from there to its edge: mostly 0.3 to 0.8 m under the water, with mounds
/// standing out of it, rising to just above the water at the edge.
pub(super) fn floor(marsh: &Lake, point: Vec2, distance: f32, shore: f32) -> f32 {
    let depth = 0.3 + 0.5 * value_noise(point / 23.0 + 17.0);
    let mounds = value_noise(point / 9.0) * 0.7 + value_noise(point / 3.7 - 5.0) * 0.3;
    let rise = smoothstep(0.6, 0.88, mounds) * (depth + 0.5);
    let edge = (distance / shore).powi(3) * (depth + 0.4);
    marsh.level - depth + rise.max(edge)
}

/// Smooth noise in `0..=1` with features about a unit apart.
fn value_noise(p: Vec2) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let cell = cell.as_ivec2();
    let corner = |dx: i32, dz: i32| {
        let c = cell + IVec2::new(dx, dz);
        let mut h = (c.x as u32).wrapping_mul(0x8DA6_B343) ^ (c.y as u32).wrapping_mul(0xD816_3841);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5BD1_E995);
        h ^= h >> 15;
        h as f32 / u32::MAX as f32
    };
    let bottom = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * f.x;
    let top = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * f.x;
    bottom + (top - bottom) * f.y
}
