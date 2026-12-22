//! The terrain height field: seeded noise layers shaped by the biome, the
//! erosion filter, rivers and lakes, fjord passages, shore cliffs, the
//! flattened start area and site pads. Pure functions of the seed, so chunks
//! generated in any order meet without seams. `cover.rs` says what the
//! ground is made of, `places.rs` what is built where.

mod cover;
mod places;

use std::sync::{Arc, OnceLock};

use bevy::prelude::*;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin, RidgedMulti};

use super::{
    biome::{Biome, BiomeMap, BiomeParams, blend},
    erosion::Erosion,
    farmland::Farmland,
    landmarks::LandmarkMap,
    railways::{Bed, RailwayMap},
    rivers::{Feature, Lake, Reach, RiverMap, WaterSample},
    roads::{Bore, RoadMap, RoadSample},
    sites::{PAD_BLEND, Site, SiteMap},
    summits::{self, SummitMap},
    towns::{Town, TownMap},
    vegetation::Vegetation,
};

pub use cover::{ASPHALT, DIRT, GRASS, KINDS, MUD, ROCK, SAND, SNOW, SOIL};

/// Height of the sea surface, in metres.
pub const WATER_LEVEL: f32 = -6.0;
/// Radius around the world origin that is kept flat for the start.
const START_FLAT_RADIUS: f32 = 30.0;
/// Width of the blend from the flat start area into the noise terrain.
const START_BLEND: f32 = 50.0;
pub const SNOW_LINE: f32 = 70.0;
/// Distance to the points the erosion filter takes the slope from, in metres.
pub(super) const SLOPE_STEP: f32 = 3.0;
/// Height of the rolling hills where a biome's relief is 1, in metres.
const HILLS: f32 = 15.0;

/// Samples terrain height and colour for one world seed.
pub struct TerrainHeight {
    hills: Fbm<Perlin>,
    mountains: RidgedMulti<Perlin>,
    ranges: Perlin,
    detail: Perlin,
    tint: Perlin,
    /// Fjord passages run where this is near zero.
    channels: Perlin,
    /// Bends the fjord passages.
    fjord_warp: Perlin,
    /// Fine bumps that keep fjord passages from looking graded.
    roughness: Fbm<Perlin>,
    /// Where shores rise in cliffs, and how high.
    cliffs: Perlin,
    erosion: Erosion,
    pub biomes: BiomeMap,
    pub farmland: Farmland,
    pub sites: SiteMap,
    pub summits: SummitMap,
    pub towns: TownMap,
    pub roads: RoadMap,
    pub railways: RailwayMap,
    pub rivers: RiverMap,
    pub vegetation: Vegetation,
    pub landmarks: LandmarkMap,
    /// Height of the flat start area (`start_height()`).
    start_height: OnceLock<f32>,
}

impl TerrainHeight {
    pub fn new(seed: u32) -> Self {
        Self {
            // Three broad octaves: rolling, not lumpy.
            hills: Fbm::<Perlin>::new(seed.wrapping_add(1))
                .set_octaves(3)
                .set_frequency(1.0 / 250.0)
                .set_persistence(0.38),
            mountains: RidgedMulti::<Perlin>::new(seed.wrapping_add(2))
                .set_octaves(5)
                .set_frequency(1.0 / 1100.0),
            detail: Perlin::new(seed.wrapping_add(3)),
            tint: Perlin::new(seed.wrapping_add(4)),
            channels: Perlin::new(seed.wrapping_add(5)),
            fjord_warp: Perlin::new(seed.wrapping_add(6)),
            roughness: Fbm::<Perlin>::new(seed.wrapping_add(7))
                .set_octaves(3)
                .set_frequency(1.0 / 16.0)
                .set_persistence(0.5),
            cliffs: Perlin::new(seed.wrapping_add(8)),
            ranges: Perlin::new(seed.wrapping_add(12)),
            erosion: Erosion::new(seed.wrapping_add(9)),
            biomes: BiomeMap::new(seed),
            farmland: Farmland::new(seed),
            sites: SiteMap::new(seed),
            summits: SummitMap::new(seed),
            towns: TownMap::new(seed),
            roads: RoadMap::default(),
            railways: RailwayMap::new(seed),
            rivers: RiverMap::new(seed),
            vegetation: Vegetation::new(seed),
            landmarks: LandmarkMap::new(seed),
            start_height: OnceLock::new(),
        }
    }

