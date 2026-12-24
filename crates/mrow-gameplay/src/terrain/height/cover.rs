//! What covers the ground at a point: how much of each ground kind, the
//! grass tint, and wild flowers.

use bevy::prelude::*;
use noise::NoiseFn;

use super::{Built, Land, PAD_BLEND, SNOW_LINE, TerrainHeight, WATER_LEVEL, smoothstep};
use crate::terrain::{
    ROAD_HALF_WIDTH, farmland::Field, ground::LAYER_COLORS, rivers::WaterSample, roads::RoadSample,
};

/// The ground kinds, in texture-layer order.
pub const GRASS: usize = 0;
pub const DIRT: usize = 1;
pub const ROCK: usize = 2;
pub const SAND: usize = 3;
pub const SNOW: usize = 4;
pub const ASPHALT: usize = 5;
/// The ploughed soil of fields, under their crops.
pub const SOIL: usize = 6;
/// Soft, wet earth: drawn as darkened, glossy dirt (`ground.wesl`).
pub const MUD: usize = 7;
/// How many ground kinds there are.
pub const KINDS: usize = 8;

/// Metres from the water its shore reaches.
const SHORE: f32 = 18.0;

/// The line the start camp (`worlds/start.glb`) lies along, from its gateway
/// to its shed, and how far to either side its ground is trodden bare.
const CAMP: [Vec2; 2] = [Vec2::new(1.0, -14.0), Vec2::new(1.5, 9.0)];
const CAMP_WIDTH: f32 = 10.5;

/// How a town paves the asphalt kind at a point (`ground.wesl` draws it).
#[derive(Clone, Copy, Debug)]
pub struct Paving {
    /// How much the street here is the town's rather than a road between
    /// places running into it, 0 to 1.
    pub town: f32,
    /// How far toward its street's cobbles rather than smooth asphalt, 0
    /// to 1, changing linearly over a metre at the asphalt's edge.
    pub cobbles: f32,
    /// How much it is pavement or square, laid with slabs, rather than
    /// street, 0 to 1: one half at the kerb, changing by one half a metre
    /// across it, so it interpolates exactly and the kerb runs straight.
    pub pavement: f32,
}

/// What a stretch of shore is like: all 0 away from water.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shore {
    /// How stony it is, 0 to 1: rushing water washes the soil off.
    pub stony: f32,
    /// How thick tall grass and scrub grow on it, 0 to 1.
    pub overgrown: f32,
}

/// What the ground is made of at one point.
pub struct Ground {
    /// Share of each kind, summing to 1.
    pub weights: [f32; KINDS],
    /// Linear colour multiplier for the grass kind.
    pub tint: Vec3,
    /// The field whose soil this is, or the nearest one, in farmland.
    pub field: Option<Field>,
    /// How a town paves the asphalt kind here, if one does.
    pub paving: Option<Paving>,
    /// How thick tall shore grass stands here, 0 to 1.
    pub sedge: f32,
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

impl TerrainHeight {
    /// How thick wild flowers grow at `x`, `z` on grassy ground, 0 to 1:
    /// in a strip along road verges, and in patches over open meadows that
    /// thin out in forest shade (`moisture` is the biome's). `road` is the
    /// nearest one.
    pub fn flowers(&self, x: f32, z: f32, moisture: f32, road: Option<&RoadSample>) -> f32 {
        let patches =
            self.tint
                .get([f64::from(x) / 23.0 + 311.0, f64::from(z) / 23.0 - 97.0]) as f32;
        let meadow = smoothstep(0.15, 0.55, patches) * (1.0 - smoothstep(0.55, 0.85, moisture));
        let verge = road.map_or(0.0, |road| {
            let edge = ROAD_HALF_WIDTH + 1.5;
            smoothstep(edge, edge + 1.0, road.distance)
                * (1.0 - smoothstep(edge + 5.0, edge + 9.0, road.distance))
                * (0.55 + 0.45 * smoothstep(-0.4, 0.2, patches))
        });
        meadow.max(verge)
    }

