//! How high water stands in the lattice's hollows. A wide hollow holds a
//! lake to just below its pass; a small one is drained by a cut through
//! the pass, which goes on as deep until the land beyond falls below it.

use std::{collections::HashSet, sync::Arc};

use bevy::{platform::collections::HashMap, prelude::*};

use super::drainage::{
    Base, Drainage, View, around, beside, cells_of, index_of, start_hill, tile_of,
};
use crate::terrain::{SplitMix, WATER_LEVEL, once_map::OnceMap, smoothstep};

/// Lattice cells (256 m² each) a hollow must flood to surely hold a lake,
/// and those from which it does by chance.
const LAKE_CELLS: usize = 70;
const POND_CELLS: usize = 16;
const POND_CHANCE: f32 = 0.12;
/// The same between these heights and up, where streams run from one
/// mountain lake down to the next.
const TARN_CHANCE: f32 = 0.55;
const TARNS: (f32, f32) = (12.0, 30.0);
/// Cells from which a lake may feed a stream however little rain it gets,
/// and the share of such lakes that do.
const FEEDS: usize = 36;
const FEEDING: f32 = 0.8;
/// Least depth of a lake at its deepest, in metres.
const LAKE_DEPTH: f32 = 1.5;
/// How far below its pass a lake stands: a share of its depth, within these.
const NOTCH: (f32, f32) = (0.4, 1.2);
/// Deepest a river cuts through a pass, in metres; past that its hollow
/// stays flooded.
const DEEPEST_CUT: f32 = 7.0;
/// Farthest a lake reaches from its lowest cell, in cells, and the most
/// cells it covers.
const LAKE_REACH: i32 = 48;
const MOST_CELLS: usize = 3500;
/// Most cells a cut is followed for.
const LONGEST_CUT: usize = 160;

/// What becomes of one hollow.
struct Outlet {
    /// Height its way out is cut down to, and the cells of that way.
    cut: f32,
    way: Vec<IVec2>,
    /// The lake it holds: its level and cells.
    lake: Option<(f32, Vec<IVec2>)>,
}

/// The ground water runs on in one tile.
pub(super) struct Levels {
    /// Lattice heights with the cuts through passes made.
    ground: Vec<f32>,
    /// Level of the lake over each cell; `NEG_INFINITY` where none is.
    lakes: Vec<f32>,
}

#[derive(Default)]
pub(super) struct LevelMap {
    outlets: OnceMap<IVec2, Arc<Outlet>>,
    tiles: OnceMap<IVec2, Arc<Levels>>,
}

impl LevelMap {
    fn outlet(&self, pit: IVec2, seed: u32, drainage: &Drainage, base: Base) -> Arc<Outlet> {
        (self.outlets).get_or_init(pit, || {
            Arc::new(outlet(pit, seed, &mut drainage.view(base)))
        })
    }

    /// Whether the hollow at `pit` holds a lake wide enough to feed a stream.
    pub fn feeds(&self, pit: IVec2, seed: u32, drainage: &Drainage, base: Base) -> bool {
        let outlet = self.outlet(pit, seed, drainage, base);
        let cells = outlet.lake.as_ref().map_or(0, |(_, cells)| cells.len());
        cells >= FEEDS && SplitMix::new(seed ^ 0x0FEE_D001, pit).unit() < FEEDING
    }

    pub fn tile(&self, tile: IVec2, seed: u32, drainage: &Drainage, base: Base) -> Arc<Levels> {
        self.tiles.get_or_init(tile, || {
            let mut view = drainage.view(base);
            let mut levels = Levels {
                ground: (cells_of(tile))
                    .map(|cell| view.land(cell).max(WATER_LEVEL))
                    .collect(),
                lakes: vec![f32::NEG_INFINITY; cells_of(tile).count()],
            };
            for near in beside(tile) {
                for pit in view.pits(near) {
                    let outlet = self.outlet(pit, seed, drainage, base);
                    for &cell in outlet.way.iter().filter(|cell| tile_of(**cell) == tile) {
                        let ground = &mut levels.ground[index_of(cell)];
                        *ground = ground.min(outlet.cut);
                    }
                    let Some((level, cells)) = &outlet.lake else {
                        continue;
                    };
                    for &cell in cells.iter().filter(|cell| tile_of(**cell) == tile) {
                        let lake = &mut levels.lakes[index_of(cell)];
                        *lake = lake.max(*level);
                    }
                }
            }
            Arc::new(levels)
        })
    }
}