    /// Height of the start, kept above the sea even where the noise dips
    /// below it. Worked out when first needed, in a chunk's task: it traces
    /// the rivers around the start, which would stall the main thread.
    fn start_height(&self) -> f32 {
        *self
            .start_height
            .get_or_init(|| self.raw(0.0, 0.0).max(WATER_LEVEL + 4.0))
    }

    /// The broad shape at world `x`, `z`: continents, hills, and
    /// mountains, before erosion, detail, and water.
    fn broad(&self, x: f32, z: f32) -> Broad {
        let p = [f64::from(x), f64::from(z)];
        let continents = self.biomes.continents(x, z);
        let weights = self.biomes.weights_at(x, z, continents);
        let hills = self.hills.get(p) as f32;
        // Mountains rise only where the continent layer is high.
        let mask = smoothstep(0.05, 0.45, continents);
        let mountains = if mask > 0.0 { self.ranges(p) } else { 0.0 };
        let biome = blend(weights);
        let farmland = weights[Biome::FARMLAND];
        let farm_hills = if farmland > 0.0 {
            farmland * self.farmland.hills(Vec2::new(x, z))
        } else {
            0.0
        };
        Broad {
            height: continents * 38.0
                + shelf(continents)
                + hills * HILLS * biome.relief
                + mask * mountains
                + farm_hills,
            continents,
            hills,
            biome,
            weights,
        }
    }

    /// Mountain ranges, in metres before the continent mask: a broad,
    /// round-crested main ridge with flanks falling away over a few hundred
    /// metres, rising and falling into summits and saddles along its
    /// length, and spurs branching from it where it is high. Erosion cuts
    /// the flanks into gullies.
    fn ranges(&self, p: [f64; 2]) -> f32 {
        let ridge = |scale: f64, offset: f64, round: f32| {
            let n = self
                .ranges
                .get([p[0] / scale + offset, p[1] / scale - offset]) as f32;
            (1.0 - (n * n + round * round).sqrt()).max(0.0)
        };
        // Rising and falling along its length, a ridge breaks into summits
        // and saddles, so a ridge line that closes on itself reads as a
        // chain of peaks rather than a crater wall.
        let along = smoothstep(
            -0.3,
            0.5,
            self.ranges
                .get([p[0] / 1700.0 + 77.3, p[1] / 1700.0 - 41.9]) as f32,
        );
        let main = ridge(1100.0, 0.0, 0.14) * (0.25 + 0.75 * along);
        let spurs = ridge(380.0, 31.7, 0.1);
        main.powi(2) * 82.0 + main * spurs.powi(3) * 44.0
    }

    /// The terrain before anything has worked on it: everything but erosion
    /// and water.
    pub(crate) fn river_base(&self, point: Vec2) -> f32 {
        let broad = self.broad(point.x, point.y);
        self.shaped(point.x, point.y, &broad, broad.height)
    }

    /// What roads are routed by: `river_base`, and the share of forest.
    pub(super) fn route_base(&self, point: Vec2) -> (f32, f32) {
        let broad = self.broad(point.x, point.y);
        let ground = self.shaped(point.x, point.y, &broad, broad.height);
        (ground, broad.weights[Biome::FOREST])
    }

    /// `land` (the broad height, eroded or not) with detail, shore cliffs,
    /// and fjords added.
    fn shaped(&self, x: f32, z: f32, broad: &Broad, land: f32) -> f32 {
        let p = [f64::from(x) / 22.0, f64::from(z) / 22.0];
        self.shaped_with(x, z, broad, land, self.detail.get(p) as f32)
    }

    /// `shaped`, with `detail` for the small bumps.
    fn shaped_with(&self, x: f32, z: f32, broad: &Broad, land: f32, detail: f32) -> f32 {
        let p = [f64::from(x), f64::from(z)];
        let land = land + detail * 0.3 * broad.biome.relief;
        let land = self.shore_cliffs(p, broad.continents, land);
        if broad.fjord() > 0.0 {
            let fjord = self.fjord_height(p, broad, detail);
            // Fjord water cuts into the land only well inside the fjord, so
            // a passage ends in a short head rather than a long trench.
            let weight = if fjord < land {
                smoothstep(0.8, 0.95, broad.fjord())
            } else {
                broad.fjord()
            };
            land + (fjord - land) * weight
        } else {
            land
        }
    }