    /// What the shore at `point`, with `water` near it, is like. It changes
    /// every few dozen metres.
    pub fn shore(&self, point: Vec2, water: &WaterSample) -> Shore {
        if water.outside > SHORE {
            return Shore::default();
        }
        let noise = |size: f64, offset: f64| {
            let p = [f64::from(point.x) / size, f64::from(point.y) / size];
            self.detail.get([p[0] + offset, p[1] - offset]) as f32
        };
        let rush = water.white + 0.2 * smoothstep(1.4, 3.0, water.current.length());
        let stony = smoothstep(0.12, 0.42, noise(37.0, 211.0) + rush);
        let overgrown = {
            // Nearly all around a lake, in patches along a river.
            let least = -0.2 - 0.35 * smoothstep(SHORE + 4.0, SHORE - 4.0, water.lake);
            smoothstep(least, least + 0.35, noise(29.0, -83.0)) * (1.0 - 0.8 * stony)
        };
        Shore { stony, overgrown }
    }

    /// How far the ground at `point` is trodden to bare earth by the start
    /// camp, 0 to 1, with a ragged edge.
    fn camp_ground(&self, point: Vec2) -> f32 {
        if point.length() > 40.0 || !self.camp_stands() {
            return 0.0;
        }
        let [from, to] = CAMP;
        let along = ((point - from).dot(to - from) / from.distance_squared(to)).clamp(0.0, 1.0);
        let noise = |size: f64| {
            let p = [f64::from(point.x) / size, f64::from(point.y) / size];
            self.detail.get([p[0] + 5.0, p[1] - 23.0]) as f32
        };
        let distance = point.distance(from.lerp(to, along)) + 2.5 * noise(7.0) + noise(2.7);
        smoothstep(CAMP_WIDTH + 2.0, CAMP_WIDTH - 2.0, distance)
    }

    /// What the ground is made of at a world point: each kind's share, in
    /// ground-kind order. Samples everything afresh, so it is slow.
    pub fn ground_kinds(&self, point: Vec2) -> [f32; KINDS] {
        let (land, built) = (self.land(point), self.built(point));
        let raw = self.raw_on(point, &land);
        let height = self.finish(point, raw, &land.water, &built);
        let normal = self.normal(point.x, point.y, 1.0);
        self.ground(point, height, normal, &land, &built).weights
    }

    /// The field at a world point, as `field` gives it.
    pub fn field_at(&self, point: Vec2) -> Option<Field> {
        self.field(point, &self.land(point), &self.built(point))
    }

    /// The field at `point` in farmland, with its `cover` thinned out where
    /// a road, water, or a place is near.
    pub(in crate::terrain) fn field(
        &self,
        point: Vec2,
        land: &Land,
        built: &Built,
    ) -> Option<Field> {
        let farmland = land.farmland();
        if farmland <= 0.0 {
            return None;
        }
        let mut field = self.farmland.field(point);
        field.cover *= smoothstep(0.55, 0.7, farmland) * smoothstep(6.0, 9.0, land.water.outside);
        if let Some(road) = &built.road {
            // A verge wide enough for trees or a canal, but next to none
            // beside a track.
            let verge = 16.0 - 11.0 * road.track;
            field.cover *= smoothstep(verge, verge + 1.5, road.distance);
        }
        if let Some(rails) = &built.rails {
            let track = rails
                .track
                .map_or(1.0, |track| smoothstep(10.0, 12.0, track.distance));
            field.cover *= track * (1.0 - rails.paved(point));
        }
        if let Some(site) = &built.site {
            let edge = site.radius() + PAD_BLEND;
            field.cover *= smoothstep(edge - 8.0, edge, site.center.distance(point));
        }
        Some(field)
    }

