//! Routing a road between two sites: an A* search over a coarse grid in a
//! box around them. Gentle grades are cheap and steep ones dear, the sea,
//! lakes, and other places' pads are off limits, and rivers may only be
//! crossed (each crossing costs as much as a long detour, so roads cross
//! seldom and straight across), never followed along their banks. The
//! search knows the road's heading: it turns at most 45 degrees at a time
//! and runs straight between turns, so even a hairpin is a wide sweep, and
//! turning is dear outside forests, where the open view invites speed.
//! Switchbacks are left to wooded hillsides. A road leaves and reaches a
//! place along one of its driveways (`Site::entrances`), if it can by the
//! one `assigned` to it. `links.rs` searches for roads out of towns
//! here too.

use std::{
    cmp::Ordering,
    collections::{BinaryHeap, HashMap},
};

use bevy::prelude::*;

use super::{MAX_LENGTH, assigned, margin};
use crate::terrain::{Site, SiteKind, SiteMap, TerrainHeight, WATER_LEVEL, sites::Entrance};

/// How far past a place's edge a driveway runs straight before the road may
/// turn, and how far from that edge the rest of the road keeps.
const DRIVEWAY: f32 = 40.0;
const SITE_CLEAR: f32 = 20.0;
/// Turning more than this between any two points of a route is a circle, in
/// radians.
const CIRCLE: f32 = 5.0;
/// Cost of using a driveway meant for another road, in metres of road.
const OTHER_DOOR: f32 = 500.0;
/// Cost of turning close by a place instead of past the driveway.
const SOONER: f32 = 300.0;
/// Grid spacing, in metres.
const STEP: f32 = 16.0;
/// How far from a lake's shore roads keep.
const LAKE_CLEAR: f32 = 35.0;
/// Extra cost of crossing a river, in metres of road.
const CROSSING: f32 = 350.0;
/// How near a point to avoid is too near, in metres, and what a metre there
/// costs on top.
const AVOID: (f32, f32) = (30.0, 8.0);
/// How near a railway is too near, in metres, and what a metre of road there
/// costs on top where it heads across the track on dry ground, and where it
/// runs more along it or by a river, whose bridge would start on the rails: it
/// is best crossed once and square. `SQUARE` is the sine of the least angle
/// that is across, which one of the eight headings always passes. A turn
/// there costs more too, and a metre in a station's yard far more.
const RAILS: f32 = 26.0;
const ACROSS: f32 = 6.0;
const ALONG: f32 = 45.0;
const SQUARE: f32 = 0.9;
const RAILS_TURN: f32 = 400.0;
const YARD: f32 = 60.0;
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
    /// Near a point to avoid.
    avoid: bool,
    /// Which way a railway close by runs.
    rails: Option<Vec2>,
    /// In a station's yard.
    yard: bool,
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

impl Route {
    /// Whether it goes round in a circle on its way: where water or a slope
    /// leaves no room to turn at once, the search may make the turn the long
    /// way round, across its own start.
    pub fn loops(&self) -> bool {
        let points: Vec<Vec2> = (self.leave.iter())
            .chain(&self.run)
            .chain(&self.arrive)
            .copied()
            .collect();
        let ways: Vec<Vec2> = (points.windows(2))
            .map(|pair| pair[1] - pair[0])
            .filter(|way| way.length_squared() > 1.0)
            .collect();
        let (mut turned, mut least, mut most) = (0.0f32, 0.0f32, 0.0f32);
        for pair in ways.windows(2) {
            turned += pair[0].angle_to(pair[1]);
            least = least.min(turned);
            most = most.max(turned);
        }
        most - least > CIRCLE
    }
}

/// Where a road may start or end: straight from `inner` by `edge` to `gate`,
/// where it is free to turn.
#[derive(Clone, Copy)]
pub(super) struct Door {
    pub inner: Vec2,
    pub edge: Vec2,
    pub gate: Vec2,
    /// Unit vector from `inner` to `gate`.
    pub out: Vec2,
    /// What using it costs, in metres of road.
    pub cost: f32,
}