    /// The terrain rivers run down: `river_base` without its small bumps,
    /// which would hold puddles.
    fn drained(&self, point: Vec2) -> f32 {
        let broad = self.broad(point.x, point.y);
        self.shaped_with(point.x, point.y, &broad, broad.height, 0.0)
    }

    /// The reaches of river that begin in river tile `tile`.
    pub fn reaches_in(&self, tile: IVec2) -> Vec<Reach> {
        self.rivers.reaches_in(tile, &|p| self.drained(p))
    }

    /// The lakes whose lowest point is in river tile `tile`.
    pub fn lakes_in(&self, tile: IVec2) -> Vec<Arc<Lake>> {
        self.rivers.lakes_in(tile, &|p| self.drained(p))
    }

    /// Works out ahead of time what rivers around `tile` need of it.
    pub(super) fn prepare_rivers(&self, tile: IVec2) {
        self.rivers.prepare(tile, &|p| self.drained(p));
    }

    /// What rivers and lakes do to the ground at `point`.
    pub fn water(&self, point: Vec2) -> WaterSample {
        self.rivers.sample(point, &|p| self.drained(p))
    }

    /// The water features that shape the chunk-sized cell `cell`.
    pub fn water_features(&self, cell: IVec2) -> std::sync::Arc<[Feature]> {
        self.rivers.features(cell, &|p| self.drained(p))
    }

    /// Height of the water's surface at `point`: a river, lake, marsh pool or
    /// canal over it, else the sea (which may lie under the ground).
    pub fn water_surface(&self, point: Vec2) -> f32 {
        self.water_over(point).0
    }

    /// `water_surface`, and the current there in metres per second.
    pub fn water_over(&self, point: Vec2) -> (f32, Vec2) {
        let water = self.water(point);
        match water.water_surface() {
            Some(surface) => (surface.max(WATER_LEVEL), water.current),
            None => {
                let canal = self.roads.canal_water(point, self);
                (canal.unwrap_or(WATER_LEVEL), Vec2::ZERO)
            }
        }
    }

    /// Whether world `point` is within `margin` metres of a river or lake.
    pub fn near_water(&self, point: Vec2, margin: f32) -> bool {
        self.water(point).outside < margin
    }

    /// Natural height at world `x`, `z`: everything but the start area and
    /// site pads.
    pub(super) fn raw(&self, x: f32, z: f32) -> f32 {
        let point = Vec2::new(x, z);
        self.raw_on(point, &self.land(point))
    }

    /// The land at `point` before erosion.
    fn land(&self, point: Vec2) -> Land {
        self.land_with(point, self.water(point))
    }

    /// How much of the land at `point` is farmland, 0 to 1.
    pub(super) fn farmland_at(&self, point: Vec2) -> f32 {
        self.biomes.weights(point.x, point.y)[Biome::FARMLAND]
    }

    /// Each biome's share of the land at `point`, in `Biome::ALL` order.
    pub fn biome_weights(&self, point: Vec2) -> [f32; Biome::ALL.len()] {
        self.biomes.weights(point.x, point.y)
    }

    /// `land` where the water is already known.
    pub(super) fn land_with(&self, point: Vec2, water: WaterSample) -> Land {
        Land {
            broad: self.broad(point.x, point.y),
            water,
        }
    }

    /// `raw` at `point`, whose land is `here`.
    fn raw_on(&self, point: Vec2, here: &Land) -> f32 {
        self.eroded(point, here, |toward, wet| {
            let at = point + toward.as_vec2() * SLOPE_STEP;
            if wet {
                self.land(at).valley(true)
            } else {
                self.broad(at.x, at.y).height
            }
        })
    }

    /// `raw` at `point`, whose land is `here`. `valley` gives `Land::valley`
    /// for the point `SLOPE_STEP` away along a unit step on the XZ plane.
    pub(super) fn eroded(
        &self,
        point: Vec2,
        here: &Land,
        valley: impl Fn(IVec2, bool) -> f32,
    ) -> f32 {
        let Land { broad, water } = here;
        // Valleys and lake basins are cut into the broad shape first, and
        // erosion then works on the result, so its gullies run down valley
        // sides into the water as they would have formed.
        let mut land = water.carved(broad.height);
        // Farmland's hills are kept smooth, so grass covers them.
        let farmland = broad.weights[Biome::FARMLAND];
        let erosion =
            water.erosion() * smoothstep(-0.2, -0.1, broad.continents) * (1.0 - 0.85 * farmland);
        if erosion > 0.0 {
            let wet = water.outside < 60.0;
            let gradient = Vec2::new(
                valley(IVec2::X, wet) - valley(IVec2::NEG_X, wet),
                valley(IVec2::Y, wet) - valley(IVec2::NEG_Y, wet),
            ) / (2.0 * SLOPE_STEP);
            // Ridges between gullies may not rise out of the sea.
            let cut = self.erosion.cut(point, gradient, erosion);
            land +=
                cut * smoothstep(WATER_LEVEL, WATER_LEVEL + 4.0, land).max(f32::from(cut < 0.0));
        }
        water.carved(self.shaped(point.x, point.y, broad, land))
    }

