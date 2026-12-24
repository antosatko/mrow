//! Where wild trees and bushes grow, and which kind: woods in patches with
//! clearings, a mantle of young trees and scrub at their edges, the species
//! that suits each spot (conifers high and dry, broadleaves low and moist,
//! birch and aspen at edges and by water, willows in groves around
//! lakes), shrinking trees toward the tree line, the odd snag in old woods, and bushes by water, on dry slopes and in
//! clumps over open land. Pure functions of the seed and the chunk.

use std::f32::consts::TAU;

use bevy::prelude::*;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};

use super::{
    Biome, CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SNOW_LINE, SplitMix,
    biome::blend,
    height::{TerrainHeight, in_tree_band},
    rivers::WaterSample,
    scatter::in_field,
    smoothstep,
    swamp::DEAD,
};

/// Side of the jittered grid trees are tried on, so trees in a stand keep
/// apart as competing trees do.
const TREE_CELL: f32 = 8.0;
/// Bushes tried per chunk, at random points.
const BUSH_ATTEMPTS: u32 = 48;
/// Bushes tried besides in a chunk with water, which only grow on its shores.
const SHORE_BUSHES: u32 = 200;
/// No plants this close to the world origin, where the car starts.
const CLEAR_START_RADIUS: f32 = 35.0;

/// Where a tree's variant keeps its species (`Species::bits`).
const SPECIES_SHIFT: u32 = 28;
const SPECIES_MASK: u32 = 0b111 << SPECIES_SHIFT;

/// The kinds of living tree. A tree's variant may carry one; then it takes
/// a look of that species (`scatter.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    /// Oak and ash: low, moist ground.
    Broadleaf,
    /// Pine: high, dry, rocky or steep ground, and the tree line.
    Conifer,
    /// Aspen and birch: forest edges, clearings and the water's edge.
    Pioneer,
    /// Weeping willow: on the shores of lakes, hardly ever by a river.
    Willow,
}

impl Species {
    pub const ALL: [Self; 4] = [Self::Broadleaf, Self::Conifer, Self::Pioneer, Self::Willow];

    /// The species of each tree model file; unlisted ones are broadleaves.
    /// Keep in step with `tools/make_trees.mjs` and `tools/make_willows.py`.
    pub fn of_model(name: &str) -> Self {
        match name {
            "tree-2" | "tree-4" | "tree-7" => Self::Conifer,
            "tree-3" | "tree-6" | "tree-8" => Self::Pioneer,
            "tree-10" | "tree-11" => Self::Willow,
            _ => Self::Broadleaf,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// `variant` marked as this species.
    pub fn mark(self, variant: u32) -> u32 {
        (variant & !SPECIES_MASK) | ((self as u32 + 1) << SPECIES_SHIFT)
    }

    /// `variant`, random bits, made safe for a tree whose species does not
    /// matter: it may turn out any kind but a willow, which only `mark` gives.
    pub fn any(variant: u32) -> u32 {
        variant & !(0b100 << SPECIES_SHIFT)
    }

    /// The species a tree's variant carries, if any.
    pub fn of_variant(variant: u32) -> Option<Self> {
        match (variant & SPECIES_MASK) >> SPECIES_SHIFT {
            1 => Some(Self::Broadleaf),
            2 => Some(Self::Conifer),
            3 => Some(Self::Pioneer),
            4 => Some(Self::Willow),
            _ => None,
        }
    }
}

/// The bush looks, in the order `plants.rs` builds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shrub {
    /// Round and leafy: hazel under and around woods.
    Hazel,
    /// Low, wide and dark: juniper on dry, rocky or high ground.
    Juniper,
    /// Ragged and pale: hawthorn and bramble out in the open.
    Thorn,
    /// Tall and grey-green: willow scrub by water.
    Willow,
}

/// The noise layers plants are placed by.
pub struct Vegetation {
    /// Woods where high, open land where low.
    woods: Fbm<Perlin>,
    /// Which species leads each stand.
    stands: Perlin,
    /// Clumps of scrub over open land.
    scrub: Perlin,
}

/// What a spot offers a plant.
struct Spot {
    world: Vec2,
    y: f32,
    /// How upright the ground is (the normal's Y).
    flat: f32,
    /// How woody the spot is, 0 (open) to 1 (inside a wood).
    canopy: f32,
    moisture: f32,
    /// How rocky the biome is.
    rocky: f32,
    /// 1 at the water's edge, 0 from 30 m out.
    riparian: f32,
    /// 0 below the upland, 1 at the tree line.
    alpine: f32,
}

impl Spot {
    /// How much of a wood's edge the spot is: 1 halfway in.
    fn edge(&self) -> f32 {
        self.canopy * (1.0 - self.canopy) * 4.0
    }
}

impl Vegetation {
    pub fn new(seed: u32) -> Self {
        Self {
            woods: Fbm::<Perlin>::new(seed.wrapping_add(20))
                .set_octaves(3)
                .set_frequency(1.0 / 260.0)
                .set_persistence(0.5),
            stands: Perlin::new(seed.wrapping_add(21)),
            scrub: Perlin::new(seed.wrapping_add(22)),
        }
    }

