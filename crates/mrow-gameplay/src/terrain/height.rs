//! The terrain height field: seeded noise layers shaped by the biome, the
//! erosion filter, rivers and lakes, fjord passages, shore cliffs, the
//! flattened start area and site pads, and the ground colour at a point. Pure functions of the seed, so chunks
//! generated in any order meet without seams.

use std::sync::OnceLock;

use bevy::prelude::*;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin, RidgedMulti};

use super::{
    biome::{Biome, BiomeMap, BiomeParams, blend},
    erosion::Erosion,
    ground::LAYER_COLORS,
    rivers::{Feature, RiverMap, WaterSample},
    roads::{RoadMap, RoadSample},
    sites::{PAD_BLEND, Site, SiteMap},
    summits::{self, SummitMap},
};

/// Height of the sea surface, in metres.
pub const WATER_LEVEL: f32 = -6.0;
/// Radius around the world origin that is kept flat for the start.
const START_FLAT_RADIUS: f32 = 30.0;
/// Width of the blend from the flat start area into the noise terrain.
const START_BLEND: f32 = 50.0;
pub const SNOW_LINE: f32 = 70.0;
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
    pub sites: SiteMap,
    pub summits: SummitMap,
    pub roads: RoadMap,
    pub rivers: RiverMap,
    /// Height of the flat start area (`start_height()`).
    start_height: OnceLock<f32>,
}

