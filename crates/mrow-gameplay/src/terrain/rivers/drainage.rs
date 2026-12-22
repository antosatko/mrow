//! Which way water runs. The land is sampled on a 16 m lattice; each cell
//! drains to its lowest neighbour, and the cells that drain to one lowest
//! point form a basin. A basin overflows over the pass that lies on the
//! lowest way from it to the sea, after Cordonnier, Bovy and Braun, "A
//! versatile, linear complexity algorithm for flow routing in topographies
//! with depressions" (2019). Those ways are the minimum spanning forest of
//! the lattice rooted in the sea, and a set of distinct heights has only
//! one: whichever tile asks, and from wherever it starts looking, water
//! runs the same way, never in a circle.

use std::{cmp::Ordering, collections::BinaryHeap, sync::Arc};

use bevy::{platform::collections::HashMap, prelude::*};

use super::TILE;
use crate::terrain::{SplitMix, WATER_LEVEL, once_map::OnceMap, smoothstep};

/// Spacing of the lattice, in metres.
pub(super) const GRID: f32 = 16.0;
/// Lattice cells along a tile.
pub(super) const SIDE: i32 = (TILE / GRID) as i32;
/// Basins looked through for a way to the sea. A basin that finds none
/// keeps its water.
const MOST_BASINS: usize = 1500;
/// The land around the start is taken to be a hill this high, so rivers go
/// round it: full within the first distance, none beyond the second.
const START_HILL: f32 = 14.0;
const START_CLEAR: (f32, f32) = (120.0, 270.0);

/// The broad ground height water is worked out on.
pub(super) type Base<'a> = &'a dyn Fn(Vec2) -> f32;

/// The way out of a cell: an index into `NEIGHBOURS`, or `SINK`.
const SINK: u8 = 255;
const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

pub(super) fn around(cell: IVec2) -> impl Iterator<Item = IVec2> {
    NEIGHBOURS.into_iter().map(move |step| cell + step)
}

pub(super) fn point_of(cell: IVec2) -> Vec2 {
    cell.as_vec2() * GRID
}

pub(super) fn tile_of(cell: IVec2) -> IVec2 {
    cell.div_euclid(IVec2::splat(SIDE))
}

pub(super) fn index_of(cell: IVec2) -> usize {
    let within = cell.rem_euclid(IVec2::splat(SIDE));
    (within.y * SIDE + within.x) as usize
}

/// The cells of `tile`, in `index_of` order.
pub(super) fn cells_of(tile: IVec2) -> impl Iterator<Item = IVec2> {
    (0..SIDE * SIDE).map(move |i| tile * SIDE + IVec2::new(i % SIDE, i / SIDE))
}

/// `tile` and the eight around it.
pub(super) fn beside(tile: IVec2) -> impl Iterator<Item = IVec2> {
    std::iter::once(tile).chain(around(tile))
}

/// A cell's place in the order of all cells by height, with no two equal.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Rank(f32, IVec2);

impl Rank {
    fn order(&self, other: &Self) -> Ordering {
        (self.0.total_cmp(&other.0))
            .then(self.1.x.cmp(&other.1.x))
            .then(self.1.y.cmp(&other.1.y))
    }
}

/// A step from a cell `a` of one basin to a cell `b` of another (`to` is
/// that basin's lowest cell, or `None` for the sea).
#[derive(Clone, Copy, Debug)]
struct Pass {
    high: Rank,
    low: Rank,
    a: IVec2,
    b: IVec2,
    to: Option<IVec2>,
}

impl Pass {
    fn order(&self, other: &Self) -> Ordering {
        self.high
            .order(&other.high)
            .then(self.low.order(&other.low))
    }
}

/// A pass waiting in the search for the sea, lowest first, and the basin it
/// leads out of.
struct Waiting(Pass, IVec2);