    /// Fjord land: open water crossed by a network of narrow, winding land
    /// passages (two warped noise line sets, so they meet and branch), with
    /// steep rocky peaks rising from the water between them. A passage has
    /// a rolling, bumpy crest and wavy shores, and slopes into the water like
    /// a natural ridge.
    fn fjord_height(&self, p: [f64; 2], broad: &Broad, detail: f32) -> f32 {
        let (hills, weight) = (broad.hills, broad.fjord());
        let noise = |scale: f64, offset: f64| {
            self.fjord_warp
                .get([p[0] / scale + offset, p[1] / scale - offset]) as f32
        };
        // Warp the lines so passages wander and double back.
        let q = [
            p[0] + f64::from(noise(380.0, 0.0)) * 110.0,
            p[1] + f64::from(noise(380.0, 41.3)) * 110.0,
        ];
        let line = |offset: f64| {
            (self
                .channels
                .get([q[0] / 360.0 + offset, q[1] / 360.0 - offset * 0.7]) as f32)
                .abs()
        };
        // Distance from the passage spine in noise units (about 1/250 per
        // metre); the shoreline
        // noise makes the width wander.
        let distance =
            line(0.0).min(line(57.1)) + noise(45.0, 13.7) * 0.015 + noise(120.0, 7.9) * 0.03;
        let crest = WATER_LEVEL + 4.0 + noise(90.0, 23.1) * 2.0 + hills * 2.0 + detail * 0.5;
        // Fine bumps and wobble: stronger on the flanks than on the spine.
        let rough = self.roughness.get(p) as f32;
        let distance = distance + rough * 0.02;
        // Shallows along the passages, deep water between them.
        let floor = WATER_LEVEL - 3.0 - 8.0 * smoothstep(0.1, 0.35, distance);
        // A rounded profile: flat only on the spine.
        let ridge = smoothstep(0.14, 0.0, distance);
        let passage = floor + (crest - floor) * ridge + rough * (1.2 + 1.2 * (1.0 - ridge));
        // Peaks: a wide footprint with sheer sides, ridged and rising toward
        // the middle.
        let footprint = noise(300.0, 91.0);
        // Peaks rise only well inside the fjord, never half-blended into
        // the land at its edge.
        let wall = smoothstep(0.26, 0.34, footprint) * smoothstep(0.7, 0.95, weight);
        // They rise out of the water, not out of dry land, where a sheer
        // rock would stand like a slab: near land they shrink, gated by
        // the smooth broad height so the shrinking follows no bumps.
        let wall = wall * smoothstep(WATER_LEVEL + 10.0, WATER_LEVEL + 1.0, broad.height);
        let core = smoothstep(0.3, 0.6, footprint);
        // Even a small peak domes up from its walls and carries ridges, so
        // none is a flat-topped slab.
        let dome = smoothstep(0.28, 0.42, footprint);
        let ridges = (self.mountains.get([p[0] * 3.0, p[1] * 3.0]) as f32 * 0.5 + 0.5).powi(2);
        let peak = floor
            + wall * (9.0 + dome * 12.0 + ridges * 8.0 + core * core * (18.0 + ridges * 40.0))
            + rough * 2.0 * wall;
        smooth_max(passage, peak, 2.0)
    }

