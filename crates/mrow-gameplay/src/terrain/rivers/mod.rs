//! Rivers and the lakes they spring from or end in. Rivers are traced per
//! 1 km tile, and the few big rivers per 8 km tile, on the broad terrain
//! (`trace.rs`) and cached; their reaches and
//! lakes are then indexed per 64 m cell (one terrain chunk), so a point
//! only looks at the water near it. Sampling a point gives the valley the
//! water carves there, how much the erosion filter may act (it fades out
//! near water, leaving valley floors smooth), and the gravel of the beds.
//! Swamps add marsh pools (`marsh.rs`), shallow lakes of their own.
//! `water.rs` builds the water surfaces each chunk draws.

mod basin;
mod join;
mod marsh;
mod meet;
mod trace;
pub(super) mod water;

use std::{
    collections::HashMap,
    sync::{Arc, PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{WATER_LEVEL, biome::BiomeMap, smoothstep};
pub use trace::RiverPath;
use trace::{BIG_STEPS, BIG_TILE, MAX_STEPS, STEP, big_river, depth_for, tile_rivers};

/// Side of the square tile rivers are traced per, in metres.
pub const TILE: f32 = 1024.0;
/// Side of an index cell; the same as a terrain chunk.
const CELL: f32 = super::CHUNK_SIZE;
/// How far beyond its channel or shore water shapes the ground.
const REACH: f32 = 90.0;
/// The longest a small river runs from its spring, in metres.
pub(super) const LONGEST: f32 = MAX_STEPS as f32 * STEP;
/// Half the width from which a river counts as big: only big rivers grow
/// this wide.
pub const BIG_WIDTH: f32 = 9.0;
/// The most a levee raises the ground, in metres.
const MAX_LEVEE: f32 = 3.0;
/// How far from the water a levee reaches, in metres.
const LEVEE_REACH: f32 = 30.0;
/// Depth of a lake below its surface at the middle.
const LAKE_DEPTH: f32 = 3.0;

/// A point on a river's centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverPoint {
    pub position: Vec2,
    /// Height of the channel's bottom.
    pub bed: f32,
    pub width: f32,
    /// Unit vector across the river, to its right bank.
    pub side: Vec2,
}

impl RiverPoint {
    /// Height of the water's surface.
    pub fn surface(&self) -> f32 {
        self.bed + depth_for(self.width) * 0.65
    }
}

/// A lake at a river's spring or end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lake {
    pub center: Vec2,
    pub radius: f32,
    /// Height of the water's surface.
    pub level: f32,
    /// A swamp's shallow pool with mounds standing in it (`marsh.rs`),
    /// rather than a deep lake.
    pub marsh: bool,
}

impl Lake {
    /// Widest the shore reaches, as a share of `radius`.
    pub const SPREAD: f32 = 1.4;

    /// Distance from the centre to the shore toward `direction`: a few
    /// lobes and bays, set by where the lake lies.
    pub fn shore(&self, direction: Vec2) -> f32 {
        let angle = direction.y.atan2(direction.x);
        let phase = (self.center.dot(Vec2::new(12.9898, 78.233)).sin() * 43_758.547).fract()
            * std::f32::consts::TAU;
        self.radius
            * (1.0
                + 0.2 * (2.0 * angle + phase).sin()
                + 0.12 * (3.0 * angle + phase * 2.3).sin()
                + 0.07 * (5.0 * angle + phase * 3.7).sin())
    }

    /// How far `point` is outside the lake's shore (negative inside).
    pub fn outside(&self, point: Vec2) -> f32 {
        let offset = point - self.center;
        offset.length() - self.shore(offset)
    }
}

/// Something water shapes: a straight reach of river or a lake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
    /// Its two ends, and how the bed climbs along the reach upstream of it:
    /// the way up, as long as the grade.
    Reach(RiverPoint, RiverPoint, Vec2),
    Lake(Lake),
}

