//! The way of a line between two stations: an A* search over the lattice
//! that carries the height of the rails along. They only climb as a train
//! can, so wherever the land does not go along, the search knows how deep a
//! cut or how high a bank it takes, and that far enough up or down it is a
//! viaduct or a tunnel. All of these are dear, so a line goes a long way
//! round to stay on the land. It turns little at a time, and runs straight
//! between turns.

use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::prelude::*;

use super::{
    MARGIN, Stop,
    land::{Lattice, Lie, STEP, View, point_of},
};
use crate::terrain::TerrainHeight;

/// The headings a line may take, in turning order, as steps on the lattice:
/// from 64 to 91 m, with 18 to 27 degrees between them.
pub(super) const HEADINGS: [IVec2; 16] = [
    IVec2::new(2, 0),
    IVec2::new(2, 1),
    IVec2::new(2, 2),
    IVec2::new(1, 2),
    IVec2::new(0, 2),
    IVec2::new(-1, 2),
    IVec2::new(-2, 2),
    IVec2::new(-2, 1),
    IVec2::new(-2, 0),
    IVec2::new(-2, -1),
    IVec2::new(-2, -2),
    IVec2::new(-1, -2),
    IVec2::new(0, -2),
    IVec2::new(1, -2),
    IVec2::new(2, -2),
    IVec2::new(2, -1),
];
/// Per heading, whether the line has run straight since its last turn.
const STATES: usize = HEADINGS.len() * 2;
/// Cost of a turn, in metres of track.
const TURN: f32 = 45.0;
/// The grade the search climbs at, a little under the steepest.
const GRADE: f32 = 0.024;
/// How far off the land the rails may lie for nothing, the cost per metre
/// of track of each square metre more, and of a viaduct and a tunnel.
const SLACK: f32 = 1.5;
const EARTH: f32 = 0.09;
const VIADUCT: f32 = 8.0;
const TUNNEL: f32 = 11.0;
/// Cost per metre of a bridge over a river, and of coming to one.
const RIVER: f32 = 5.0;
const CROSSING: f32 = 200.0;
/// Cost per metre of a viaduct over a lake or the sea.
const SEA: f32 = 13.0;
/// The most a line may cost per metre between its stations.
const WORTH: f32 = 4.0;
/// What each metre the rails miss the far station's height by costs.
const MISSED: f32 = 90.0;
/// How much the search prefers to get nearer: over 1 it is quicker, and its
/// way up to that much dearer than the best.
const EAGER: f32 = 1.25;
/// States looked at before giving up.
const MOST: usize = 600_000;

/// The points of the way from the end of `from` to the start of `to`, those
/// included, or `None` if there is none.
pub(super) fn route(
    lattice: &Lattice,
    from: &Stop,
    to: &Stop,
    height: &TerrainHeight,
) -> Option<Vec<Vec2>> {
    let (start, goal) = (from.gate(true), to.gate(false));
    let margin = (MARGIN / STEP) as i32;
    let (low, high) = (start.min(goal) - margin, start.max(goal) + margin);
    let size = high - low + 1;
    let mut land = View::new(lattice, height, low, high);
    let index = |cell: IVec2| {
        let cell = cell - low;
        (cell.y * size.x + cell.x) as usize
    };
    let cell_at = |state: usize| {
        let cell = (state / STATES) as i32;
        low + IVec2::new(cell % size.x, cell / size.x)
    };
    let left = |cell: IVec2| (cell - goal).as_vec2().length() * STEP * EAGER;
    // Whole centimetres, which order in the heap.
    let order = |cost: f32| Reverse((cost * 100.0) as u32);

    let most = WORTH * (goal - start).as_vec2().length() * STEP + 1500.0;
    let count = (size.x * size.y) as usize * STATES;
    let mut cost = vec![f32::INFINITY; count];
    let mut came = vec![u32::MAX; count];
    let mut rails = vec![0.0f32; count];
    let mut done = vec![false; count];
    let first = index(start) * STATES + from.heading * 2;
    cost[first] = 0.0;
    rails[first] = from.middle.y;
    let mut open = BinaryHeap::from([(order(left(start)), first)]);
    let mut looked = 0;
    while let Some((_, here)) = open.pop() {
        if std::mem::replace(&mut done[here], true) {
            continue;
        }
        let cell = cell_at(here);
        let (heading, straight) = (here % STATES / 2, here % 2 == 1);
        if cell == goal && heading == to.heading {
            let mut cells = vec![point_of(cell)];
            let mut node = came[here];
            while node != u32::MAX {
                cells.push(point_of(cell_at(node as usize)));
                node = came[node as usize];
            }
            cells.reverse();
            return Some(cells);
        }
        looked += 1;
        if looked > MOST {
            return None;
        }
        for turn in [0, 1, HEADINGS.len() - 1] {
            if turn != 0 && !straight {
                continue;
            }
            let heading = (heading + turn) % HEADINGS.len();
            let step = HEADINGS[heading];
            let next = cell + step;
            if next.cmplt(low).any() || next.cmpgt(high).any() {
                continue;
            }
            let length = step.as_vec2().length() * STEP;
            let mut total = cost[here] + if turn == 0 { 0.0 } else { TURN };
            let mut level = rails[here];
            let mut blocked = false;
            for at in [cell + step / 2, next] {
                let spot = land.at(at);
                blocked |= spot.lie == Lie::Built;
                let rise = GRADE * length / 2.0;
                level += (spot.ground - level).clamp(-rise, rise);
                total += match spot.lie {
                    Lie::River => length / 2.0 * RIVER + CROSSING / 2.0,
                    Lie::Water => length / 2.0 * SEA,
                    _ => 0.0,
                };
                total += length / 2.0 * (1.0 + earthworks(level - spot.ground));
            }
            if blocked || total > most {
                continue;
            }
            if next == goal {
                total += (level - to.middle.y).abs() * MISSED;
            }
            let state = index(next) * STATES + heading * 2 + usize::from(turn == 0);
            if total < cost[state] {
                cost[state] = total;
                came[state] = here as u32;
                rails[state] = level;
                open.push((order(total + left(next)), state));
            }
        }
    }
    None
}

/// What a metre of track costs for lying `above` the land, or under it.
fn earthworks(above: f32) -> f32 {
    let moved = (above.abs() - SLACK).max(0.0);
    (EARTH * moved * moved).min(if above > 0.0 { VIADUCT } else { TUNNEL })
}
