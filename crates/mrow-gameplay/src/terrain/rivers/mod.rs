//! Rivers and lakes. Rain runs down the land to the sea by one drainage
//! for the whole world (`drainage.rs`), each tile of which can be worked out
//! by itself; hollows on the way hold lakes or are cut through
//! (`levels.rs`), and where enough water has gathered (`runoff.rs`) a river
//! runs (`course.rs`). A tile's rivers and lakes are then indexed per 64 m
//! cell (one terrain chunk), so a point only looks at the water near it.
//! Sampling a point (`sample.rs`) gives the valley the water carves there
//! and the water itself. Swamps add marsh pools (`marsh.rs`). `water.rs`
//! builds the water surface each chunk draws.

mod course;
mod drainage;
mod lake;
mod levels;
mod marsh;
mod runoff;
mod sample;
pub(super) mod water;

use std::sync::Arc;

use bevy::{platform::collections::HashMap, prelude::*};

use super::{biome::BiomeMap, once_map::OnceMap, plan::WorldPlan};
use course::{Courses, Net};
use drainage::{Base, Drainage};
pub use lake::Lake;
use levels::{LevelMap, LevelView};
pub use marsh::Pool;
use runoff::RunoffMap;
pub use sample::WaterSample;

/// Side of the square tile rivers are laid per, in metres.
pub const TILE: f32 = 1024.0;
/// Side of an index cell; the same as a terrain chunk.
const CELL: f32 = super::CHUNK_SIZE;
/// How far beyond its channel or shore water shapes the ground.
const REACH: f32 = 120.0;
/// Half the width from which a river counts as big.
pub const BIG_WIDTH: f32 = 9.0;

/// A point on a river's centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverPoint {
    pub position: Vec2,
    /// Height of the water's surface.
    pub surface: f32,
    /// Half the width of the water.
    pub width: f32,
    /// Unit vector across the river, to its right bank.
    pub side: Vec2,
    /// How steeply the water falls, in metres per metre.
    pub fall: f32,
}

impl RiverPoint {
    /// Height of the water's surface.
    pub fn surface(&self) -> f32 {
        self.surface
    }
}

/// A straight reach of river between two points, the second downstream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach(pub RiverPoint, pub RiverPoint);

/// Something water shapes.
#[derive(Clone, Debug)]
pub enum Feature {
    Reach(Reach),
    Lake(Arc<Lake>),
    Pool(Pool),
}

impl Feature {
    /// The square this feature shapes.
    fn bounds(&self) -> (Vec2, Vec2) {
        match self {
            Self::Reach(Reach(a, b)) => {
                let margin = Vec2::splat(a.width.max(b.width) + REACH);
                (
                    a.position.min(b.position) - margin,
                    a.position.max(b.position) + margin,
                )
            }
            Self::Lake(lake) => lake.bounds(),
            Self::Pool(pool) => {
                let margin = Vec2::splat(pool.radius * Pool::SPREAD + REACH);
                (pool.center - margin, pool.center + margin)
            }
        }
    }
}

/// The rivers and lakes of one world seed, worked out on demand.
pub struct RiverMap {
    seed: u32,
    /// Whether water flows at all. Swamps keep their pools without it.
    flows: bool,
    /// Where it rains most, and where swamps hold marsh pools.
    biomes: BiomeMap,
    drainage: Drainage,
    levels: LevelMap,
    runoff: RunoffMap,
    nets: OnceMap<IVec2, Arc<Net>>,
    pools: OnceMap<IVec2, Arc<[Pool]>>,
    /// Each tile's features, by cell in row-major order.
    tiles: OnceMap<IVec2, Arc<[Arc<[Feature]>]>>,
}

impl RiverMap {
    pub fn new(plan: WorldPlan) -> Self {
        let seed = plan.seed;
        Self {
            seed,
            flows: plan.features.rivers,
            biomes: BiomeMap::new(plan),
            drainage: Drainage::new(seed),
            levels: LevelMap::default(),
            runoff: RunoffMap::default(),
            nets: OnceMap::default(),
            pools: OnceMap::default(),
            tiles: OnceMap::default(),
        }
    }

    /// How many tiles away `prepare` helps with the water of a tile.
    pub(super) fn range() -> i32 {
        5
    }

    pub fn tile_of(point: Vec2) -> IVec2 {
        (point / TILE).floor().as_ivec2()
    }