impl Feature {
    /// The ground this feature carves at `point`, its water's surface
    /// nearest `point`, and how far `point` is outside its water (negative
    /// inside).
    pub(super) fn shape(&self, point: Vec2) -> (f32, f32, f32) {
        match *self {
            Self::Reach(a, b, climb) => {
                let along = b.position - a.position;
                let projected = (point - a.position).dot(along) / along.length_squared().max(1e-6);
                let t = projected.clamp(0.0, 1.0);
                let distance = point.distance(a.position + along * t);
                let width = a.width + (b.width - a.width) * t;
                // Upstream of the reach its bed keeps climbing at the
                // river's slope, so on steep runs a reach's valley does
                // not undercut the water above it.
                let behind = (-projected).max(0.0) * along.length();
                let own = (a.bed - b.bed) * (-projected).max(0.0);
                // So does its valley toward the reach above, or the pool
                // below a waterfall would hollow out the cliff under it.
                let offset = point - (a.position + along * t);
                let channel = width * (1.0 - (behind / width).min(1.0));
                let beyond = (1.0 - channel / offset.length().max(1e-3)).max(0.0);
                let above = offset.dot(climb) * beyond;
                let bed = a.bed + (b.bed - a.bed) * t + own.max(above).max(0.0);
                let depth = depth_for(width);
                let ground = if distance <= width {
                    bed + depth * (distance / width).powi(2)
                } else {
                    bank(bed + depth, distance - width)
                };
                (ground, bed + depth * 0.65, distance - width)
            }
            Self::Lake(lake) => {
                let offset = point - lake.center;
                let shore = lake.shore(offset);
                let distance = offset.length();
                let ground = if distance > shore {
                    bank(lake.level + 0.4, distance - shore)
                } else if lake.marsh {
                    marsh::floor(&lake, point, distance, shore)
                } else {
                    lake.level - LAKE_DEPTH + (LAKE_DEPTH + 0.4) * (distance / shore).powi(2)
                };
                (ground, lake.level, distance - shore)
            }
        }
    }

    /// The square this feature shapes.
    fn bounds(&self) -> (Vec2, Vec2) {
        match *self {
            Self::Reach(a, b, _) => {
                let margin = Vec2::splat(a.width.max(b.width) + REACH);
                (
                    a.position.min(b.position) - margin,
                    a.position.max(b.position) + margin,
                )
            }
            Self::Lake(lake) => {
                let margin = Vec2::splat(lake.radius * Lake::SPREAD + REACH);
                (lake.center - margin, lake.center + margin)
            }
        }
    }
}

/// One lake per hollow: rivers that reach the same hollow each leave a
/// lake there, so overlapping lakes merge into the widest of them, at the
/// lowest of their levels. Sorted first, so the result does not depend on
/// the order rivers were found in.
fn merge_lakes(mut lakes: Vec<Lake>) -> Vec<Lake> {
    lakes.sort_by(|a, b| {
        b.radius
            .total_cmp(&a.radius)
            .then(a.center.x.total_cmp(&b.center.x))
            .then(a.center.y.total_cmp(&b.center.y))
    });
    let mut merged: Vec<Lake> = Vec::new();
    for lake in lakes {
        match merged
            .iter_mut()
            .find(|kept| kept.center.distance(lake.center) < kept.radius + lake.radius * 0.5)
        {
            Some(kept) => kept.level = kept.level.min(lake.level),
            None => merged.push(lake),
        }
    }
    merged
}

/// A valley side `outside` metres beyond the water's edge at `edge`:
/// gentle near the water, steepening up the valley.
fn bank(edge: f32, outside: f32) -> f32 {
    edge + outside * 0.25 + outside * outside * 0.012
}

/// What water does to the ground at one point.
#[derive(Clone, Copy, Debug)]
pub struct WaterSample {
    /// The lowest valley floor the water carves here (`INFINITY` if none).
    pub carve: f32,
    /// The lowest the ground may be here: just above the nearby water's
    /// surface, falling away from its edge (`NEG_INFINITY` if none). Where
    /// water would stand above the land beside it, the land rises into a
    /// rim or levee that holds it.
    pub levee: f32,
    /// How far the point is from the nearest water's edge within `REACH`
    /// (`INFINITY` if there is none that near).
    pub outside: f32,
    /// The same, counting only lakes, not marsh pools: roads keep clear of
    /// lakes but cross pools on banks of their own.
    pub lake: f32,
    /// Surface height of that nearest water (`NEG_INFINITY` if none).
    pub surface: f32,
    /// Whether that nearest water is a marsh pool.
    pub marsh: bool,
}