impl PartialEq for Waiting {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Waiting {}
impl Ord for Waiting {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.order(&self.0)
    }
}
impl PartialOrd for Waiting {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Where a basin overflows: from its cell `from` to `onto` beyond it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Exit {
    from: IVec2,
    onto: IVec2,
    /// Height of the pass.
    pub spill: f32,
}

/// What is known of the drainage of one world, worked out when asked for.
/// Each map asks only those above it.
#[derive(Default)]
pub(super) struct Drainage {
    seed: u32,
    heights: OnceMap<IVec2, Arc<[f32]>>,
    /// The lowest neighbour of each cell.
    falls: OnceMap<IVec2, Arc<[u8]>>,
    /// By a basin's lowest cell: the lowest pass to each basin beside it.
    passes: OnceMap<IVec2, Arc<[Pass]>>,
    exits: OnceMap<IVec2, Option<Exit>>,
    /// The way water takes from each cell, out of basins too.
    ways: OnceMap<IVec2, Arc<[u8]>>,
}

impl Drainage {
    pub fn new(seed: u32) -> Self {
        Self { seed, ..default() }
    }

    pub fn view<'a>(&'a self, base: Base<'a>) -> View<'a> {
        View {
            drainage: self,
            base,
            heights: HashMap::default(),
            falls: HashMap::default(),
            ways: HashMap::default(),
        }
    }
}

/// The drainage as one task looks at it: keeps the tiles it has looked at
/// at hand, so walking the lattice does not lock the shared maps.
pub(super) struct View<'a> {
    drainage: &'a Drainage,
    pub base: Base<'a>,
    heights: HashMap<IVec2, Arc<[f32]>>,
    falls: HashMap<IVec2, Arc<[u8]>>,
    ways: HashMap<IVec2, Arc<[u8]>>,
}