    /// Works out ahead of time what the rivers around `tile` need of it.
    pub(super) fn prepare(&self, tile: IVec2, base: Base) {
        if !self.flows {
            return;
        }
        let feeds = |pit| self.levels.feeds(pit, self.seed, &self.drainage, base);
        (self.runoff).spread(tile, &self.drainage, &self.biomes, base, &feeds);
    }

    /// The water of `tile`.
    fn net(&self, tile: IVec2, base: Base) -> Arc<Net> {
        self.nets.get_or_init(tile, || {
            if !self.flows {
                return Arc::default();
            }
            let feeds = |pit| self.levels.feeds(pit, self.seed, &self.drainage, base);
            let runoff =
                |tile: IVec2| (self.runoff).tile(tile, &self.drainage, &self.biomes, base, &feeds);
            let mut courses = Courses {
                view: self.drainage.view(base),
                levels: LevelView::new(&self.levels, self.seed, &self.drainage, base),
                runoff: &runoff,
                flows: HashMap::default(),
                surfaces: HashMap::default(),
                points: HashMap::default(),
            };
            Arc::new(courses.lay(tile))
        })
    }

    /// The reaches of river that begin in `tile`. `base` is the broad
    /// terrain height.
    pub fn reaches_in(&self, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Vec<Reach> {
        self.net(tile, base).reaches.clone()
    }

    /// The lakes whose lowest point is in `tile`.
    pub fn lakes_in(&self, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Vec<Arc<Lake>> {
        self.net(tile, base).lakes.clone()
    }

    /// The marsh pools of `tile`, clear of rivers and lakes.
    fn pools_in(&self, tile: IVec2, base: Base) -> Arc<[Pool]> {
        self.pools.get_or_init(tile, || {
            let mut pools = marsh::pools(self.seed, tile, &self.biomes, base);
            if pools.is_empty() {
                return Arc::default();
            }
            let nets: Vec<_> = (drainage::beside(tile))
                .map(|near| self.net(near, base))
                .collect();
            pools.retain(|pool| {
                let reach = pool.radius * Pool::SPREAD + 6.0;
                nets.iter().all(|net| {
                    (net.reaches.iter())
                        .all(|Reach(a, _)| a.position.distance(pool.center) > reach + a.width)
                        && (net.lakes.iter()).all(|lake| lake.outside(pool.center) > reach)
                })
            });
            pools.into()
        })
    }

    /// The water features that shape the 64 m cell `cell`.
    pub fn features(&self, cell: IVec2, base: &impl Fn(Vec2) -> f32) -> Arc<[Feature]> {
        let per_tile = (TILE / CELL) as i32;
        let tile = cell.div_euclid(IVec2::splat(per_tile));
        let local = cell - tile * per_tile;
        let lists = self
            .tiles
            .get_or_init(tile, || self.index_tile(tile, base).into());
        lists[(local.y * per_tile + local.x) as usize].clone()
    }

    /// Sorts the water in and around `tile` into its cells.
    fn index_tile(&self, tile: IVec2, base: Base) -> Vec<Arc<[Feature]>> {
        let per_tile = (TILE / CELL) as i32;
        let first = tile * per_tile;
        let mut lists: Vec<Vec<Feature>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let mut features = Vec::new();
        let mut pools = Vec::new();
        for near in drainage::beside(tile) {
            let net = self.net(near, base);
            features.extend(net.reaches.iter().copied().map(Feature::Reach));
            features.extend(net.lakes.iter().cloned().map(Feature::Lake));
            pools.extend_from_slice(&self.pools_in(near, base));
        }
        marsh::level_overlaps(&mut pools);
        features.extend(pools.into_iter().map(Feature::Pool));
        for feature in features {
            let (low, high) = feature.bounds();
            let low = (low / CELL).floor().as_ivec2().max(first) - first;
            let high = (high / CELL).floor().as_ivec2().min(first + per_tile - 1) - first;
            for x in low.x..=high.x {
                for z in low.y..=high.y {
                    lists[(z * per_tile + x) as usize].push(feature.clone());
                }
            }
        }
        lists.into_iter().map(Arc::from).collect()
    }

    /// What water does to the ground at `point`.
    pub fn sample(&self, point: Vec2, base: &impl Fn(Vec2) -> f32) -> WaterSample {
        let features = self.features((point / CELL).floor().as_ivec2(), base);
        WaterSample::among(&features, point)
    }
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