impl Door {
    /// The same door with its gate close by, so the road may turn sooner.
    pub fn near(self) -> Self {
        Self {
            gate: self.edge + self.out * (DRIVEWAY * 0.25),
            ..self
        }
    }

    /// Both ways to use it: turning past the whole driveway, or for `SOONER`
    /// more close by, where the land ahead leaves no room.
    pub fn either(self) -> [Self; 2] {
        let near = self.near();
        [
            self,
            Self {
                cost: near.cost + SOONER,
                ..near
            },
        ]
    }

    /// The driveway of `site` at `entrance`.
    pub fn of(site: &Site, entrance: &Entrance, cost: f32) -> Self {
        let depth = (entrance.inner - site.center).dot(entrance.out);
        let edge = entrance.inner + entrance.out * (site.radius() - depth);
        Self {
            inner: entrance.inner,
            edge,
            gate: edge + entrance.out * DRIVEWAY,
            out: entrance.out,
            cost,
        }
    }
}

/// What to search: the cheapest way from any of `starts` to any of `goals`
/// inside the box from `low` to `high`, off `blocked` ground.
pub(super) struct Plan<'a> {
    pub low: Vec2,
    pub high: Vec2,
    pub starts: &'a [Door],
    pub goals: &'a [Door],
    pub blocked: &'a dyn Fn(Vec2) -> bool,
    /// Points best kept away from.
    pub avoid: &'a [Vec2],
}

/// The route from `from` to `to`, best away from `avoid`, or `None` if there
/// is none inside the search box.
pub(super) fn route(
    height: &TerrainHeight,
    from: &Site,
    to: &Site,
    avoid: &[Vec2],
) -> Option<Route> {
    if from.center.distance(to.center) > MAX_LENGTH {
        return None;
    }
    let doors = |site: &Site, other: &Site| -> Vec<Door> {
        let entrances = height.entrances(site);
        // `links.rs` sees to the ways out of a town that are left.
        let best = (site.kind != SiteKind::Town).then(|| assigned(height, site, other, &entrances));
        (entrances.iter().enumerate())
            .flat_map(|(i, entrance)| {
                let cost = if best.is_none_or(|best| best == i) {
                    0.0
                } else {
                    OTHER_DOOR
                };
                Door::of(site, entrance, cost).either()
            })
            .collect()
    };
    let find = |starts: &[Door], goals: &[Door]| {
        let plan = Plan {
            low: from.center.min(to.center) - Vec2::splat(margin(from, to)),
            high: from.center.max(to.center) + Vec2::splat(margin(from, to)),
            starts,
            goals,
            blocked: &|_| false,
            avoid,
        };
        search(height, &plan).map(|(_, route)| route)
    };
    let (starts, goals) = (doors(from, to), doors(to, from));
    let route = find(&starts, &goals)?;
    if !route.loops() {
        return Some(route);
    }
    let near = |doors: Vec<Door>| doors.into_iter().map(Door::near).collect::<Vec<_>>();
    find(&near(starts), &near(goals)).filter(|route| !route.loops())
}