impl WaterSample {
    const DRY: Self = Self {
        carve: f32::INFINITY,
        levee: f32::NEG_INFINITY,
        outside: f32::INFINITY,
        lake: f32::INFINITY,
        surface: f32::NEG_INFINITY,
        marsh: false,
    };

    /// What `features`, those of the cell `point` is in, do there.
    pub(super) fn among(features: &[Feature], point: Vec2) -> Self {
        let mut sample = Self::DRY;
        for feature in features {
            let (ground, surface, outside) = feature.shape(point);
            if outside < REACH {
                sample.carve = sample.carve.min(ground);
                // A rim only right beside the water, and none where the
                // water is at sea level (the sea holds it). Both fade
                // gradually, so no end of a reach shows as a step.
                let fade = smoothstep(WATER_LEVEL, WATER_LEVEL + 1.5, surface)
                    * smoothstep(LEVEE_REACH, LEVEE_REACH * 0.5, outside);
                let rim = surface + 0.5 - outside.max(0.0) * 0.3;
                sample.levee = sample.levee.max(rim - (1.0 - fade) * 500.0);
                if outside < sample.outside {
                    sample.outside = outside;
                    sample.surface = surface;
                    sample.marsh = matches!(feature, Feature::Lake(lake) if lake.marsh);
                }
                if matches!(feature, Feature::Lake(lake) if !lake.marsh) {
                    sample.lake = sample.lake.min(outside);
                }
            }
        }
        sample
    }

    /// Strength of the erosion filter here: none in the water and on its
    /// strand, full a little way up the bank.
    pub fn erosion(&self) -> f32 {
        smoothstep(1.0, 14.0, self.outside)
    }

    /// `ground` with the valley carved into it, rounded where the valley
    /// side meets the land.
    pub fn carved(&self, ground: f32) -> f32 {
        // A low rim at most, and none built up out of the sea.
        let rim = MAX_LEVEE * smoothstep(WATER_LEVEL - 1.0, WATER_LEVEL + 1.0, ground);
        let levee = self.levee.min(ground + rim);
        let held = if levee > ground - 1.0 {
            -smooth_min(-ground, -levee, 1.0)
        } else {
            ground
        };
        smooth_min(held, self.carve, 2.0)
    }

    /// How much of the ground here is the gravel of a bed or shore; marsh
    /// pools have none.
    pub fn gravel(&self) -> f32 {
        if self.marsh {
            0.0
        } else {
            smoothstep(2.0, -0.3, self.outside)
        }
    }

