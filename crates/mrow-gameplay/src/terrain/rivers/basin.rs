//! Filling a hollow a river has run into: a bounded priority flood from its
//! lowest point raises the water until it finds the saddle where it would
//! spill out, which gives the lake the hollow holds and the low path the
//! outflow takes over the saddle.

use std::{cmp::Ordering, collections::BinaryHeap};

use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};

use super::trace::{GRID, Lattice};
use crate::terrain::WATER_LEVEL;

/// Half the side of the flooded square, in cells; a wider hollow is not
/// filled.
const BOUND: i32 = 45;

/// A filled hollow. Cells are on the river lattice (`GRID` metres apart).
pub(super) struct Basin {
    /// Height of the saddle the water spills over.
    pub(super) spill: f32,
    /// The middle of the flooded ground.
    pub(super) center: Vec2,
    /// Flooded area, in square metres.
    pub(super) area: f32,
    /// Every cell the flood reached.
    pub(super) filled: Vec<IVec2>,
    /// From beside the bottom of the hollow over the saddle to the first
    /// cell beyond it where the ground falls away.
    pub(super) path: Vec<IVec2>,
}

/// A grid cell waiting in the flood, lowest first.
#[derive(PartialEq)]
struct Waiting(f32, IVec2);

impl Eq for Waiting {}

impl Ord for Waiting {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0)
    }
}

impl PartialOrd for Waiting {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub(super) const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, 1),
    IVec2::new(-1, -1),
];

/// Fills the hollow whose lowest cell is `bottom`, or `None` if it is too
/// wide to fill. Water may pool over `drained` (the river's course so far
/// and the hollows it already filled) but never leaves through it, so the
/// river cannot flow back the way it came.
pub(super) fn fill(
    bottom: IVec2,
    drained: &HashSet<IVec2>,
    ground: &mut Lattice<impl Fn(Vec2) -> f32>,
) -> Option<Basin> {
    let at = |cell: IVec2| cell.as_vec2() * GRID;
    let mut parent: HashMap<IVec2, IVec2> = HashMap::default();
    parent.insert(bottom, bottom);
    let mut waiting = BinaryHeap::from([Waiting(ground.height(bottom), bottom)]);
    let mut level = f32::MIN;
    let mut filled = Vec::new();
    let outlet = loop {
        let Waiting(height, cell) = waiting.pop()?;
        // Lower than water already standing: past the saddle, going down.
        let below = height < level - 0.05 || height < WATER_LEVEL;
        if below && !drained.contains(&cell) {
            break cell;
        }
        level = level.max(height);
        filled.push((cell, height));
        let offset = cell - bottom;
        if offset.x.abs() >= BOUND || offset.y.abs() >= BOUND {
            return None;
        }
        for step in NEIGHBOURS {
            let next = cell + step;
            parent.entry(next).or_insert_with(|| {
                waiting.push(Waiting(ground.height(next), next));
                cell
            });
        }
    };
    let mut path = Vec::new();
    let mut cell = outlet;
    while cell != bottom {
        path.push(cell);
        cell = parent[&cell];
    }
    path.reverse();
    let under: Vec<Vec2> = filled
        .iter()
        .filter(|(_, height)| *height < level - 0.3)
        .map(|(cell, _)| at(*cell))
        .collect();
    let center = if under.is_empty() {
        at(bottom)
    } else {
        under.iter().sum::<Vec2>() / under.len() as f32
    };
    Some(Basin {
        spill: level,
        center,
        area: under.len() as f32 * GRID * GRID,
        filled: filled.into_iter().map(|(cell, _)| cell).collect(),
        path,
    })
}
