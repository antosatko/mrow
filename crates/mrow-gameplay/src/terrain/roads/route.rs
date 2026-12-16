//! Routing a road between two sites: an A* search over a coarse grid in a
//! box around them. Gentle grades are cheap and steep ones dear, the sea,
//! lakes, and other places' pads are off limits, and rivers may only be
//! crossed (each crossing costs as much as a long detour, so roads cross
//! seldom and straight across), never followed along their banks. The
//! search knows the road's heading: it turns at most 45 degrees at a time
//! and runs straight between turns, so even a hairpin is a wide sweep, and
//! turning is dear outside forests, where the open view invites speed.
//! Switchbacks are left to wooded hillsides. A road leaves and reaches a
//! place along one of its driveways (`Site::entrances`), whichever pair
//! makes the cheapest road.

use std::{cmp::Ordering, collections::BinaryHeap};

use bevy::prelude::*;

use super::{MAX_LENGTH, ROUTE_MARGIN};
use crate::terrain::{
    Site, TerrainHeight, WATER_LEVEL,
    sites::{Entrance, PAD_BLEND},
};

/// How far past a place's edge a driveway runs straight before the road may
/// turn, and how far from that edge the rest of the road keeps.
const DRIVEWAY: f32 = 40.0;
const SITE_CLEAR: f32 = 18.0;
/// Grid spacing, in metres.
const STEP: f32 = 16.0;
/// How far from a lake's shore roads keep.
const LAKE_CLEAR: f32 = 35.0;
/// Extra cost of crossing a river, in metres of road.
const CROSSING: f32 = 350.0;
/// Grade that costs twice as much as flat road.
const GRADE: f32 = 0.08;
/// Straight steps the road runs after a 45 degree turn before the next.
const STRAIGHT: u8 = 2;
/// Cost of a 45 degree turn, in metres of road: in the open, then in forest.
const TURN: (f32, f32) = (90.0, 12.0);
/// The eight headings, in turning order.
const HEADINGS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
/// Search states per grid point: heading, and straight steps since the
/// last turn (0 to `STRAIGHT`).
const STATES: usize = 8 * (STRAIGHT as usize + 1);

/// What the router knows about one grid point.
#[derive(Clone, Copy)]
struct Spot {
    ground: f32,
    blocked: bool,
    /// In a river's channel.
    river: bool,
    /// On a river's bank, where a road should not run along.
    bank: bool,
    /// Cost of a 45 degree turn here.
    turn: f32,
}

/// An open node: estimated total cost, then index.
#[derive(PartialEq)]
struct Open(f32, usize);

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A way between two places: a driveway at each end, and the open run
/// between their outer ends.
pub(super) struct Route {
    pub leave: [Vec2; 2],
    pub run: Vec<Vec2>,
    pub arrive: [Vec2; 2],
}

/// The outer end of a driveway of `site`.
fn gate(site: &Site, entrance: &Entrance) -> Vec2 {
    let depth = (entrance.inner - site.center).dot(entrance.out);
    entrance.inner + entrance.out * (site.radius() + DRIVEWAY - depth)
}

/// A driveway from its inner end to the place's edge.
fn driveway(site: &Site, entrance: &Entrance) -> [Vec2; 2] {
    [
        entrance.inner,
        gate(site, entrance) - entrance.out * DRIVEWAY,
    ]
}