    /// The height of the water's surface at the point, if it is in water.
    pub fn water_surface(&self) -> Option<f32> {
        (self.outside < 0.0).then_some(self.surface)
    }
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if a.is_infinite() {
        return b;
    }
    if b.is_infinite() {
        return a;
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

/// The rivers and lakes of one world seed, traced and indexed on demand.
pub struct RiverMap {
    seed: u32,
    /// Where swamps hold marsh pools.
    biomes: BiomeMap,
    traced: RwLock<HashMap<IVec2, Arc<Vec<RiverPath>>>>,
    big: RwLock<HashMap<IVec2, Arc<Option<RiverPath>>>>,
    /// The same, ending where they join a longer big river.
    joined: RwLock<HashMap<IVec2, Arc<Option<RiverPath>>>>,
    cells: RwLock<HashMap<IVec2, Arc<[Feature]>>>,
}

impl RiverMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            biomes: BiomeMap::new(seed),
            traced: RwLock::default(),
            big: RwLock::default(),
            joined: RwLock::default(),
            cells: RwLock::default(),
        }
    }

    /// How many tiles away a river that reaches a tile can spring.
    pub(super) fn range() -> i32 {
        ((MAX_STEPS as f32 * STEP + REACH * 2.0) / TILE).ceil() as i32
    }

    pub fn tile_of(point: Vec2) -> IVec2 {
        (point / TILE).floor().as_ivec2()
    }

    /// The rivers springing in `tile`. `base` is the broad terrain height.
    pub fn rivers_in(&self, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Arc<Vec<RiverPath>> {
        if let Some(rivers) = self
            .traced
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&tile)
        {
            return rivers.clone();
        }
        let rivers = Arc::new(tile_rivers(self.seed, tile, base));
        self.traced
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(tile)
            .or_insert(rivers)
            .clone()
    }

    /// The big river springing in the 8 km big tile `tile`, if any.
    pub fn big_river_in(&self, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Arc<Option<RiverPath>> {
        if let Some(river) = (self.big.read().unwrap_or_else(PoisonError::into_inner)).get(&tile) {
            return river.clone();
        }
        let river = Arc::new(big_river(self.seed, tile, base));
        (self.big.write().unwrap_or_else(PoisonError::into_inner))
            .entry(tile)
            .or_insert(river)
            .clone()
    }

    /// The big river springing in `tile`, up to where it joins a longer big
    /// river (`join.rs`).
    pub fn big_river_joined(
        &self,
        tile: IVec2,
        base: &impl Fn(Vec2) -> f32,
    ) -> Arc<Option<RiverPath>> {
        let cached = self.joined.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(river) = cached.get(&tile) {
            return river.clone();
        }
        drop(cached);
        let own = self.big_river_in(tile, base);
        let joined = own.as_ref().as_ref().and_then(|river| {
            let low = (river.points.iter()).fold(Vec2::MAX, |low, p| low.min(p.position));
            let high = (river.points.iter()).fold(Vec2::MIN, |high, p| high.max(p.position));
            // Longer rivers win; of two as long, the one from the lower tile.
            let rank = |river: &RiverPath, tile: IVec2| (river.points.len(), -tile.x, -tile.y);
            let others: Vec<Arc<Option<RiverPath>>> = Self::big_tiles_near(low, high, REACH)
                .filter(|other| *other != tile)
                .map(|other| (other, self.big_river_in(other, base)))
                .filter(|(other, them)| {
                    (them.as_ref().as_ref())
                        .is_some_and(|them| rank(them, *other) > rank(river, tile))
                })
                .map(|(_, them)| them)
                .collect();
            let into = join::Joined::new(
                (others.iter()).filter_map(|them| Some(&them.as_ref().as_ref()?.points[..])),
            );
            join::cut(river, &into)
        });
        (self.joined.write().unwrap_or_else(PoisonError::into_inner))
            .entry(tile)
            .or_insert(Arc::new(joined))
            .clone()
    }

    /// The big tiles whose big river may come within `margin` of the square
    /// from `low` to `high`.
    pub fn big_tiles_near(low: Vec2, high: Vec2, margin: f32) -> impl Iterator<Item = IVec2> {
        let reach = BIG_STEPS as f32 * STEP + margin;
        let first = ((low - reach) / BIG_TILE).floor().as_ivec2();
        let last = ((high + reach) / BIG_TILE).floor().as_ivec2();
        (first.y..=last.y).flat_map(move |z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
    }

    /// The water features that shape the 64 m cell `cell`.
    pub fn features(&self, cell: IVec2, base: &impl Fn(Vec2) -> f32) -> Arc<[Feature]> {
        if let Some(features) = self
            .cells
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
        {
            return features.clone();
        }
        let tile = Self::tile_of(cell.as_vec2() * CELL);
        let built = self.index_tile(tile, base);
        let mut cells = self.cells.write().unwrap_or_else(PoisonError::into_inner);
        for (key, features) in built {
            cells.entry(key).or_insert(features);
        }
        cells.get(&cell).cloned().unwrap_or_else(|| Arc::from([]))
    }

    /// Sorts the features of every river that can reach `tile` into its
    /// cells.
    fn index_tile(&self, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Vec<(IVec2, Arc<[Feature]>)> {
        let per_tile = (TILE / CELL) as i32;
        let first = tile * per_tile;
        let mut lists: Vec<Vec<Feature>> = vec![Vec::new(); (per_tile * per_tile) as usize];
        let range = Self::range();
        let mut courses = Vec::new();
        let mut lakes = Vec::new();
        for dx in -range..=range {
            for dz in -range..=range {
                for river in self.rivers_in(tile + IVec2::new(dx, dz), base).iter() {
                    courses.push(river.points.clone());
                    lakes.extend_from_slice(&river.lakes);
                }
            }
        }
        // Big rivers that pass within a small river's run of this tile:
        // they may meet the small rivers that reach it.
        let (tile_low, tile_high) = (tile.as_vec2() * TILE, (tile + 1).as_vec2() * TILE);
        let margin = MAX_STEPS as f32 * STEP + REACH * 2.0;
        let mut bigs = Vec::new();
        for big in Self::big_tiles_near(tile_low, tile_high, margin) {
            let river = self.big_river_joined(big, base);
            if let Some(path) = river.as_ref() {
                let near = path.points.iter().any(|point| {
                    point.position.cmpge(tile_low - margin).all()
                        && point.position.cmple(tile_high + margin).all()
                });
                if near {
                    bigs.push(river.clone());
                }
            }
        }
        // Small rivers end where they reach a big one.
        let into = join::Joined::new(
            (bigs.iter()).filter_map(|river| Some(&river.as_ref().as_ref()?.points[..])),
        );
        courses.retain_mut(|points| match into.joined_at(points) {
            Some(end) => {
                points.truncate(end + 1);
                points.len() >= 2
            }
            None => true,
        });
        for river in bigs.iter().filter_map(|river| river.as_ref().as_ref()) {
            courses.push(river.points.clone());
            lakes.extend_from_slice(&river.lakes);
        }
        // Pools whose shores can reach this tile: from it and those beside it.
        for dx in -1..=1 {
            for dz in -1..=1 {
                let near = tile + IVec2::new(dx, dz);
                lakes.extend(marsh::pools(self.seed, near, &self.biomes, base));
            }
        }
        let mut lakes = merge_lakes(lakes);
        marsh::level_overlaps(&mut lakes);
        // Courses from kilometres around are here for where they meet others;
        // only the few that reach this tile need settling themselves.
        let tile_low = tile.as_vec2() * TILE;
        let reaches_tile = |points: &[RiverPoint]| {
            points.windows(2).any(|pair| {
                let (low, high) = Feature::Reach(pair[0], pair[1], Vec2::ZERO).bounds();
                high.cmpge(tile_low).all() && low.cmple(tile_low + TILE).all()
            })
        };
        meet::settle(&mut courses, &mut lakes, reaches_tile);
        courses.retain(|points| reaches_tile(points));
        let mut features = Vec::new();
        for points in &courses {
            let mut climb = Vec2::ZERO;
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                features.push(Feature::Reach(a, b, climb));
                let back = a.position - b.position;
                climb = back * (a.bed - b.bed) / back.length_squared().max(1e-3);
            }
        }
        features.extend(lakes.into_iter().map(Feature::Lake));
        for feature in features {
            let (low, high) = feature.bounds();
            let low = (low / CELL).floor().as_ivec2().max(first) - first;
            let high = (high / CELL).floor().as_ivec2().min(first + per_tile - 1) - first;
            for x in low.x..=high.x {
                for z in low.y..=high.y {
                    lists[(z * per_tile + x) as usize].push(feature);
                }
            }
        }
        lists
            .into_iter()
            .enumerate()
            .map(|(index, list)| {
                let index = index as i32;
                let cell = first + IVec2::new(index % per_tile, index / per_tile);
                (cell, Arc::from(list))
            })
            .collect()
    }

    /// What water does to the ground at `point`.
    pub fn sample(&self, point: Vec2, base: &impl Fn(Vec2) -> f32) -> WaterSample {
        let features = self.features((point / CELL).floor().as_ivec2(), base);
        WaterSample::among(&features, point)
    }
}
