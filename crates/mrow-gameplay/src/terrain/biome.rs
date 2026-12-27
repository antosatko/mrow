//! Biomes: what kind of land a point is, and the parameters each kind gives
//! the terrain (ground colours, relief) and its props (tree and rock
//! density). Biomes blend smoothly, so every parameter is a weighted mix and
//! the ground has no seams. Moisture picks between the land biomes; Farmland
//! takes over wide regions of gentle land, Swamp some very wet, low inland
//! country, the rare Spires straits of the sea (`spires/`) and the rare Reefs
//! some of its coasts (`reefs/`), so the map also
//! owns the continent noise that says where the sea is. Add a land biome by adding a `Biome` variant and its `BiomeParams`.

use std::sync::Arc;

use bevy::prelude::*;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};

use super::{
    plan::WorldPlan,
    reefs::{Reef, ReefsMap},
    spires::{Crossing, SpiresMap},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    /// Open grassland with scattered trees.
    Meadow,
    /// Dense, dark woodland.
    Forest,
    /// Dry, rocky scrubland with rougher ground.
    Rocky,
    /// A drowned forest of rock in a strait, crossed by one long sea road
    /// (`spires/`). Rare.
    Spires,
    /// Large fields between grassy hills (`farmland.rs`).
    Farmland,
    /// Flat, wet lowland of mud and marsh pools (`rivers/marsh.rs`).
    Swamp,
    /// A cliffed sea coast with stacks and skerries, a lighthouse and an
    /// earth pier (`reefs/`). Rare.
    Reefs,
}

impl Biome {
    pub const ALL: [Self; 7] = [
        Self::Meadow,
        Self::Forest,
        Self::Rocky,
        Self::Spires,
        Self::Farmland,
        Self::Swamp,
        Self::Reefs,
    ];
    /// The biomes moisture chooses between; the rest are placed by
    /// their own masks.
    const LAND: usize = 3;
    /// Index of `Meadow` in `ALL`.
    pub const MEADOW: usize = 0;
    /// Index of `Forest` in `ALL`.
    pub const FOREST: usize = 1;
    /// Index of `Rocky` in `ALL`.
    pub const ROCKY: usize = 2;
    /// Index of `Spires` in `ALL`.
    pub const SPIRES: usize = 3;
    /// Index of `Farmland` in `ALL`.
    pub const FARMLAND: usize = 4;
    /// Index of `Swamp` in `ALL`.
    pub const SWAMP: usize = 5;
    /// Index of `Reefs` in `ALL`.
    pub const REEFS: usize = 6;