/// The levels as one task looks at them.
pub(super) struct LevelView<'a> {
    map: &'a LevelMap,
    seed: u32,
    drainage: &'a Drainage,
    base: Base<'a>,
    tiles: HashMap<IVec2, Arc<Levels>>,
}

impl<'a> LevelView<'a> {
    pub fn new(map: &'a LevelMap, seed: u32, drainage: &'a Drainage, base: Base<'a>) -> Self {
        Self {
            map,
            seed,
            drainage,
            base,
            tiles: HashMap::default(),
        }
    }

    fn tile(&mut self, cell: IVec2) -> &Levels {
        let tile = tile_of(cell);
        (self.tiles.entry(tile))
            .or_insert_with(|| self.map.tile(tile, self.seed, self.drainage, self.base))
    }

    /// Ground height at `cell` with the cuts through passes made.
    pub fn ground(&mut self, cell: IVec2) -> f32 {
        self.tile(cell).ground[index_of(cell)]
    }

    /// Level of the lake over `cell`, if there is one.
    pub fn lake(&mut self, cell: IVec2) -> Option<f32> {
        let level = self.tile(cell).lakes[index_of(cell)];
        level.is_finite().then_some(level)
    }
}

/// The cells joined to `pit` that lie below `level`, or `None` if they are
/// too many for a lake.
pub(super) fn flood(view: &mut View, pit: IVec2, level: f32) -> Option<Vec<IVec2>> {
    let mut seen = HashSet::from([pit]);
    let mut cells = vec![pit];
    let mut done = 0;
    while done < cells.len() {
        for next in around(cells[done]) {
            if view.height(next) < level && seen.insert(next) {
                let reach = (next - pit).abs().max_element();
                if reach > LAKE_REACH || cells.len() >= MOST_CELLS || view.is_sea(next) {
                    return None;
                }
                cells.push(next);
            }
        }
        done += 1;
    }
    Some(cells)
}

fn outlet(pit: IVec2, seed: u32, view: &mut View) -> Outlet {
    let bottom = view.height(pit);
    // The way out, as far as the land beyond is lower than the hollow, and
    // the highest it climbs.
    let mut way = vec![pit];
    let mut top = bottom;
    while let Some(next) = view.next(way[way.len() - 1]) {
        let ground = view.height(next);
        if ground < bottom || way.len() >= LONGEST_CUT {
            break;
        }
        top = top.max(ground);
        way.push(next);
    }
    let spill = view.exit(pit).map_or(bottom + 3.0, |exit| exit.spill);
    let depth = spill - bottom;
    let chance = SplitMix::new(seed ^ 0x001A_4E55, pit).unit();
    let mut lake = None;
    if depth > LAKE_DEPTH {
        let mut level = spill - (depth * 0.25).clamp(NOTCH.0, NOTCH.1);
        // A hollow too wide to fill to the brim holds less.
        while level > bottom + LAKE_DEPTH * 0.7 {
            if let Some(cells) = flood(view, pit, level) {
                let ponds = POND_CHANCE
                    + (TARN_CHANCE - POND_CHANCE) * smoothstep(TARNS.0, TARNS.1, bottom);
                let least = if chance < ponds {
                    POND_CELLS
                } else {
                    LAKE_CELLS
                };
                // None on the hill that is not there.
                let real = cells.iter().all(|cell| start_hill(*cell) == 0.0);
                lake = (real && cells.len() >= least).then_some((level, cells));
                break;
            }
            level -= 1.5;
        }
    }
    let cut = match &lake {
        Some((level, _)) => *level,
        None => bottom.max(top - DEEPEST_CUT),
    };
    // The cut ends beyond the pass, where the land falls below it.
    let mut climbed = false;
    let end = way.iter().position(|cell| {
        let ground = view.height(*cell);
        climbed |= ground > cut;
        climbed && ground < cut
    });
    way.truncate(end.unwrap_or(way.len()));
    Outlet { cut, way, lake }
}