    /// Cliffs on some sea coasts: where the cliff mask is on, land just
    /// above the water is lifted by the cliff height over a narrow band, so
    /// the shore becomes a wall that drops into the water. The band follows
    /// a wobbling line, so the cliff edge is ragged, and it is broken by
    /// coves that ramp down to the water. Only where the continent
    /// layer is low (open sea): inland lakes would become walled pits.
    fn shore_cliffs(&self, p: [f64; 2], continents: f32, land: f32) -> f32 {
        let sea = smoothstep(-0.05, -0.13, continents);
        let mask = sea
            * smoothstep(
                0.05,
                0.25,
                self.cliffs.get([p[0] / 1400.0, p[1] / 1400.0]) as f32,
            );
        if mask <= 0.0 {
            return land;
        }
        // Coves: the cliff tapers away over tens of metres along the shore,
        // so every walled stretch of coast has a ramp out of the water.
        let cove = self.cliffs.get([p[0] / 90.0 - 41.0, p[1] / 90.0 + 23.0]) as f32;
        let mask = mask * smoothstep(-0.65, -0.15, cove);
        if mask <= 0.0 {
            return land;
        }
        let tall = self.cliffs.get([p[0] / 300.0 + 17.0, p[1] / 300.0 - 17.0]) as f32 * 0.5 + 0.5;
        let lift = mask * (6.0 + tall * 16.0);
        let wobble = self.roughness.get([p[0] / 3.0, p[1] / 3.0]) as f32 * 0.4;
        let above = land - WATER_LEVEL + wobble;
        land + lift * smoothstep(-0.3, 0.8, above)
    }

    /// Terrain height at world `x`, `z`.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let point = Vec2::new(x, z);
        let here = self.land(point);
        let raw = self.raw_on(point, &here);
        self.finish(point, raw, &here.water, &self.built(point))
    }

    /// The land a climb to a station is laid on.
    pub(super) fn natural(&self, x: f32, z: f32) -> f32 {
        let point = Vec2::new(x, z);
        let station = self.station_in_cell(SummitMap::cell_of(point));
        levelled(station.as_ref(), point, self.raw(x, z))
    }

    /// `raw` with the start area, and the roads and pads in `built`, shaped
    /// in. `water` is the water at `point`.
    pub(super) fn finish(&self, point: Vec2, raw: f32, water: &WaterSample, built: &Built) -> f32 {
        let distance = point.length();
        let blend = smoothstep(START_FLAT_RADIUS, START_FLAT_RADIUS + START_BLEND, distance);
        let start = self.start_height();
        let natural = start + (raw - start) * blend;
        let mut height = levelled(built.station.as_ref(), point, natural);
        let rock = || {
            let p = [f64::from(point.x), f64::from(point.y)];
            self.detail.get([p[0] / 7.0, p[1] / 7.0]) as f32
                + 0.5 * self.detail.get([p[0] / 2.5, p[1] / 2.5]) as f32
        };
        // Roads go over it: they meet the rails at their height.
        if let Some(rails) = &built.rails {
            height = rails.shape(point, height, rock(), water.outside);
        }
        if let Some(road) = &built.road {
            height = road.shape(height, rock(), water.outside);
            if let Some(canal) = &road.canal {
                height = canal.shape(height);
            }
            if let Some(lay_by) = &road.lay_by {
                height = lay_by.shape(height);
            }
        }
        if let Some(town) = &built.town {
            return town.shape(point, height);
        }
        match &built.site {
            Some(site) => {
                let distance = site.center.distance(point);
                let blend = smoothstep(site.radius(), site.radius() + PAD_BLEND, distance);
                site.ground + (height - site.ground) * blend
            }
            None => height,
        }
    }

    /// The nearest road to world `point` within its reach, if any.
    pub fn road(&self, point: Vec2) -> Option<RoadSample> {
        self.roads.sample(point, self)
    }

    /// Whether props must keep off world `point` for a road, a railway or a portal.
    pub fn on_road(&self, point: Vec2) -> bool {
        self.road(point).is_some_and(|road| road.clear())
            || (self.railways.bed(point, self)).is_some_and(|rails| rails.clear(point))
            || self.bore(point).is_some_and(|bore| bore.at_portal())
    }

    /// The nearest tunnel to `point`, if one is near.
    pub fn bore(&self, point: Vec2) -> Option<Bore> {
        (self.roads.bore(point, self)).or_else(|| self.railways.bore(point, self))
    }

    /// Whether a tunnel is under or near the 64 m cell `cell`.
    pub(super) fn bored(&self, cell: IVec2) -> bool {
        self.roads.bored(cell, self)
            || (self.railways.on(cell, self)).is_some_and(|rails| rails.bored())
    }

    /// The ground under something at `at`: the road where that is in a
    /// tunnel, else the land.
    pub fn floor(&self, at: Vec3) -> f32 {
        match self.bore(at.xz()) {
            Some(bore) if bore.holds(at.y) => bore.height,
            _ => self.height(at.x, at.z),
        }
    }

    /// Every stage of the height at world `x`, `z`, for the map export.
    pub fn stages(&self, x: f32, z: f32) -> Stages {
        let point = Vec2::new(x, z);
        let here = self.land(point);
        let raw = self.raw_on(point, &here);
        let Land { broad, water } = here;
        let carved = water.carved(broad.height);
        let unseen = water.carved(self.shaped(x, z, &broad, carved));
        Stages {
            broad: broad.height,
            continents: broad.continents,
            fjord: broad.fjord(),
            carved,
            erosion: raw - unseen,
            height: self.finish(point, raw, &water, &self.built(point)),
            water,
        }
    }

    /// Surface normal at world `x`, `z`, from central differences over `step`
    /// metres.
    pub fn normal(&self, x: f32, z: f32, step: f32) -> Vec3 {
        let dx = self.height(x + step, z) - self.height(x - step, z);
        let dz = self.height(x, z + step) - self.height(x, z - step);
        Vec3::new(-dx, 2.0 * step, -dz).normalize()
    }

    /// Whether trees grow at a point: grassland, not steep, above the beach.
    pub fn is_grassland(&self, height: f32, normal: Vec3) -> bool {
        normal.y > 0.88 && in_tree_band(height)
    }
}

