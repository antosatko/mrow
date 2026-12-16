//! A first rough look for the way between two places, before its road is
//! routed: whether there is one at all, and which way it sets out from each.
//! Places are turned by it (`network.rs`), so that the roads, once routed,
//! run straight through them.

use std::{cmp::Reverse, collections::BinaryHeap, sync::PoisonError};

use bevy::prelude::*;

use super::{RoadMap, network::flat};
use crate::terrain::{SiteMap, TerrainHeight, WATER_LEVEL};

/// Grid spacing, in metres, and how far from the line between the places the
/// way may go.
const STEP: f32 = 40.0;
const MARGIN: f32 = 320.0;
/// How far out from a place the way it sets out is told.
const OUT: f32 = 130.0;
/// Extra cost of a step into a river, in metres.
const CROSSING: f32 = 250.0;

impl RoadMap {
    /// Unit vectors along which the way between the places at `a` and `b`
    /// leaves each, or `None` if there is no way. Cached.
    pub(super) fn scout(&self, a: Vec2, b: Vec2, height: &TerrainHeight) -> Option<[Vec2; 2]> {
        let (from, to) = (SiteMap::region_of(a), SiteMap::region_of(b));
        if flat((to, from)) < flat((from, to)) {
            return self.scout(b, a, height).map(|[b, a]| [a, b]);
        }
        let key = (from, to);
        if let Some(known) = self
            .scouted
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return *known;
        }
        let found = search(a, b, height);
        *self
            .scouted
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_insert(found)
    }
}

fn search(a: Vec2, b: Vec2, height: &TerrainHeight) -> Option<[Vec2; 2]> {
    // The grid starts at `a`; the way ends at the point nearest `b`.
    let low = ((a.min(b) - a - MARGIN) / STEP).floor().as_ivec2();
    let high = ((a.max(b) - a + MARGIN) / STEP).ceil().as_ivec2();
    let size = high - low + 1;
    let index = |cell: IVec2| ((cell.y - low.y) * size.x + cell.x - low.x) as usize;
    let cell_of = |index: usize| low + IVec2::new(index as i32 % size.x, index as i32 / size.x);
    let at = |cell: IVec2| a + cell.as_vec2() * STEP;
    let goal = ((b - a) / STEP).round().as_ivec2();

    let count = (size.x * size.y) as usize;
    let mut spots: Vec<Option<(f32, bool, bool)>> = vec![None; count];
    let mut best = vec![f32::INFINITY; count];
    let mut came = vec![usize::MAX; count];
    let start = index(IVec2::ZERO);
    best[start] = 0.0;
    // Costs in whole centimetres, which order in the heap.
    let left = |cell: IVec2| (cell - goal).as_vec2().length() * STEP;
    let order = |cost: f32| Reverse((cost * 100.0) as u32);
    let mut open = BinaryHeap::from([(order(left(IVec2::ZERO)), start)]);
    let mut done = vec![false; count];
    while let Some((_, here)) = open.pop() {
        if std::mem::replace(&mut done[here], true) {
            continue;
        }
        let cell = cell_of(here);
        if cell == goal {
            let mut path = vec![b];
            let mut node = came[here];
            while node != usize::MAX {
                path.push(at(cell_of(node)));
                node = came[node];
            }
            let out = |from: Vec2, path: &mut dyn Iterator<Item = &Vec2>| {
                let mut last = from;
                for point in path {
                    last = *point;
                    if last.distance(from) > OUT {
                        break;
                    }
                }
                (last - from).normalize_or_zero()
            };
            return Some([out(a, &mut path.iter().rev()), out(b, &mut path.iter())]);
        }
        let mut spot = |cell: IVec2| {
            *spots[index(cell)].get_or_insert_with(|| {
                let point = at(cell);
                let (ground, _) = height.route_base(point);
                let water = height.water(point);
                let blocked = ground < WATER_LEVEL + 1.5 || water.lake < 35.0;
                (ground, blocked, water.outside < 4.0)
            })
        };
        let (ground, _, wet) = spot(cell);
        for x in -1..=1 {
            for z in -1..=1 {
                let next = cell + IVec2::new(x, z);
                if (x, z) == (0, 0) || next.cmplt(low).any() || next.cmpgt(high).any() {
                    continue;
                }
                let (there, blocked, river) = spot(next);
                if blocked && next != goal {
                    continue;
                }
                let length = STEP * Vec2::new(x as f32, z as f32).length();
                let grade = (there - ground).abs() / length;
                let mut step = length * (1.0 + 2.0 * (grade / 0.08).powi(2));
                if river && !wet {
                    step += CROSSING;
                }
                let (cost, next_index) = (best[here] + step, index(next));
                if cost < best[next_index] {
                    best[next_index] = cost;
                    came[next_index] = here;
                    open.push((order(cost + left(next)), next_index));
                }
            }
        }
    }
    None
}