    pub const fn params(self) -> BiomeParams {
        match self {
            Self::Meadow => BiomeParams {
                moisture: 0.5,
                ground_dry: Vec3::new(0.40, 0.53, 0.22),
                ground_lush: Vec3::new(0.30, 0.48, 0.18),
                rock: Vec3::new(0.46, 0.44, 0.41),
                relief: 1.0,
                tree_density: 0.12,
                rock_density: 0.35,
                mud: 0.12,
            },
            Self::Forest => BiomeParams {
                moisture: 0.85,
                ground_dry: Vec3::new(0.22, 0.36, 0.15),
                ground_lush: Vec3::new(0.16, 0.30, 0.12),
                rock: Vec3::new(0.38, 0.38, 0.36),
                relief: 0.9,
                tree_density: 0.8,
                rock_density: 0.25,
                mud: 0.4,
            },
            Self::Rocky => BiomeParams {
                moisture: 0.12,
                ground_dry: Vec3::new(0.55, 0.50, 0.36),
                ground_lush: Vec3::new(0.45, 0.45, 0.30),
                rock: Vec3::new(0.52, 0.48, 0.43),
                relief: 1.3,
                tree_density: 0.04,
                rock_density: 0.95,
                mud: 0.0,
            },
            // Cold and mossy.
            Self::Spires => BiomeParams {
                moisture: 0.7,
                ground_dry: Vec3::new(0.26, 0.35, 0.18),
                ground_lush: Vec3::new(0.18, 0.30, 0.15),
                rock: Vec3::new(0.40, 0.42, 0.44),
                relief: 1.2,
                tree_density: 0.65,
                rock_density: 0.5,
                mud: 0.2,
            },
            // Nearly level between its own hills; props keep off the fields.
            Self::Farmland => BiomeParams {
                moisture: 0.55,
                ground_dry: Vec3::new(0.38, 0.54, 0.20),
                ground_lush: Vec3::new(0.29, 0.49, 0.16),
                rock: Vec3::new(0.46, 0.44, 0.41),
                relief: 0.3,
                tree_density: 0.14,
                rock_density: 0.05,
                mud: 0.1,
            },
            // Nearly level, dark and sodden, with few stones.
            Self::Swamp => BiomeParams {
                moisture: 0.95,
                ground_dry: Vec3::new(0.30, 0.36, 0.17),
                ground_lush: Vec3::new(0.22, 0.31, 0.14),
                rock: Vec3::new(0.36, 0.35, 0.32),
                relief: 0.12,
                tree_density: 0.3,
                rock_density: 0.04,
                mud: 0.8,
            },
            // Wind-cut turf over grey rock, hardly a tree.
            Self::Reefs => BiomeParams {
                moisture: 0.4,
                ground_dry: Vec3::new(0.42, 0.46, 0.27),
                ground_lush: Vec3::new(0.33, 0.41, 0.21),
                rock: Vec3::new(0.42, 0.41, 0.39),
                relief: 0.6,
                tree_density: 0.03,
                rock_density: 0.6,
                mud: 0.0,
            },
        }
    }
}

/// Parameters a biome gives the land. Numeric fields are blended between
/// neighbouring biomes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomeParams {
    /// Where on the moisture scale (`0..=1`) this biome is strongest.
    pub moisture: f32,
    pub ground_dry: Vec3,
    pub ground_lush: Vec3,
    pub rock: Vec3,
    /// Multiplier on the hill noise.
    pub relief: f32,
    /// Chance (`0..=1`) that a candidate tree or rock spot gets one.
    pub tree_density: f32,
    pub rock_density: f32,
    /// How much of its flat, low ground lies in mud, `0..=1`.
    pub mud: f32,
}

/// How far from its moisture centre a biome still has weight.
const BIOME_WIDTH: f32 = 0.38;

/// Samples the blended biome at a point for one world seed.
pub struct BiomeMap {
    /// The largest height layer: below about -0.16 is sea.
    continents: Fbm<Perlin>,
    /// It goes down no further than this.
    least: f32,
    moisture: Fbm<Perlin>,
    /// Neither is there in worlds without them.
    spires: Option<SpiresMap>,
    reefs: Option<ReefsMap>,
    /// Where farmland replaces the land's own biome.
    farms: Perlin,
    /// Where swamp replaces it.
    swamps: Perlin,
}

impl BiomeMap {
    pub fn new(plan: WorldPlan) -> Self {
        let WorldPlan { seed, features, .. } = plan;
        Self {
            continents: Fbm::<Perlin>::new(seed)
                .set_octaves(4)
                .set_frequency(1.0 / 1500.0)
                .set_persistence(0.5),
            least: (plan.least_land).map_or(f32::NEG_INFINITY, |least| f32::from(least) / 100.0),
            moisture: Fbm::<Perlin>::new(seed.wrapping_add(10))
                .set_octaves(3)
                .set_frequency(1.0 / 1600.0),
            spires: features.spires.then(|| SpiresMap::new(seed)),
            reefs: features.reefs.then(|| ReefsMap::new(seed)),
            farms: Perlin::new(seed.wrapping_add(14)),
            swamps: Perlin::new(seed.wrapping_add(15)),
        }
    }

    /// The continent layer at world `x`, `z`, about `-1..=1`.
    pub fn continents(&self, x: f32, z: f32) -> f32 {
        (self.continents.get([f64::from(x), f64::from(z)]) as f32).max(self.least)
    }

