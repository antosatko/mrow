//! How much water runs where: rain falls on every part of the land, more on
//! wet land than dry, and runs down the drainage to the sea; what passes a
//! cell is its catchment, in square kilometres of ordinary rain. Rain counts
//! less the further it has come, down to nothing, so a tile's water is known
//! exactly from the tiles within that distance.

use std::sync::Arc;

use bevy::{platform::collections::HashMap, prelude::*};

use super::{
    TILE,
    drainage::{Base, Drainage, GRID, SIDE, index_of, point_of, tile_of},
};
use crate::terrain::{biome::BiomeMap, once_map::OnceMap, smoothstep};

/// Rain is let fall on every so many-th cell each way.
const SOURCES: i32 = 4;
/// Mountains catch the most rain, up to this much more, between these heights:
/// so streams spring high up.
const UPLAND: (f32, f32, f32) = (1.3, 14.0, 50.0);
/// What the springs under a lake give the stream that leaves it (`feeds`).
const LAKE: f32 = 0.14;
/// Metres along its way over which rain stops counting.
const FADE: (f32, f32) = (2800.0, 4000.0);
/// Tiles away rain that reaches a tile can fall.
const RANGE: i32 = (FADE.1 / TILE) as i32 + 1;

type Shares = HashMap<IVec2, Vec<(u16, f32)>>;

#[derive(Default)]
pub(super) struct RunoffMap {
    /// Where the rain of each tile runs, by tile and cell.
    spread: OnceMap<IVec2, Arc<Shares>>,
    tiles: OnceMap<IVec2, Arc<[f32]>>,
}

impl RunoffMap {
    /// Where the rain that falls on `tile` runs, and what the lakes that
    /// `feeds` picks by their lowest cell spill.
    pub fn spread(
        &self,
        tile: IVec2,
        drainage: &Drainage,
        biomes: &BiomeMap,
        base: Base,
        feeds: &dyn Fn(IVec2) -> bool,
    ) -> Arc<Shares> {
        self.spread.get_or_init(tile, || {
            let mut view = drainage.view(base);
            let mut passed: HashMap<IVec2, HashMap<u16, f32>> = HashMap::default();
            let area = (SOURCES as f32 * GRID / 1000.0).powi(2);
            let mut springs = Vec::new();
            for x in 0..SIDE / SOURCES {
                for z in 0..SIDE / SOURCES {
                    let cell = tile * SIDE + IVec2::new(x, z) * SOURCES;
                    if view.is_sea(cell) {
                        continue;
                    }
                    let at = point_of(cell);
                    let upland = smoothstep(UPLAND.1, UPLAND.2, view.land(cell));
                    let rain = 0.3 + 1.2 * biomes.moisture(at.x, at.y);
                    springs.push((cell, area * rain * (1.0 + UPLAND.0 * upland)));
                }
            }
            let lakes = view.pits(tile).into_iter().filter(|pit| feeds(*pit));
            springs.extend(lakes.map(|pit| (pit, LAKE)));
            for (mut cell, rain) in springs {
                let mut run = 0.0;
                while run < FADE.1 && !view.is_sea(cell) {
                    *(passed.entry(tile_of(cell)).or_default())
                        .entry(index_of(cell) as u16)
                        .or_default() += rain * smoothstep(FADE.1, FADE.0, run);
                    let Some(next) = view.next(cell) else {
                        break;
                    };
                    run += point_of(next).distance(point_of(cell));
                    cell = next;
                }
            }
            Arc::new(
                (passed.into_iter())
                    .map(|(tile, cells)| (tile, cells.into_iter().collect()))
                    .collect(),
            )
        })
    }

    /// The catchment of each cell of `tile`, in `index_of` order.
    pub fn tile(
        &self,
        tile: IVec2,
        drainage: &Drainage,
        biomes: &BiomeMap,
        base: Base,
        feeds: &dyn Fn(IVec2) -> bool,
    ) -> Arc<[f32]> {
        self.tiles.get_or_init(tile, || {
            let mut sum = vec![0.0; (SIDE * SIDE) as usize];
            for x in -RANGE..=RANGE {
                for z in -RANGE..=RANGE {
                    let spread =
                        self.spread(tile + IVec2::new(x, z), drainage, biomes, base, feeds);
                    for &(cell, share) in spread.get(&tile).into_iter().flatten() {
                        sum[cell as usize] += share;
                    }
                }
            }
            sum.into()
        })
    }
}