/// The route from `from` to `to`, or `None` if there is none inside the
/// search box.
pub(super) fn route(height: &TerrainHeight, from: &Site, to: &Site) -> Option<Route> {
    if from.center.distance(to.center) > MAX_LENGTH {
        return None;
    }
    let low = from.center.min(to.center) - Vec2::splat(ROUTE_MARGIN);
    let high = from.center.max(to.center) + Vec2::splat(ROUTE_MARGIN);
    let size = ((high - low) / STEP).ceil().as_uvec2() + 1;
    let (w, h) = (size.x as usize, size.y as usize);
    let at = |index: usize| low + Vec2::new((index % w) as f32, (index / w) as f32) * STEP;
    let index_of = |point: Vec2| {
        let cell = ((point - low) / STEP).round().as_uvec2();
        cell.y as usize * w + cell.x as usize
    };
    // Other places' pads near the route, kept off.
    let pads: Vec<Site> = (-3..=3)
        .flat_map(|x| (-3..=3).map(move |z| IVec2::new(x, z)))
        .filter_map(|offset| {
            let region =
                crate::terrain::SiteMap::region_of((from.center + to.center) / 2.0) + offset;
            height.site_in_region(region)
        })
        .filter(|site| site.center != from.center && site.center != to.center)
        .collect();

    let mut spots: Vec<Option<Spot>> = vec![None; w * h];
    let mut spot = |index: usize| -> Spot {
        *spots[index].get_or_insert_with(|| {
            let point = at(index);
            let ground = height.river_base(point);
            let water = height.water(point);
            let pad = pads
                .iter()
                .any(|site| site.center.distance(point) < site.radius() + PAD_BLEND * 0.5)
                || [from, to]
                    .iter()
                    .any(|site| site.center.distance(point) < site.radius() + SITE_CLEAR);
            let forest = height.biomes.weights(point.x, point.y)[crate::terrain::Biome::FOREST];
            Spot {
                turn: TURN.0 + (TURN.1 - TURN.0) * crate::terrain::smoothstep(0.3, 0.7, forest),
                ground,
                blocked: ground < WATER_LEVEL + 1.5 || water.lake < LAKE_CLEAR || pad,
                river: water.outside < 1.0,
                bank: water.outside < 14.0,
            }
        })
    };

    // Each driveway's outer end: its grid cell, and the driveway.
    let gates = |site: &Site| -> Vec<(usize, Entrance)> {
        site.entrances()
            .into_iter()
            .map(|entrance| (index_of(gate(site, &entrance)), entrance))
            .collect()
    };
    let (starts, goals) = (gates(from), gates(to));
    let left = |cell: usize| {
        goals
            .iter()
            .map(|(goal, _)| at(cell).distance(at(*goal)))
            .fold(f32::INFINITY, f32::min)
    };
    // Whether `heading` runs along a driveway, to the nearest 45 degrees.
    let along = |heading: usize, way: Vec2| {
        let (dx, dz) = HEADINGS[heading];
        Vec2::new(dx as f32, dz as f32).normalize().dot(way) > 0.9
    };
    let state = |cell: usize, heading: usize, run: u8| {
        cell * STATES + heading * (STRAIGHT as usize + 1) + run as usize
    };
    let mut cost = vec![f32::INFINITY; w * h * STATES];
    let mut came = vec![usize::MAX; w * h * STATES];
    let mut open = BinaryHeap::new();
    for (start, entrance) in &starts {
        for heading in (0..8).filter(|&heading| along(heading, entrance.out)) {
            let first = state(*start, heading, 0);
            cost[first] = 0.0;
            open.push(Open(left(*start), first));
        }
    }
    while let Some(Open(estimate, current)) = open.pop() {
        let cell = current / STATES;
        let heading = current % STATES / (STRAIGHT as usize + 1);
        let run = (current % (STRAIGHT as usize + 1)) as u8;
        if estimate - left(cell) > cost[current] + 1e-3 {
            continue;
        }
        let arrived = goals
            .iter()
            .find(|(goal, entrance)| *goal == cell && along(heading, -entrance.out));
        if let Some((_, arrival)) = arrived
            && run == STRAIGHT
        {
            let mut cells = vec![cell];
            let mut node = current;
            while came[node] != usize::MAX {
                node = came[node];
                cells.push(node / STATES);
            }
            cells.reverse();
            let (_, departure) = starts.iter().find(|(start, _)| *start == cells[0])?;
            // The gates stand in for the cells nearest them; the next cell
            // in is dropped too, so the step off the grid is no kink.
            let mut run = vec![gate(from, departure)];
            if cells.len() > 4 {
                run.extend(cells[2..cells.len() - 2].iter().map(|&cell| at(cell)));
            }
            run.push(gate(to, arrival));
            let mut arrive = driveway(to, arrival);
            arrive.reverse();
            return Some(Route {
                leave: driveway(from, departure),
                run,
                arrive,
            });
        }
        let here = spot(cell);
        let (x, z) = ((cell % w) as i32, (cell / w) as i32);
        for turn in [-1i32, 0, 1] {
            if turn != 0 && run < STRAIGHT {
                continue;
            }
            let next_heading = (heading as i32 + turn).rem_euclid(8) as usize;
            let (dx, dz) = HEADINGS[next_heading];
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                continue;
            }
            let next = nz as usize * w + nx as usize;
            let there = spot(next);
            if there.blocked && goals.iter().all(|(goal, _)| *goal != next) {
                continue;
            }
            let length = STEP * Vec2::new(dx as f32, dz as f32).length();
            let grade = (there.ground - here.ground).abs() / length;
            let mut step = length * (1.0 + 2.0 * (grade / GRADE).powi(2));
            if turn != 0 {
                step += (here.turn + there.turn) * 0.5;
            }
            if there.river {
                step += length * 4.0;
                if !here.river {
                    step += CROSSING;
                }
            } else if there.bank {
                step += length * 2.0;
            }
            let next_run = if turn == 0 {
                (run + 1).min(STRAIGHT)
            } else {
                0
            };
            let next_state = state(next, next_heading, next_run);
            let total = cost[current] + step;
            if total < cost[next_state] {
                cost[next_state] = total;
                came[next_state] = current;
                open.push(Open(total + left(next), next_state));
            }
        }
    }
    None
}