    /// The Spires in a cell (`SpiresMap::cell_of`), if it has them.
    pub fn crossing_in_cell(&self, cell: IVec2) -> Option<Arc<Crossing>> {
        (self.spires.as_ref()?).in_cell(cell, &|at| self.continents(at.x, at.y))
    }

    /// The Spires centred within `reach` of the square from `low` to `high`,
    /// with their cells.
    pub(crate) fn crossings(
        &self,
        low: Vec2,
        high: Vec2,
        reach: f32,
    ) -> Vec<(IVec2, Arc<Crossing>)> {
        let (low, high) = (low - reach, high + reach);
        let (first, last) = (SpiresMap::cell_of(low), SpiresMap::cell_of(high));
        (first.x..=last.x)
            .flat_map(|x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
            .filter_map(|cell| Some((cell, self.crossing_in_cell(cell)?)))
            .filter(|(_, crossing)| {
                let at = crossing.center();
                at.cmpge(low).all() && at.cmple(high).all()
            })
            .collect()
    }

    /// The Spires that claim the land within `margin` metres of `at`, if any
    /// do. They keep well inside their cells, so only one cell is looked at.
    pub fn crossing_near(&self, at: Vec2, margin: f32) -> Option<Arc<Crossing>> {
        self.crossing_in_cell(SpiresMap::cell_of(at))
            .filter(|crossing| crossing.claims(at, margin))
    }

    /// The Reefs in a cell (`ReefsMap::cell_of`), if it has them.
    pub fn reef_in_cell(&self, cell: IVec2) -> Option<Arc<Reef>> {
        (self.reefs.as_ref()?).in_cell(cell, &|at| self.continents(at.x, at.y), &|at| {
            self.crossing_near(at, 1500.0).is_some()
        })
    }

    /// The Reefs centred within `reach` of the square from `low` to `high`,
    /// with their cells.
    pub(crate) fn reefs(&self, low: Vec2, high: Vec2, reach: f32) -> Vec<(IVec2, Arc<Reef>)> {
        let (low, high) = (low - reach, high + reach);
        let (first, last) = (ReefsMap::cell_of(low), ReefsMap::cell_of(high));
        (first.x..=last.x)
            .flat_map(|x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
            .filter_map(|cell| Some((cell, self.reef_in_cell(cell)?)))
            .filter(|(_, reef)| {
                let at = reef.center();
                at.cmpge(low).all() && at.cmple(high).all()
            })
            .collect()
    }

    /// The Reefs that claim the land within `margin` metres of `at`, if any.
    pub fn reef_near(&self, at: Vec2, margin: f32) -> Option<Arc<Reef>> {
        self.reef_in_cell(ReefsMap::cell_of(at))
            .filter(|reef| reef.claims(at, margin))
    }

    fn reefs_share(&self, at: Vec2) -> f32 {
        self.reef_in_cell(ReefsMap::cell_of(at))
            .map_or(0.0, |reef| reef.share(at))
    }

    fn spires_share(&self, at: Vec2) -> f32 {
        self.crossing_in_cell(SpiresMap::cell_of(at))
            .map_or(0.0, |crossing| crossing.share(at))
    }

    /// How much the Farmland biome takes over a point: in wide regions of
    /// inland country, short of the coast, the mountains, and dry land.
    fn farmland(&self, x: f32, z: f32, continents: f32, moisture: f32) -> f32 {
        let inland = super::smoothstep(-0.03, 0.04, continents)
            * super::smoothstep(0.3, 0.16, continents)
            * super::smoothstep(0.12, 0.3, moisture);
        if inland <= 0.0 {
            return 0.0;
        }
        let p = [f64::from(x) / 2600.0, f64::from(z) / 2600.0];
        inland * super::smoothstep(-0.02, 0.08, self.farms.get(p) as f32)
    }

    /// How much the Swamp biome takes over a point: in regions of very wet,
    /// low inland country, short of the hills.
    fn swamp(&self, x: f32, z: f32, continents: f32, moisture: f32) -> f32 {
        let lowland = super::smoothstep(-0.03, 0.0, continents)
            * super::smoothstep(0.17, 0.09, continents)
            * super::smoothstep(0.48, 0.6, moisture);
        if lowland <= 0.0 {
            return 0.0;
        }
        let p = [f64::from(x) / 2400.0, f64::from(z) / 2400.0];
        lowland * super::smoothstep(-0.04, 0.08, self.swamps.get(p) as f32)
    }

    /// Moisture in `0..=1` at world `x`, `z`.
    pub fn moisture(&self, x: f32, z: f32) -> f32 {
        (self.moisture.get([f64::from(x), f64::from(z)]) as f32 * 0.9 + 0.5).clamp(0.0, 1.0)
    }

    /// Each biome's weight at world `x`, `z`, in `Biome::ALL` order; they
    /// sum to 1.
    pub fn weights(&self, x: f32, z: f32) -> [f32; Biome::ALL.len()] {
        self.weights_at(x, z, self.continents(x, z))
    }

    /// `weights` for a point whose continent layer is already known.
    pub fn weights_at(&self, x: f32, z: f32, continents: f32) -> [f32; Biome::ALL.len()] {
        let moisture = self.moisture(x, z);
        let land = &Biome::ALL[..Biome::LAND];
        let mut weights = [0.0; Biome::ALL.len()];
        for (weight, biome) in weights.iter_mut().zip(land) {
            let distance = (moisture - biome.params().moisture).abs() / BIOME_WIDTH;
            *weight = (1.0 - distance).max(0.0).powi(2);
        }
        let total: f32 = weights.iter().sum();
        if total <= f32::EPSILON {
            // Between centres wider apart than the width: nearest wins.
            let nearest = land
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let a = (moisture - a.params().moisture).abs();
                    let b = (moisture - b.params().moisture).abs();
                    a.total_cmp(&b)
                })
                .map_or(0, |(index, _)| index);
            weights[nearest] = 1.0;
        } else {
            for weight in &mut weights {
                *weight /= total;
            }
        }
        for (index, share) in [
            (Biome::FARMLAND, self.farmland(x, z, continents, moisture)),
            (Biome::SWAMP, self.swamp(x, z, continents, moisture)),
            (Biome::SPIRES, self.spires_share(Vec2::new(x, z))),
            (Biome::REEFS, self.reefs_share(Vec2::new(x, z))),
        ] {
            for weight in &mut weights {
                *weight *= 1.0 - share;
            }
            weights[index] = share;
        }
        weights
    }