    /// How woody `world` is, 0 to 1, where the biome's tree density is
    /// `density`: woods are patches whose share of the land grows with the
    /// density, from rare copses in meadow to forest with a few clearings.
    fn canopy(&self, world: Vec2, density: f32) -> f32 {
        let p = [f64::from(world.x), f64::from(world.y)];
        let woods = self.woods.get(p) as f32;
        let threshold = 0.42 - 0.95 * density;
        smoothstep(threshold - 0.05, threshold + 0.09, woods)
    }

    fn stand(&self, world: Vec2, offset: f64) -> f32 {
        let p = [f64::from(world.x) / 90.0, f64::from(world.y) / 90.0];
        self.stands.get([p[0] + offset, p[1] - offset]) as f32
    }

    /// The species that suits `spot`, mostly that of its stand. Willows are
    /// placed on their own (`willows`).
    fn species(&self, spot: &Spot, jitter: f32) -> Species {
        let upland = smoothstep(12.0, 45.0, spot.y);
        let steep = smoothstep(0.97, 0.86, spot.flat);
        let dry = 1.0 - spot.moisture;
        let scores = [
            0.75 - 0.9 * upland + 0.5 * spot.moisture + 0.5 * self.stand(spot.world, 0.0),
            0.15 + 1.3 * upland
                + 0.9 * dry * spot.rocky
                + 0.6 * steep
                + 2.0 * spot.alpine
                + 0.5 * self.stand(spot.world, 17.3),
            0.3 + 1.2 * spot.edge() + 0.9 * spot.riparian - 0.4 * upland
                + 0.5 * self.stand(spot.world, 41.9),
        ];
        let mut best = (Species::Broadleaf, f32::MIN);
        for (species, score) in Species::ALL.into_iter().zip(scores) {
            // A little chance, apart for each species, mixes the stands.
            let chance = (jitter * 97.13 * (species.index() + 1) as f32).fract() - 0.5;
            let score = score + chance * 0.5;
            if score > best.1 {
                best = (species, score);
            }
        }
        best.0
    }

    /// The bush look that suits `spot`.
    fn shrub(&self, spot: &Spot, roll: f32) -> Shrub {
        if spot.riparian > roll {
            Shrub::Willow
        } else if (1.0 - spot.moisture) * spot.rocky + spot.alpine > roll * 0.8 {
            Shrub::Juniper
        } else if spot.canopy > 0.3 || roll < 0.35 {
            Shrub::Hazel
        } else {
            Shrub::Thorn
        }
    }

    /// How likely a willow is at `world`: in groves on the low banks of
    /// lakes, and once in a long while alone by a river.
    fn willows(&self, world: Vec2, water: &WaterSample) -> f32 {
        if water.marsh || water.white > 0.15 || !(1.5..9.5).contains(&water.outside) {
            return 0.0;
        }
        if water.lake > 12.0 {
            return 0.004;
        }
        0.62 * smoothstep(-0.25, 0.2, self.stand(world, 77.7))
    }

    /// How likely a bush is at `world`, before the ground is looked at:
    /// thick in a wood's mantle, sparse under its canopy, in clumps over
    /// open land, and more on dry, rocky ground.
    fn bush_chance(&self, world: Vec2, canopy: f32, rocky: f32) -> f32 {
        let p = [f64::from(world.x) / 70.0, f64::from(world.y) / 70.0];
        let clumps = smoothstep(0.25, 0.55, self.scrub.get(p) as f32);
        let mantle = canopy * (1.0 - canopy) * 4.0;
        0.9 * mantle + 0.2 * canopy * canopy + (1.0 - canopy) * (0.5 * clumps + 0.2 * rocky)
    }
}

/// How woody `world` is, 0 (open land) to 1 (inside a wood).
pub(crate) fn woodiness(height: &TerrainHeight, world: Vec2) -> f32 {
    let density = height.biomes.params(world.x, world.y).tree_density;
    height.vegetation.canopy(world, density)
}

/// Whether nothing may grow at `world`: the start, places, roads, fields,
/// water and landmarks.
fn kept_clear(height: &TerrainHeight, world: Vec2, water: f32) -> bool {
    world.length() < CLEAR_START_RADIUS
        || height.on_site(world, 6.0)
        || height.on_road(world)
        || height.water(world).outside < water
        || in_field(height, world)
        || !height.landmarks.clear(height, world)
}

/// The spot at `world`, whose canopy is `canopy`; `None` where nothing
/// grows (too high, too low, too steep).
fn spot(height: &TerrainHeight, world: Vec2, canopy: f32, min_flat: f32) -> Option<Spot> {
    let y = height.height(world.x, world.y);
    if !in_tree_band(y) {
        return None;
    }
    let flat = height.normal(world.x, world.y, 1.0).y;
    if flat < min_flat {
        return None;
    }
    let weights = height.biomes.weights(world.x, world.y);
    let biome = blend(weights);
    let water = height.water(world).outside;
    Some(Spot {
        world,
        y,
        flat,
        canopy,
        moisture: biome.moisture,
        rocky: weights[Biome::ROCKY],
        riparian: smoothstep(30.0, 4.0, water),
        alpine: smoothstep(SNOW_LINE - 36.0, SNOW_LINE - 12.0, y),
    })
}

/// The wild trees and bushes of one chunk.
pub fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut rng = SplitMix::new(seed ^ 0x7EE5, coord.0);
    let mut plants = trees(height, coord, &mut rng);
    plants.extend(bushes(height, coord, &mut rng));
    plants
}