impl View<'_> {
    /// Ground height at `cell`.
    pub fn height(&mut self, cell: IVec2) -> f32 {
        let tile = tile_of(cell);
        let (drainage, base) = (self.drainage, self.base);
        self.heights.entry(tile).or_insert_with(|| {
            drainage
                .heights
                .get_or_init(tile, || sample(drainage.seed, tile, base))
        })[index_of(cell)]
    }

    /// The height the land really has at `cell`, without the start's hill.
    pub fn land(&mut self, cell: IVec2) -> f32 {
        self.height(cell) - start_hill(cell)
    }

    pub fn is_sea(&mut self, cell: IVec2) -> bool {
        self.height(cell) < WATER_LEVEL
    }

    fn rank(&mut self, cell: IVec2) -> Rank {
        Rank(self.height(cell), cell)
    }

    /// The lowest neighbour of `cell`, or `None` at the bottom of a basin
    /// and in the sea.
    fn fall(&mut self, cell: IVec2) -> Option<IVec2> {
        let tile = tile_of(cell);
        if !self.falls.contains_key(&tile) {
            let drainage = self.drainage;
            let falls = drainage
                .falls
                .get_or_init(tile, || cells_of(tile).map(|c| self.steepest(c)).collect());
            self.falls.insert(tile, falls);
        }
        let way = self.falls[&tile][index_of(cell)];
        (way != SINK).then(|| cell + NEIGHBOURS[way as usize])
    }

    fn steepest(&mut self, cell: IVec2) -> u8 {
        let here = self.rank(cell);
        if here.0 < WATER_LEVEL {
            return SINK;
        }
        let mut best = (SINK, here);
        for (way, step) in NEIGHBOURS.into_iter().enumerate() {
            let there = self.rank(cell + step);
            if there.order(&best.1).is_lt() {
                best = (way as u8, there);
            }
        }
        best.0
    }

    /// The lowest cells of the basins of `tile`.
    pub fn pits(&mut self, tile: IVec2) -> Vec<IVec2> {
        cells_of(tile).filter(|&cell| self.is_pit(cell)).collect()
    }

    /// Whether `cell` is the lowest of a basin.
    pub fn is_pit(&mut self, cell: IVec2) -> bool {
        self.fall(cell).is_none() && !self.is_sea(cell)
    }

    /// The bottom of the basin `cell` is in, or `None` if it drains to the
    /// sea.
    fn bottom(&mut self, mut cell: IVec2) -> Option<IVec2> {
        while let Some(next) = self.fall(cell) {
            cell = next;
        }
        (!self.is_sea(cell)).then_some(cell)
    }

    /// The lowest pass from the basin of `pit` to each basin beside it.
    fn passes(&mut self, pit: IVec2) -> Arc<[Pass]> {
        let drainage = self.drainage;
        drainage.passes.get_or_init(pit, || {
            let mut lowest: HashMap<Option<IVec2>, Pass> = HashMap::default();
            let mut open = vec![pit];
            while let Some(cell) = open.pop() {
                let here = self.rank(cell);
                for next in around(cell) {
                    if self.fall(next) == Some(cell) {
                        open.push(next);
                        continue;
                    }
                    if self.fall(cell) == Some(next) {
                        continue;
                    }
                    let to = self.bottom(next);
                    if to == Some(pit) {
                        continue;
                    }
                    let there = self.rank(next);
                    let (high, low) = if here.order(&there).is_lt() {
                        (there, here)
                    } else {
                        (here, there)
                    };
                    let pass = Pass {
                        high,
                        low,
                        a: cell,
                        b: next,
                        to,
                    };
                    let known = lowest.entry(to).or_insert(pass);
                    if pass.order(known).is_lt() {
                        *known = pass;
                    }
                }
            }
            lowest.into_values().collect()
        })
    }

    /// Where the basin of `pit` overflows on its lowest way to the sea.
    pub fn exit(&mut self, pit: IVec2) -> Option<Exit> {
        let drainage = self.drainage;
        drainage.exits.get_or_init(pit, || {
            // Prim's algorithm from this basin on: each pass it takes is one
            // of the forest's, so its way to the sea is the forest's.
            let mut came: HashMap<IVec2, Option<Waiting>> = HashMap::default();
            came.insert(pit, None);
            let mut open: BinaryHeap<Waiting> = (self.passes(pit).iter())
                .map(|pass| Waiting(*pass, pit))
                .collect();
            let mut last = loop {
                let waiting = open.pop()?;
                let Some(to) = waiting.0.to else {
                    break waiting;
                };
                if came.contains_key(&to) {
                    continue;
                }
                if came.len() >= MOST_BASINS {
                    return None;
                }
                came.insert(to, Some(waiting));
                open.extend((self.passes(to).iter()).map(|pass| Waiting(*pass, to)));
            };
            while last.1 != pit {
                last = came.remove(&last.1)??;
            }
            Some(Exit {
                from: last.0.a,
                onto: last.0.b,
                spill: last.0.high.0,
            })
        })
    }

    /// Where the water of `cell` goes next; `None` in the sea and at the
    /// bottom of a basin without an exit.
    pub fn next(&mut self, cell: IVec2) -> Option<IVec2> {
        let tile = tile_of(cell);
        if !self.ways.contains_key(&tile) {
            let drainage = self.drainage;
            let ways = drainage.ways.get_or_init(tile, || self.lead_out(tile));
            self.ways.insert(tile, ways);
        }
        let way = self.ways[&tile][index_of(cell)];
        (way != SINK).then(|| cell + NEIGHBOURS[way as usize])
    }

    /// The ways through `tile`: down, but from the bottom of each basin
    /// back up to its exit.
    fn lead_out(&mut self, tile: IVec2) -> Arc<[u8]> {
        self.fall(tile * SIDE);
        let mut ways = self.falls[&tile].to_vec();
        for near in beside(tile) {
            for pit in self.pits(near) {
                let Some(exit) = self.exit(pit) else {
                    continue;
                };
                let (mut cell, mut onto) = (exit.from, exit.onto);
                loop {
                    let down = self.fall(cell);
                    if tile_of(cell) == tile {
                        let step = onto - cell;
                        let way = NEIGHBOURS.iter().position(|way| *way == step);
                        ways[index_of(cell)] = way.map_or(SINK, |way| way as u8);
                    }
                    let Some(down) = down else {
                        break;
                    };
                    onto = cell;
                    cell = down;
                }
            }
        }
        ways.into()
    }
}

/// How much `cell` is raised to keep rivers away from the start.
pub(super) fn start_hill(cell: IVec2) -> f32 {
    START_HILL * smoothstep(START_CLEAR.1, START_CLEAR.0, point_of(cell).length())
}

/// The heights of `tile`'s cells.
fn sample(seed: u32, tile: IVec2, base: Base) -> Arc<[f32]> {
    // Too little to see: keeps slopes that are even from draining in ruler
    // lines.
    let mut rng = SplitMix::new(seed ^ 0x0721_7E55, tile);
    cells_of(tile)
        .map(|cell| {
            let at = point_of(cell);
            let rough = rng.unit() * 0.25;
            let height = base(at);
            if height < WATER_LEVEL {
                return height;
            }
            height + rough + start_hill(cell)
        })
        .collect()
}
