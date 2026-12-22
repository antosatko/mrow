//! Marshes: round pools over swamp country, whose floor is a field of
//! mounds and tussocks standing in water half a metre deep. They are placed
//! on a grid per river tile wherever the Swamp biome holds, clear of rivers
//! and pools.

use bevy::prelude::*;

use super::{TILE, drainage::Base, value_noise};
use crate::terrain::{SplitMix, WATER_LEVEL, biome::Biome, biome::BiomeMap, smoothstep};

/// A marsh pool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub center: Vec2,
    pub radius: f32,
    /// Height of the water's surface.
    pub level: f32,
}

impl Pool {
    /// Widest the shore reaches, as a share of `radius`.
    pub const SPREAD: f32 = 1.4;

    /// Distance from the centre to the shore toward `direction`: a few
    /// lobes and bays, set by where the pool lies.
    fn shore(&self, direction: Vec2) -> f32 {
        let angle = direction.y.atan2(direction.x);
        let phase = (self.center.dot(Vec2::new(12.9898, 78.233)).sin() * 43_758.547).fract()
            * std::f32::consts::TAU;
        self.radius
            * (1.0
                + 0.2 * (2.0 * angle + phase).sin()
                + 0.12 * (3.0 * angle + phase * 2.3).sin()
                + 0.07 * (5.0 * angle + phase * 3.7).sin())
    }

    /// How far `point` is outside the pool's shore (negative inside).
    pub fn outside(&self, point: Vec2) -> f32 {
        let offset = point - self.center;
        offset.length() - self.shore(offset)
    }

    /// The pool of about `radius` metres at `center`, its surface just below
    /// the lowest ground on and beyond its shore, if that is above the sea.
    fn at(center: Vec2, radius: f32, base: Base) -> Option<Self> {
        let pool = Self {
            center,
            radius,
            level: 0.0,
        };
        let shore = (0..20)
            .flat_map(|i| {
                let out = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 20.0);
                let r = pool.shore(out);
                [r, r + 12.0, r + 25.0].map(|r| base(center + out * r))
            })
            .fold(f32::MAX, f32::min);
        let level = shore.min(base(center)) - 0.6;
        (level > WATER_LEVEL + 1.5).then_some(Self { level, ..pool })
    }

    /// The floor of the pool at `point` in its water: mostly 0.3 to 0.8 m
    /// under it, with mounds standing out of it, rising to just above the
    /// water at the edge.
    pub(super) fn floor(&self, point: Vec2) -> f32 {
        let offset = point - self.center;
        let depth = 0.3 + 0.5 * value_noise(point / 23.0 + 17.0);
        let mounds = value_noise(point / 9.0) * 0.7 + value_noise(point / 3.7 - 5.0) * 0.3;
        let rise = smoothstep(0.6, 0.88, mounds) * (depth + 0.5);
        let edge = (offset.length() / self.shore(offset)).powi(3) * (depth + 0.4);
        self.level - depth + rise.max(edge)
    }
}

/// Side of the grid cells that hold at most one pool each.
const CELL: f32 = 128.0;
/// Swamp weight from which pools form, and where they are fullest.
const SWAMPY: f32 = 0.45;
/// Share of a marsh's fully swampy cells that hold a pool.
const CHANCE: f32 = 0.95;
/// Pools lie close together in marshes about this wide, with drier land
/// between them.
const MARSH: f32 = 420.0;

/// The pools of the river tile `tile`.
pub(super) fn pools(seed: u32, tile: IVec2, biomes: &BiomeMap, base: Base) -> Vec<Pool> {
    let per_tile = (TILE / CELL) as i32;
    let mut pools = Vec::new();
    for x in 0..per_tile {
        for z in 0..per_tile {
            let cell = tile * per_tile + IVec2::new(x, z);
            let mut rng = SplitMix::new(seed ^ 0x3A55_0F17, cell);
            let center = (cell.as_vec2() + Vec2::new(rng.unit(), rng.unit()) * 0.6 + 0.2) * CELL;
            let swamp = biomes.weights(center.x, center.y)[Biome::SWAMP];
            let drift = Vec2::splat((seed % 1024) as f32);
            let fill = smoothstep(SWAMPY, 0.8, swamp)
                * smoothstep(0.45, 0.55, value_noise(center / (MARSH * 0.7) + drift));
            if rng.unit() >= fill * CHANCE {
                continue;
            }
            let radius = (48.0 + rng.unit() * 24.0) * (0.6 + 0.4 * fill);
            pools.extend(Pool::at(center, radius, base));
        }
    }
    pools
}

/// Where marsh pools overlap, they share the lowest of their levels, so
/// their water meets without a step.
pub(super) fn level_overlaps(pools: &mut [Pool]) {
    loop {
        let mut changed = false;
        for i in 0..pools.len() {
            for j in i + 1..pools.len() {
                let (a, b) = (pools[i], pools[j]);
                let touch = (a.radius + b.radius) * Pool::SPREAD;
                if a.center.distance(b.center) > touch || a.level == b.level {
                    continue;
                }
                let level = a.level.min(b.level);
                pools[i].level = level;
                pools[j].level = level;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
