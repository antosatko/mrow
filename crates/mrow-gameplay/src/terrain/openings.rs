//! Where a chunk's ground is left open for the portals of tunnels, and how
//! low its skirts may hang over one.

use bevy::prelude::*;

use super::{
    CHUNK_CELLS, CHUNK_SIZE, ChunkCoord,
    height::TerrainHeight,
    patch::STEP,
    roads::{Bore, opens},
};

/// Vertices along a side, with one beyond the chunk's edge each way.
const SIDE: usize = CHUNK_CELLS + 3;

/// The tunnels under and beside a chunk's vertices.
#[derive(Default)]
pub(super) struct Openings {
    /// Row by row, from one vertex beyond the chunk's lowest corner; empty
    /// where no tunnel is near.
    bores: Vec<Option<Bore>>,
}

impl Openings {
    pub fn new(height: &TerrainHeight, coord: ChunkCoord) -> Self {
        if !height.roads.bored(coord.0, height) {
            return Self::default();
        }
        let corner = coord.center() - CHUNK_SIZE * 0.5 - STEP;
        let bores = (0..SIDE * SIDE)
            .map(|index| {
                let at = Vec2::new((index % SIDE) as f32, (index / SIDE) as f32);
                height.roads.bore(corner + at * STEP, height)
            })
            .collect();
        Self { bores }
    }

    /// Whether no ground is open here.
    pub fn is_empty(&self) -> bool {
        self.bores.is_empty()
    }

    /// The bore at vertex `x`, `z`, from -1 to one beyond the last.
    fn bore(&self, x: i32, z: i32) -> Option<Bore> {
        let index = (z + 1) as usize * SIDE + (x + 1) as usize;
        self.bores.get(index).copied().flatten()
    }

    /// Whether the cell whose lowest corner is vertex `x`, `z` is open; the
    /// cells around the chunk's edge can be asked for too.
    pub fn open(&self, x: i32, z: i32) -> bool {
        !self.is_empty()
            && opens([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| self.bore(x + dx, z + dz)))
    }

    /// Whether any cell in or around the block of `step` cells a side from
    /// `x`, `z` is open.
    pub fn near_block(&self, x: usize, z: usize, step: usize) -> bool {
        let around = |at: usize| at as i32 - 1..=(at + step) as i32;
        !self.is_empty() && around(z).any(|z| around(x).any(|x| self.open(x, z)))
    }

    /// Whether nothing may grow at a vertex, for a portal's headwall.
    pub fn bare(&self, x: usize, z: usize) -> bool {
        self.bore(x as i32, z as i32)
            .is_some_and(|bore| bore.at_portal())
    }

    /// `y` at a vertex, kept above the tunnel under it.
    pub fn above_roof(&self, x: usize, z: usize, y: f32) -> f32 {
        self.bore(x as i32, z as i32)
            .and_then(|bore| bore.roof())
            .map_or(y, |roof| y.max(roof))
    }
}