/// Whether trees can grow at `height`: above the beach, below the snow.
pub(super) fn in_tree_band(height: f32) -> bool {
    height > WATER_LEVEL + 3.0 && height < SNOW_LINE - 12.0
}

/// `height` at `point` with the pad of `station` levelled in.
fn levelled(station: Option<&Site>, point: Vec2, height: f32) -> f32 {
    station.map_or(height, |station| summits::level(station, point, height))
}

/// A step at the coast: land stands clearly above the sea and the sea
/// floor drops away, so lowlands are not a scatter of ponds at sea level.
fn shelf(continents: f32) -> f32 {
    ((continents + 0.12) / 0.05).tanh() * 11.0
}

/// The broad layers at one point, as `TerrainHeight::broad` gives them.
struct Broad {
    height: f32,
    continents: f32,
    hills: f32,
    biome: BiomeParams,
    /// Each biome's share, in `Biome::ALL` order.
    weights: [f32; Biome::ALL.len()],
}

impl Broad {
    fn fjord(&self) -> f32 {
        self.weights[Biome::FJORD]
    }
}

/// The land at one point before erosion.
pub(super) struct Land {
    broad: Broad,
    pub water: WaterSample,
}

impl Land {
    /// The broad height, with the water's valley carved in if `wet`.
    pub fn valley(&self, wet: bool) -> f32 {
        if wet {
            self.water.carved(self.broad.height)
        } else {
            self.broad.height
        }
    }

    /// How much of the land here is farmland, 0 to 1.
    pub fn farmland(&self) -> f32 {
        self.broad.weights[Biome::FARMLAND]
    }

    /// The blended biome here.
    pub fn biome(&self) -> &BiomeParams {
        &self.broad.biome
    }
}

/// What is built at one point.
pub(super) struct Built {
    /// The nearest road, if one reaches here.
    pub road: Option<RoadSample>,
    /// The railway, if one reaches here.
    pub rails: Option<Bed>,
    /// The forecast station of this point's cell, however far.
    pub station: Option<Site>,
    /// The site whose pad or blend reaches here.
    pub site: Option<Site>,
    /// The same site's streets and ground, if it is a town.
    pub town: Option<Arc<Town>>,
}

/// The stages of the height at one point (`TerrainHeight::stages`).
pub struct Stages {
    /// Continents, hills, and mountains alone.
    pub broad: f32,
    /// The continent layer: below about -0.1 is open sea.
    pub continents: f32,
    /// Weight of the fjord biome, 0 to 1.
    pub fjord: f32,
    /// `broad` with valleys, lake basins, and levees carved in.
    pub carved: f32,
    /// What erosion added (negative where it cut).
    pub erosion: f32,
    /// The final height, as chunks are built from.
    pub height: f32,
    pub water: WaterSample,
}

/// The larger of `a` and `b`, rounded over a band `k` wide so the two
/// surfaces meet without a crease.
fn smooth_max(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
    b + (a - b) * h + k * h * (1.0 - h)
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