    /// The blended parameters at world `x`, `z`.
    pub fn params(&self, x: f32, z: f32) -> BiomeParams {
        blend(self.weights(x, z))
    }

    /// The strongest biome at world `x`, `z`.
    pub fn dominant(&self, x: f32, z: f32) -> Biome {
        let weights = self.weights(x, z);
        Biome::ALL
            .into_iter()
            .zip(weights)
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(Biome::Meadow, |(biome, _)| biome)
    }
}

/// The parameters of biomes mixed by `weights` (in `Biome::ALL` order).
pub fn blend(weights: [f32; Biome::ALL.len()]) -> BiomeParams {
    let mut blended = BiomeParams {
        moisture: 0.0,
        ground_dry: Vec3::ZERO,
        ground_lush: Vec3::ZERO,
        rock: Vec3::ZERO,
        relief: 0.0,
        tree_density: 0.0,
        rock_density: 0.0,
        mud: 0.0,
    };
    for (biome, weight) in Biome::ALL.into_iter().zip(weights) {
        let params = biome.params();
        blended.moisture += params.moisture * weight;
        blended.ground_dry += params.ground_dry * weight;
        blended.ground_lush += params.ground_lush * weight;
        blended.rock += params.rock * weight;
        blended.relief += params.relief * weight;
        blended.tree_density += params.tree_density * weight;
        blended.rock_density += params.rock_density * weight;
        blended.mud += params.mud * weight;
    }
    blended
}