/// The cheapest way `plan` allows, and the index of the goal it reaches.
pub(super) fn search(height: &TerrainHeight, plan: &Plan) -> Option<(usize, Route)> {
    let &Plan {
        low,
        high,
        starts,
        goals,
        blocked,
        avoid,
    } = plan;
    let size = ((high - low) / STEP).ceil().as_uvec2() + 1;
    let (w, h) = (size.x as usize, size.y as usize);
    let at = |index: usize| low + Vec2::new((index % w) as f32, (index / w) as f32) * STEP;
    let cell_of = |door: &Door| {
        let cell = ((door.gate - low) / STEP).round();
        (cell.cmpge(Vec2::ZERO).all() && cell.x < w as f32 && cell.y < h as f32)
            .then(|| cell.y as usize * w + cell.x as usize)
    };
    // The places near the route, kept off.
    let middle = SiteMap::region_of((low + high) / 2.0);
    let pads: Vec<Site> = (-4..=4)
        .flat_map(|x| (-4..=4).map(move |z| middle + IVec2::new(x, z)))
        .filter_map(|region| height.site_in_region(region))
        .collect();

    let mut spots: Vec<Option<Spot>> = vec![None; w * h];
    let mut spot = |index: usize| -> Spot {
        *spots[index].get_or_insert_with(|| {
            let point = at(index);
            let (ground, forest) = height.route_base(point);
            let water = height.water(point);
            let pad = pads
                .iter()
                .any(|site| site.center.distance(point) < site.radius() + SITE_CLEAR);
            Spot {
                turn: TURN.0 + (TURN.1 - TURN.0) * crate::terrain::smoothstep(0.3, 0.7, forest),
                ground,
                blocked: ground < WATER_LEVEL + 1.5
                    || water.lake < LAKE_CLEAR
                    || pad
                    || blocked(point),
                river: water.outside < 1.0,
                bank: water.outside < 14.0,
                rails: height.railways.heading(point, RAILS, height),
                yard: height.railways.in_yard(point, height),
                avoid: avoid.iter().any(|to| to.distance(point) < AVOID.0),
            }
        })
    };

    let mut arrivals: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, goal) in goals.iter().enumerate() {
        if let Some(cell) = cell_of(goal) {
            arrivals.entry(cell).or_default().push(index);
        }
    }
    // The least a way from a cell to any goal can cost.
    let mut least = vec![f32::NAN; w * h];
    let mut left = |cell: usize| {
        if least[cell].is_nan() {
            least[cell] = (goals.iter())
                .map(|goal| at(cell).distance(goal.gate) - STEP + goal.cost)
                .fold(f32::INFINITY, f32::min);
        }
        least[cell]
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
    for start in starts {
        let Some(cell) = cell_of(start) else {
            continue;
        };
        for heading in (0..8).filter(|&heading| along(heading, start.out)) {
            let first = state(cell, heading, 0);
            cost[first] = start.cost;
            open.push(Open(start.cost + left(cell), first));
        }
    }
    // The cheapest arrival yet: its cost, its state, and the goal.
    let mut arrived: Option<(f32, usize, usize)> = None;
    while let Some(Open(estimate, current)) = open.pop() {
        if arrived.is_some_and(|(best, ..)| estimate >= best) {
            break;
        }
        let cell = current / STATES;
        let heading = current % STATES / (STRAIGHT as usize + 1);
        let run = (current % (STRAIGHT as usize + 1)) as u8;
        if estimate - left(cell) > cost[current] + 1e-2 {
            continue;
        }
        if run == STRAIGHT {
            for &goal in arrivals.get(&cell).into_iter().flatten() {
                let total = cost[current] + goals[goal].cost;
                if along(heading, -goals[goal].out) && arrived.is_none_or(|(best, ..)| total < best)
                {
                    arrived = Some((total, current, goal));
                }
            }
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
            if there.blocked && !arrivals.contains_key(&next) {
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
            if there.yard {
                step += length * YARD;
            } else if let Some(rails) = there.rails {
                let across = Vec2::new(dx as f32, dz as f32).normalize().perp_dot(rails);
                let clear = across.abs() > SQUARE && !there.river && !there.bank;
                step += length * if clear { ACROSS } else { ALONG };
                if turn != 0 {
                    step += RAILS_TURN;
                }
            }
            if there.avoid {
                step += length * AVOID.1;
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
    let (_, mut node, goal) = arrived?;
    let mut cells = vec![node / STATES];
    while came[node] != usize::MAX {
        node = came[node];
        cells.push(node / STATES);
    }
    cells.reverse();
    let start = (starts.iter()).find(|start| cell_of(start) == Some(cells[0]))?;
    let end = &goals[goal];
    // The gates stand in for the cells nearest them; the next cell
    // in is dropped too, so the step off the grid is no kink.
    let mut run = vec![start.gate];
    if cells.len() > 4 {
        run.extend(cells[2..cells.len() - 2].iter().map(|&cell| at(cell)));
    }
    run.push(end.gate);
    let route = Route {
        leave: [start.inner, start.edge],
        run,
        arrive: [end.edge, end.inner],
    };
    Some((goal, route))
}