fn trees(height: &TerrainHeight, coord: ChunkCoord, rng: &mut SplitMix) -> Vec<PropPlacement> {
    let vegetation = &height.vegetation;
    let center = coord.center();
    let cells = (CHUNK_SIZE / TREE_CELL) as i32;
    let watered = !height.water_features(coord.0).is_empty();
    let mut trees = Vec::new();
    for row in 0..cells {
        for column in 0..cells {
            let (jx, jz, keep, yaw, size, jitter) = (
                rng.unit(),
                rng.unit(),
                rng.unit(),
                rng.unit() * TAU,
                rng.unit(),
                rng.unit(),
            );
            let local = (Vec2::new(column as f32 + jx, row as f32 + jz)) * TREE_CELL
                - Vec2::splat(CHUNK_SIZE / 2.0);
            let world = center + local;
            // The cheapest tests first: a height takes many noise samples,
            // and a normal four heights.
            let density = height.biomes.params(world.x, world.y).tree_density;
            let canopy = vegetation.canopy(world, density);
            // Inside woods nearly every cell holds a tree; out in the open
            // a few stand alone.
            let willows = if watered {
                vegetation.willows(world, &height.water(world))
            } else {
                0.0
            };
            let willow = keep < willows;
            if !willow && keep >= canopy * 0.92 + density * 0.2 {
                continue;
            }
            if kept_clear(height, world, if willow { 1.5 } else { 2.5 }) {
                continue;
            }
            let Some(spot) = spot(height, world, canopy, 0.86) else {
                continue;
            };
            // Toward the tree line trees thin out and shrink.
            if !willow && keep >= (canopy * 0.92 + density * 0.2) * (1.0 - 0.8 * spot.alpine) {
                continue;
            }
            if willow && spot.alpine > 0.0 {
                continue;
            }
            let species = if willow {
                Species::Willow
            } else {
                vegetation.species(&spot, jitter)
            };
            // Old trees inside a wood, young ones in its mantle.
            let young = !willow && size < 0.4 * spot.edge();
            let scale = if willow {
                0.7 + size * 0.45
            } else if young {
                0.35 + size * 0.5
            } else {
                (0.75 + size * 0.45 + 0.25 * canopy) * (1.0 - 0.45 * spot.alpine)
            };
            let mut variant = species.mark(rng.next() as u32 & !DEAD);
            // A few snags stand in old woods.
            if canopy > 0.85 && !young && !willow && jitter < 0.03 {
                variant |= DEAD;
            }
            trees.push(PropPlacement {
                kind: PropKind::Tree,
                position: Vec3::new(local.x, spot.y, local.y),
                yaw,
                pitch: 0.0,
                scale,
                variant,
            });
        }
    }
    trees
}

fn bushes(height: &TerrainHeight, coord: ChunkCoord, rng: &mut SplitMix) -> Vec<PropPlacement> {
    let vegetation = &height.vegetation;
    let center = coord.center();
    let watered = !height.water_features(coord.0).is_empty();
    let mut bushes = Vec::new();
    let extra = if watered { SHORE_BUSHES } else { 0 };
    for attempt in 0..BUSH_ATTEMPTS + extra {
        let local = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * CHUNK_SIZE;
        let (keep, yaw, size, roll) = (rng.unit(), rng.unit() * TAU, rng.unit(), rng.unit());
        let world = center + local;
        let params = height.biomes.params(world.x, world.y);
        let canopy = vegetation.canopy(world, params.tree_density);
        let rocky = (0.5 - params.moisture).max(0.0) * 2.0;
        // Scrub crowds the overgrown stretches of a shore.
        let shore = if watered {
            let water = height.water(world);
            height.shore(world, &water).overgrown * smoothstep(12.0, 6.0, water.outside)
        } else {
            0.0
        };
        let inland = if attempt < BUSH_ATTEMPTS {
            vegetation.bush_chance(world, canopy, rocky)
        } else {
            0.0
        };
        if keep >= inland.max(0.75 * shore) {
            continue;
        }
        if kept_clear(height, world, 1.5) {
            continue;
        }
        let Some(spot) = spot(height, world, canopy, 0.78) else {
            continue;
        };
        let shrub = vegetation.shrub(&spot, roll);
        bushes.push(PropPlacement {
            kind: PropKind::Bush,
            position: Vec3::new(local.x, spot.y, local.y),
            yaw,
            pitch: 0.0,
            scale: (0.7 + size * 0.6) * (1.0 - 0.3 * spot.alpine),
            // Bushes have no models by default, so the look is the variant;
            // the high bits vary the pick among any models.
            variant: shrub as u32 + 4 * (rng.next() as u32 >> 8),
        });
    }
    bushes
}