    /// What the ground is made of at a point at `height` with surface
    /// `normal`, on `land` with `built` on it.
    pub(in crate::terrain) fn ground(
        &self,
        point: Vec2,
        height: f32,
        normal: Vec3,
        land: &Land,
        built: &Built,
    ) -> Ground {
        let biome = land.biome();
        let p = [f64::from(point.x), f64::from(point.y)];
        let tint = self.tint.get([p[0] / 40.0, p[1] / 40.0]) as f32 * 0.5 + 0.5;
        // Each rule takes its share from everything below it.
        let mut weights = [0.0; KINDS];
        weights[GRASS] = 1.0;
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
        let field = self.field(point, land, built);
        if let Some(field) = &field {
            cover(SOIL, field.cover * smoothstep(0.9, 0.96, normal.y));
        }
        // Mud in flat hollows of damp land and on the soft ground just
        // back from the water's edge, as much as the biome's share. It never
        // lies on a field's soil, which shares its slot in the mesh.
        let flat = smoothstep(0.9, 0.97, normal.y);
        let hollows = smoothstep(
            0.05,
            0.4,
            self.detail.get([p[0] / 31.0 + 57.0, p[1] / 31.0 - 113.0]) as f32,
        );
        let outside = land.water.outside;
        let soft = smoothstep(0.5, 3.0, outside) * smoothstep(14.0, 5.0, outside) * biome.mud;
        let unfarmed = field.as_ref().map_or(1.0, |field| 1.0 - field.cover);
        // In and around a marsh, mud up to just above the water, and grass
        // on the mounds that stand out of it.
        let marsh = if land.water.marsh {
            smoothstep(12.0, 3.0, land.water.outside)
                * smoothstep(land.water.surface + 0.5, land.water.surface + 0.1, height)
        } else {
            0.0
        };
        cover(
            MUD,
            ((biome.mud * hollows).max(soft) * flat * unfarmed)
                .max(marsh)
                .min(0.9),
        );
        // Along rivers and lakes grass grows down to a ragged strand of mud,
        // or of stones and gravel where the shore is stony; the bed is the
        // same, less muddy.
        let shore = self.shore(point, &land.water);
        let mut sedge = 0.0;
        if outside < SHORE && !land.water.marsh {
            let ragged = self.detail.get([p[0] / 6.0 + 19.0, p[1] / 6.0 + 7.0]) as f32;
            let lush = smoothstep(SHORE, 6.0, outside) * unfarmed;
            cover(
                GRASS,
                lush * (0.9 - 0.5 * shore.stony) * smoothstep(0.7, 0.85, normal.y),
            );
            let wide = 1.3 + 1.6 * ragged + 1.6 * shore.stony;
            let strand = smoothstep(wide + 0.9, wide - 0.9, outside);
            let wet = smoothstep(-1.0, 0.3, outside);
            cover(MUD, strand * (1.0 - shore.stony) * wet * 0.9);
            cover(DIRT, strand * (1.0 - shore.stony) * (1.0 - wet) * 0.8);
            cover(
                ROCK,
                strand * shore.stony * (0.6 + 0.5 * ragged).clamp(0.2, 0.9),
            );
            cover(SAND, strand * shore.stony * 0.3);
            // How far from the water the tall grass reaches.
            let reach = 9.0 + 5.0 * smoothstep(SHORE + 4.0, SHORE - 4.0, land.water.lake);
            sedge = shore.overgrown
                * smoothstep(-0.6, 0.3, outside)
                * smoothstep(reach + 5.0 * ragged, 3.0, outside)
                * unfarmed;
        }
        cover(DIRT, self.camp_ground(point) * (0.92 + 0.08 * tint));
        // Farmyards and ploughed fields.
        if let Some(site) = &built.site {
            cover(DIRT, site.cover(point));
        }
        let mut cleared = 0.0;
        if let Some(rails) = &built.rails {
            let patch = self.detail.get([p[0] / 5.0, p[1] / 5.0]) as f32;
            let stony = rails.stony(point);
            cover(DIRT, stony * (0.75 + 0.25 * patch));
            cover(ASPHALT, stony * (0.4 + 0.3 * patch));
            cleared = rails.paved(point);
        }
        // How much a road between places covers the ground here.
        let mut road_edge = 0.0;
        if let Some(road) = built.road {
            let noise = |scale: f64| self.detail.get([p[0] / scale, p[1] / scale]) as f32;
            let (patch, speck) = (noise(9.0), noise(3.1));
            let road = road.frayed(patch + speck * 0.5);
            // Snow lies in patches on a track, least in the ruts.
            let drift = (0.3 + patch * 0.5).clamp(0.0, 0.7) * (1.0 - 0.7 * road.rut());
            cleared = (road.surface() * (1.0 - road.track * drift)).max(cleared);
            road_edge = road.surface_edge() * (1.0 - road.track);
            cover(DIRT, road.shoulder() * (0.9 - 0.25 * road.track));
            cover(ASPHALT, road.surface() * (1.0 - road.track));
            // Stones all over a track, pale packed earth where wheels run,
            // and grass left between and beside them.
            let track = road.surface() * road.track;
            let tufts = smoothstep(-0.1, 0.5, speck + patch * 0.6);
            cover(GRASS, track * tufts * (1.0 - road.rut()) * 0.55);
            cover(SAND, track * (0.2 + 0.28 * road.rut()));
            cover(ASPHALT, track * (0.24 + 0.16 * speck).clamp(0.0, 1.0));
            if let Some(lay_by) = &road.lay_by {
                cover(DIRT, lay_by.trodden() * (0.8 + 0.2 * patch));
                let paving = lay_by.paving();
                cover(ASPHALT, paving);
                cleared = paving.max(cleared);
            }
        }
        if let Some(site) = &built.site {
            let paving = site.paving(point);
            cover(ASPHALT, paving);
            cleared = paving.max(cleared);
        }
        // A town's streets and paving, over the end of any road into it.
        let mut paving = None;
        if let Some(town) = &built.town {
            // Kept lawns have no bare patches, and stop at a road or rails.
            cover(GRASS, town.mown(point) * 0.95 * (1.0 - cleared));
            let town = town.cover(point);
            let paved = town.pavement.max(town.street);
            cover(ASPHALT, paved);
            // Paving all over the town, even unpaved ground, so the shader
            // knows it is in town on both sides of each edge.
            if paved > 0.0 || field.is_none() {
                // A road coming in keeps its own asphalt and has no
                // pavement across it; it gives way to the street it joins.
                let road = road_edge * (1.0 - town.street);
                paving = Some(Paving {
                    town: 1.0 - road,
                    cobbles: town.cobbles,
                    pavement: (0.5 + town.off / 2.0).clamp(0.0, 1.0) * (1.0 - road),
                });
            }
            cleared = paved.max(cleared);
        }
        cover(
            SAND,
            1.0 - smoothstep(WATER_LEVEL + 1.0, WATER_LEVEL + 3.0, height),
        );
        // The Spires' beaches are of dark stones.
        let beach = 1.0 - smoothstep(WATER_LEVEL + 1.5, WATER_LEVEL + 3.5, height);
        cover(ROCK, beach * land.broad.spires() * 0.92);
        if land.broad.spires() > 0.0
            && let Some(spires) = self.biomes.crossing_near(point, 0.0)
        {
            cover(DIRT, spires.trodden(point) * (0.8 + 0.2 * tint));
        }
        // The Reefs: their beach, bare rock, earth pier and paths.
        let reefs = land.broad.weights[super::Biome::REEFS];
        if reefs > 0.0
            && let Some(reef) = self.biomes.reef_near(point, 0.0)
        {
            let laid = reef.cover(point, height);
            cover(SAND, laid.sand * reefs);
            cover(ROCK, laid.rock * reefs);
            cover(MUD, laid.wet * reefs);
            cover(GRASS, laid.grass * reefs);
            cover(DIRT, laid.earth * reefs);
            cover(ASPHALT, laid.gravel * 0.5 * reefs);
            cover(ROCK, laid.gravel * 0.5 * reefs);
            cover(GRASS, laid.tufts * reefs);
            cover(MUD, laid.churned * reefs);
        }
        // A canal's banks are earth, however steep.
        let bank = (built.road.as_ref())
            .and_then(|road| road.canal.as_ref())
            .map_or(0.0, |canal| canal.bank());
        cover(DIRT, bank * 0.8);
        cover(
            ROCK,
            (1.0 - smoothstep(0.72, 0.85, normal.y)) * (1.0 - bank),
        );
        // Roads are kept clear of it.
        let snowy = smoothstep(SNOW_LINE - 8.0, SNOW_LINE + 8.0, height + tint * 10.0)
            * smoothstep(0.6, 0.75, normal.y)
            * (1.0 - 0.94 * cleared);
        cover(SNOW, snowy);

        // The grass texture tinted toward the biome's grass colour, a little
        // darker than the blades' average, as soil between blades is: gaps
        // in the grass then read as depth, not holes.
        let grass = biome
            .ground_dry
            .lerp(biome.ground_lush, tint.max(smoothstep(SHORE, 4.0, outside)))
            * 0.85;
        let reference = Vec3::from(LAYER_COLORS[GRASS]);
        let tint = (srgb_to_linear(grass) / srgb_to_linear(reference))
            .clamp(Vec3::splat(0.25), Vec3::splat(1.5));
        Ground {
            weights,
            tint,
            field,
            paving,
            sedge: sedge * smoothstep(0.35, 0.7, weights[GRASS] + weights[MUD]) * (1.0 - cleared),
        }
    }
}
