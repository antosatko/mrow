//! The land sampled over one chunk's grid. Neighbouring grid points share
//! most of their work: the erosion filter takes the slope from points
//! `SLOPE_STEP` away, which are grid points themselves. So each point's
//! layers are sampled once and looked up from there. The heights are exactly
//! those `TerrainHeight::height` gives point by point.

use bevy::prelude::*;

use super::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkCoord, SummitMap, TownMap,
    height::{Built, Land, SLOPE_STEP, TerrainHeight},
    rivers::WaterSample,
    roads::RoadSample,
};

/// Distance between grid points, in metres.
pub(super) const STEP: f32 = CHUNK_SIZE / CHUNK_CELLS as f32;
/// Grid points to the ones the erosion filter takes the slope from.
const SLOPE_CELLS: usize = (SLOPE_STEP / STEP) as usize;
const _: () = assert!(SLOPE_CELLS as f32 * STEP == SLOPE_STEP);
/// Finished points beyond the chunk's edge, for the normals along it.
const BORDER: usize = 1;
/// Points along a side: the chunk's own vertices and the border.
const SIDE: usize = CHUNK_CELLS + 1 + 2 * BORDER;
/// The same for the land under them, which reaches further for slopes.
const LAND_SIDE: usize = SIDE + 2 * SLOPE_CELLS;

/// A chunk's land, from one point beyond its edge to one beyond the other.
pub(super) struct Patch {
    land: Vec<Land>,
    built: Vec<Built>,
    heights: Vec<f32>,
}

impl Patch {
    pub fn new(height: &TerrainHeight, coord: ChunkCoord) -> Self {
        let corner = coord.center() - CHUNK_SIZE * 0.5;

        let mut water = LastCell::default();
        let land: Vec<Land> = grid(corner, LAND_SIDE)
            .map(|point| {
                let cell = ChunkCoord::containing(point.extend(0.0).xzy()).0;
                let features = water.get(cell, || height.water_features(cell));
                height.land_with(point, WaterSample::among(features, point))
            })
            .collect();

        let mut roads = LastCell::default();
        let mut rails = LastCell::default();
        let mut stations = LastCell::default();
        let mut towns = LastCell::default();
        let mut built = Vec::with_capacity(SIDE * SIDE);
        let mut heights = Vec::with_capacity(SIDE * SIDE);
        for (index, point) in grid(corner, SIDE).enumerate() {
            let (ix, iz) = (index % SIDE + SLOPE_CELLS, index / SIDE + SLOPE_CELLS);
            let here = &land[iz * LAND_SIDE + ix];
            let raw = height.eroded(point, here, |toward, wet| {
                let ix = ix.wrapping_add_signed(toward.x as isize * SLOPE_CELLS as isize);
                let iz = iz.wrapping_add_signed(toward.y as isize * SLOPE_CELLS as isize);
                land[iz * LAND_SIDE + ix].valley(wet)
            });
            let cell = ChunkCoord::containing(point.extend(0.0).xzy()).0;
            let segments = roads.get(cell, || height.roads.segments(cell, height));
            let rails = rails.get(cell, || height.railways.on(cell, height));
            let region = SummitMap::cell_of(point);
            let cell = TownMap::cell_of(point);
            let town = towns.get(cell, || height.town_in_cell(cell)).as_ref();
            let around = Built {
                road: RoadSample::among(segments, point),
                rails: rails.as_ref().and_then(|rails| rails.bed(point)),
                station: *stations.get(region, || height.station_in_cell(region)),
                site: height.site_beside(point, town),
                town: town.filter(|town| town.reaches(point)).cloned(),
            };
            heights.push(height.finish(point, raw, &here.water, &around));
            built.push(around);
        }
        Self {
            land,
            built,
            heights,
        }
    }

    /// Height at vertex `ix`, `iz` of the chunk.
    pub fn height(&self, ix: usize, iz: usize) -> f32 {
        self.heights[(iz + BORDER) * SIDE + ix + BORDER]
    }

    /// Surface normal at a vertex: the central differences
    /// `TerrainHeight::normal` takes.
    pub fn normal(&self, ix: usize, iz: usize) -> Vec3 {
        let index = (iz + BORDER) * SIDE + ix + BORDER;
        let dx = self.heights[index + 1] - self.heights[index - 1];
        let dz = self.heights[index + SIDE] - self.heights[index - SIDE];
        Vec3::new(-dx, 2.0 * STEP, -dz).normalize()
    }

    /// The land under a vertex.
    pub fn land(&self, ix: usize, iz: usize) -> &Land {
        let margin = BORDER + SLOPE_CELLS;
        &self.land[(iz + margin) * LAND_SIDE + ix + margin]
    }

    /// What is built at a vertex.
    pub fn built(&self, ix: usize, iz: usize) -> &Built {
        &self.built[(iz + BORDER) * SIDE + ix + BORDER]
    }
}

/// World points of a grid of `side` points centred on a chunk whose lowest
/// corner is `corner`, row by row along X.
fn grid(corner: Vec2, side: usize) -> impl Iterator<Item = Vec2> {
    let margin = ((side - (CHUNK_CELLS + 1)) / 2) as f32;
    (0..side * side).map(move |index| {
        let at = Vec2::new((index % side) as f32, (index / side) as f32);
        corner + (at - margin) * STEP
    })
}

/// What was last looked up per cell. Points are visited in rows, so this
/// spares nearly all of them the shared, locked maps.
struct LastCell<T>(Option<(IVec2, T)>);

impl<T> Default for LastCell<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> LastCell<T> {
    fn get(&mut self, cell: IVec2, find: impl FnOnce() -> T) -> &T {
        if self.0.as_ref().is_none_or(|(last, _)| *last != cell) {
            self.0 = None;
        }
        &self.0.get_or_insert_with(|| (cell, find())).1
    }
}