impl TerrainHeight {
    pub fn new(seed: u32) -> Self {
        Self {
            hills: Fbm::<Perlin>::new(seed.wrapping_add(1))
                .set_octaves(4)
                .set_frequency(1.0 / 210.0)
                .set_persistence(0.45),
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
            sites: SiteMap::new(seed),
            summits: SummitMap::new(seed),
            roads: RoadMap::default(),
            rivers: RiverMap::new(seed),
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
        let mountains = self.ranges(p);
        let relief = blend(weights).relief;
        Broad {
            height: continents * 38.0
                + shelf(continents)
                + hills * HILLS * relief
                + mask * mountains,
            continents,
            hills,
            relief,
            fjord: weights[Biome::FJORD],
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
        main.powi(2) * 58.0 + main * spurs.powi(3) * 34.0
    }

    /// The terrain rivers are traced on: everything but erosion (which
    /// fades out along water) and the water itself.
    pub(super) fn river_base(&self, point: Vec2) -> f32 {
        let broad = self.broad(point.x, point.y);
        self.shaped(point.x, point.y, &broad, broad.height)
    }

    /// `land` (the broad height, eroded or not) with detail, shore cliffs,
    /// and fjords added.
    fn shaped(&self, x: f32, z: f32, broad: &Broad, land: f32) -> f32 {
        let p = [f64::from(x), f64::from(z)];
        let detail = self.detail.get([p[0] / 22.0, p[1] / 22.0]) as f32;
        let land = land + detail * 0.5 * broad.relief;
        let land = self.shore_cliffs(p, broad.continents, land);
        if broad.fjord > 0.0 {
            let fjord = self.fjord_height(p, broad, detail);
            // Fjord water cuts into the land only well inside the fjord, so
            // a passage ends in a short head rather than a long trench.
            let weight = if fjord < land {
                smoothstep(0.8, 0.95, broad.fjord)
            } else {
                broad.fjord
            };
            land + (fjord - land) * weight
        } else {
            land
        }
    }

    /// The rivers that spring in river tile `tile`.
    pub fn rivers_in(&self, tile: IVec2) -> std::sync::Arc<Vec<super::RiverPath>> {
        self.rivers.rivers_in(tile, &|p| self.river_base(p))
    }

    /// What rivers and lakes do to the ground at `point`.
    pub fn water(&self, point: Vec2) -> WaterSample {
        self.rivers.sample(point, &|p| self.river_base(p))
    }

    /// The water features that shape the chunk-sized cell `cell`.
    pub fn water_features(&self, cell: IVec2) -> std::sync::Arc<[Feature]> {
        self.rivers.features(cell, &|p| self.river_base(p))
    }

    /// Whether world `point` is within `margin` metres of a river or lake.
    pub fn near_water(&self, point: Vec2, margin: f32) -> bool {
        self.water(point).outside < margin
    }

    /// Natural height at world `x`, `z`: everything but the start area and
    /// site pads.
    pub(super) fn raw(&self, x: f32, z: f32) -> f32 {
        let point = Vec2::new(x, z);
        let broad = self.broad(x, z);
        let water = self.water(point);
        // Valleys and lake basins are cut into the broad shape first, and
        // erosion then works on the result, so its gullies run down valley
        // sides into the water as they would have formed.
        let mut land = water.carved(broad.height);
        let erosion = water.erosion() * smoothstep(-0.2, -0.1, broad.continents);
        if erosion > 0.0 {
            const STEP: f32 = 3.0;
            let valley = |dx: f32, dz: f32| {
                let at = Vec2::new(x + dx, z + dz);
                let broad = self.broad(at.x, at.y).height;
                if water.outside < 60.0 {
                    self.water(at).carved(broad)
                } else {
                    broad
                }
            };
            let gradient = Vec2::new(
                valley(STEP, 0.0) - valley(-STEP, 0.0),
                valley(0.0, STEP) - valley(0.0, -STEP),
            ) / (2.0 * STEP);
            // Ridges between gullies may not rise out of the sea.
            let cut = self.erosion.cut(point, gradient, erosion);
            land +=
                cut * smoothstep(WATER_LEVEL, WATER_LEVEL + 4.0, land).max(f32::from(cut < 0.0));
        }
        water.carved(self.shaped(x, z, &broad, land))
    }

    /// Fjord land: open water crossed by a network of narrow, winding land
    /// passages (two warped noise line sets, so they meet and branch), with
    /// steep rocky peaks rising from the water between them. A passage has
    /// a rolling, bumpy crest and wavy shores, and slopes into the water like
    /// a natural ridge.
    fn fjord_height(&self, p: [f64; 2], broad: &Broad, detail: f32) -> f32 {
        let (hills, weight) = (broad.hills, broad.fjord);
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

    /// The site whose pad or blend reaches world `point`, if any.
    pub fn site_near(&self, point: Vec2) -> Option<Site> {
        self.sites
            .near(point, |x, z| self.raw(x, z), |p, m| self.near_water(p, m))
    }

    /// The site or forecast station whose pad or blend reaches `point`.
    pub fn place_at(&self, point: Vec2) -> Option<Site> {
        let station = self.station_in_cell(SummitMap::cell_of(point));
        station
            .filter(|station| station.center.distance(point) < station.radius() + PAD_BLEND)
            .or_else(|| self.site_near(point))
    }

    /// Whether world `point` is on a site's pad, `margin` metres included,
    /// where buildings may stand.
    pub fn on_site(&self, point: Vec2, margin: f32) -> bool {
        [
            self.site_near(point),
            self.station_in_cell(SummitMap::cell_of(point)),
        ]
        .into_iter()
        .flatten()
        .any(|site| point.distance(site.center) < site.radius() + margin)
    }

    /// The forecast station in a cell (`SummitMap::cell_of`), if a peak
    /// there has one.
    pub fn station_in_cell(&self, cell: IVec2) -> Option<Site> {
        self.summits.in_cell(
            cell,
            |p| self.broad(p.x, p.y).height,
            |p| self.raw(p.x, p.y),
        )
    }

    /// The site in a region (`SiteMap::region_of`), if one stands there.
    pub fn site_in_region(&self, region: IVec2) -> Option<Site> {
        self.sites
            .in_region(region, |x, z| self.raw(x, z), |p, m| self.near_water(p, m))
    }

    /// Terrain height at world `x`, `z`.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.finish(x, z, self.raw(x, z))
    }

    /// `height` at `point` with the pad of a forecast station near it.
    fn levelled(&self, point: Vec2, height: f32) -> f32 {
        match self.station_in_cell(SummitMap::cell_of(point)) {
            Some(station) => summits::level(&station, point, height),
            None => height,
        }
    }

    /// The land a climb to a station is laid on.
    pub(super) fn natural(&self, x: f32, z: f32) -> f32 {
        self.levelled(Vec2::new(x, z), self.raw(x, z))
    }

    /// `raw` with the start area, roads, and site pads shaped in.
    fn finish(&self, x: f32, z: f32, raw: f32) -> f32 {
        let point = Vec2::new(x, z);
        let distance = point.length();
        let blend = smoothstep(START_FLAT_RADIUS, START_FLAT_RADIUS + START_BLEND, distance);
        let start = self.start_height();
        let mut height = self.levelled(point, start + (raw - start) * blend);
        if let Some(road) = self.road(point) {
            let rock = self.detail.get([f64::from(x) / 7.0, f64::from(z) / 7.0]) as f32
                + 0.5 * self.detail.get([f64::from(x) / 2.5, f64::from(z) / 2.5]) as f32;
            height = road.shape(height, rock, self.water(point).outside);
        }
        match self.site_near(Vec2::new(x, z)) {
            Some(site) => {
                let distance = site.center.distance(Vec2::new(x, z));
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

    /// Whether props must keep off world `point` for a road.
    pub fn on_road(&self, point: Vec2) -> bool {
        self.road(point).is_some_and(|road| road.clear())
    }

    /// Every stage of the height at world `x`, `z`, for the map export.
    pub fn stages(&self, x: f32, z: f32) -> Stages {
        let broad = self.broad(x, z);
        let water = self.water(Vec2::new(x, z));
        let carved = water.carved(broad.height);
        let unseen = water.carved(self.shaped(x, z, &broad, carved));
        let raw = self.raw(x, z);
        Stages {
            broad: broad.height,
            continents: broad.continents,
            fjord: broad.fjord,
            carved,
            erosion: raw - unseen,
            height: self.finish(x, z, raw),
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

    /// How thick wild flowers grow at `x`, `z` on grassy ground, 0 to 1:
    /// in a strip along road verges, and in patches over open meadows that
    /// thin out in forest shade (`moisture` is the biome's).
    pub fn flowers(&self, x: f32, z: f32, moisture: f32) -> f32 {
        let patches =
            self.tint
                .get([f64::from(x) / 23.0 + 311.0, f64::from(z) / 23.0 - 97.0]) as f32;
        let meadow = smoothstep(0.15, 0.55, patches) * (1.0 - smoothstep(0.55, 0.85, moisture));
        let verge = self.road(Vec2::new(x, z)).map_or(0.0, |road| {
            let edge = super::ROAD_HALF_WIDTH + 1.5;
            smoothstep(edge, edge + 1.0, road.distance)
                * (1.0 - smoothstep(edge + 5.0, edge + 9.0, road.distance))
                * (0.55 + 0.45 * smoothstep(-0.4, 0.2, patches))
        });
        meadow.max(verge)
    }

    /// What the ground is made of at a point at `height` with surface
    /// `normal`, in the blended `biome` there.
    pub fn ground(&self, x: f32, z: f32, height: f32, normal: Vec3, biome: &BiomeParams) -> Ground {
        let tint = self.tint.get([f64::from(x) / 40.0, f64::from(z) / 40.0]) as f32 * 0.5 + 0.5;
        // Each rule takes its share from everything below it.
        let mut weights = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut cover = |kind: usize, amount: f32| {
            for weight in &mut weights {
                *weight *= 1.0 - amount;
            }
            weights[kind] += amount;
        };
        // Bare soil on moderate slopes and in dry patches.
        let worn = 1.0 - smoothstep(0.86, 0.95, normal.y);
        let dry_patch = smoothstep(0.42, 0.2, tint) * (1.0 - biome.moisture);
        cover(DIRT, (worn * 0.85 + dry_patch).min(1.0));
        // Gravel along river beds and lake shores.
        cover(SAND, self.water(Vec2::new(x, z)).gravel() * 0.85);
        // Streets, forecourts, and ploughed fields.
        let point = Vec2::new(x, z);
        if let Some(site) = self.site_near(point) {
            cover(DIRT, site.cover(point));
        }
        let mut cleared = 0.0;
        if let Some(road) = self.road(point) {
            let noise = |scale: f64| {
                self.detail
                    .get([point.x as f64 / scale, point.y as f64 / scale]) as f32
            };
            let (patch, speck) = (noise(9.0), noise(3.1));
            let road = road.frayed(patch + speck * 0.5);
            // Snow lies in patches on a track, least in the ruts.
            let drift = (0.3 + patch * 0.5).clamp(0.0, 0.7) * (1.0 - 0.7 * road.rut());
            cleared = road.surface() * (1.0 - road.track * drift);
            cover(DIRT, road.shoulder() * (0.9 - 0.25 * road.track));
            cover(ASPHALT, road.surface() * (1.0 - road.track));
            // Stones all over a track, pale packed earth where wheels run,
            // and grass left between and beside them.
            let track = road.surface() * road.track;
            let tufts = smoothstep(-0.1, 0.5, speck + patch * 0.6);
            cover(GRASS, track * tufts * (1.0 - road.rut()) * 0.55);
            cover(SAND, track * (0.2 + 0.28 * road.rut()));
            cover(ASPHALT, track * (0.24 + 0.16 * speck).clamp(0.0, 1.0));
        }
        cover(
            SAND,
            1.0 - smoothstep(WATER_LEVEL + 1.0, WATER_LEVEL + 3.0, height),
        );
        cover(ROCK, 1.0 - smoothstep(0.72, 0.85, normal.y));
        // Roads are kept clear of it.
        let snowy = smoothstep(SNOW_LINE - 8.0, SNOW_LINE + 8.0, height + tint * 10.0)
            * smoothstep(0.6, 0.75, normal.y)
            * (1.0 - 0.94 * cleared);
        cover(SNOW, snowy);

        // The grass texture tinted toward the biome's grass colour, a little
        // darker than the blades' average, as soil between blades is: gaps
        // in the grass then read as depth, not holes.
        let grass = biome.ground_dry.lerp(biome.ground_lush, tint) * 0.85;
        let reference = Vec3::from(LAYER_COLORS[GRASS]);
        let tint = (srgb_to_linear(grass) / srgb_to_linear(reference))
            .clamp(Vec3::splat(0.25), Vec3::splat(1.5));
        Ground { weights, tint }
    }

    /// Whether trees grow at a point: grassland, not steep, above the beach.
    pub fn is_grassland(&self, height: f32, normal: Vec3) -> bool {
        normal.y > 0.88 && height > WATER_LEVEL + 3.0 && height < SNOW_LINE - 12.0
    }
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
    relief: f32,
    fjord: f32,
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

/// The ground kinds, in texture-layer order.
pub const GRASS: usize = 0;
pub const DIRT: usize = 1;
pub const ROCK: usize = 2;
pub const SAND: usize = 3;
pub const SNOW: usize = 4;
pub const ASPHALT: usize = 5;

/// What the ground is made of at one point.
pub struct Ground {
    /// Share of each kind, summing to 1.
    pub weights: [f32; 6],
    /// Linear colour multiplier for the grass kind.
    pub tint: Vec3,
}

fn srgb_to_linear(color: Vec3) -> Vec3 {
    let channel = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(channel(color.x), channel(color.y), channel(color.z))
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
