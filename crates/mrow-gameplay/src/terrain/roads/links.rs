//! Roads out of hill towns by the ways out that no road between places uses
//! (`RoadMap::road`), so no main street just ends. Each goes to a place
//! nearby, best of all one that only one road reaches, which turns that
//! place's dead end into a way through; failing that it meets another road
//! in a junction and closes a loop. A link never crosses a road on its way,
//! and keeps to the land nearer its own town than any other.

use std::{
    collections::HashSet,
    sync::{Arc, PoisonError},
};

use bevy::prelude::*;

use super::{
    INFLUENCE, Placed, RAILED, Road, RoadMap, RoadPoint, ordered, pairs_near, profile, railings,
    route::{self, Door, Plan},
    sites_within,
};
use crate::terrain::{SiteMap, TerrainHeight, TownMap, sites::PAD_BLEND};

/// How far from its town's centre a link may go, along each axis, in metres.
pub(super) const REACH: f32 = 1300.0;
/// What ending at a place that already has a way through costs, and ending
/// on another road, in metres of road.
const SERVED: f32 = 600.0;
const JUNCTION: f32 = 1500.0;
/// How far from other roads a link keeps.
const CLEAR: f32 = 28.0;
/// Length of the straight run into a junction.
const APPROACH: f32 = 46.0;
/// Road points (4 m apart) between places junctions are tried at, without
/// one near a road's end, and without a bridge or canal around one.
const EVERY: usize = 8;
const END_CLEAR: usize = 24;
const AROUND: usize = 10;
/// Steepest a road may be at a junction.
const LEVEL: f32 = 0.05;
/// Metres without a junction past a town's rim, and around a ramp truck.
const RIM_CLEAR: f32 = 170.0;
const RAMP_CLEAR: f32 = 70.0;
/// How near a driveway's inner end a road that uses it starts.
const USES: f32 = 6.0;

/// A road out of a hill town, which it starts at.
pub(super) struct Link {
    pub road: Arc<Road>,
    /// The place it leads to, and the way there, which goes on along another
    /// road if it ends on one.
    pub to: Placed,
    pub way: Vec<RoadPoint>,
}

/// A road between two places, as a link may meet it.
struct Met {
    ends: [Placed; 2],
    road: Arc<Road>,
}

/// What a door of the search stands for: a place, or a road and its point.
enum Target {
    Place(Placed),
    Road(usize, usize),
}

impl RoadMap {
    /// The links out of `town`. Cached; whoever asks first finds them.
    pub(super) fn links(&self, town: &Placed, height: &TerrainHeight) -> Arc<[Link]> {
        let known = self
            .links
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&town.0)
            .cloned();
        let answer = known.unwrap_or_else(|| {
            let mut links = self.links.write().unwrap_or_else(PoisonError::into_inner);
            links.entry(town.0).or_default().clone()
        });
        answer
            .get_or_init(|| self.lay_links(town, height).into())
            .clone()
    }

    fn lay_links(&self, town: &Placed, height: &TerrainHeight) -> Vec<Link> {
        let center = town.1.center;
        let (low, high) = (center - REACH, center + REACH);
        let met: Vec<Met> = pairs_near(low, high, height)
            .into_iter()
            .filter_map(|(a, b)| {
                let road = self.road(&a, &b, height)?;
                let (a, b) = ordered(&a, &b);
                Some(Met {
                    ends: [*a, *b],
                    road,
                })
            })
            .collect();
        let others: Vec<Vec2> = towns_near(low - REACH, high + REACH, height)
            .map(|other| other.1.center)
            .filter(|other| *other != center)
            .collect();
        let own_land = |at: Vec2| {
            let away = at.distance_squared(center);
            others.iter().all(|other| other.distance_squared(at) > away)
        };
        let places: Vec<Placed> = sites_within(height, center, REACH * 1.5);

        let mut links: Vec<Link> = Vec::new();
        for gate in height.entrances(&town.1) {
            let roads: Vec<Arc<Road>> = (met.iter().map(|met| met.road.clone()))
                .chain(links.iter().map(|link| link.road.clone()))
                .collect();
            let used = |inner: Vec2| {
                roads
                    .iter()
                    .flat_map(|road| [road.points.first(), road.points.last()])
                    .flatten()
                    .any(|end| end.position.distance(inner) < USES)
            };
            if used(gate.inner) {
                continue;
            }
            let mut doors = Vec::new();
            let mut targets = Vec::new();
            for place in &places {
                if place.0 == town.0 || !own_land(place.1.center) {
                    continue;
                }
                let (taken, free): (Vec<_>, Vec<_>) =
                    (height.entrances(&place.1).into_iter()).partition(|door| used(door.inner));
                for entrance in free {
                    let cost = if taken.len() < 2 { 0.0 } else { SERVED };
                    doors.push(Door::of(&place.1, &entrance, cost));
                    targets.push(Target::Place(*place));
                }
            }
            for (index, met) in met.iter().enumerate() {
                for (i, side) in junctions(&met.road) {
                    let at = met.road.points[i].position;
                    let clear = places.iter().all(|(_, place)| {
                        place.center.distance(at) > place.radius() + PAD_BLEND + APPROACH
                    });
                    if !clear || at.distance(center) < town.1.radius() + RIM_CLEAR {
                        continue;
                    }
                    doors.push(Door {
                        inner: at,
                        edge: at + side * (APPROACH * 0.5),
                        gate: at + side * APPROACH,
                        out: side,
                        cost: JUNCTION,
                    });
                    targets.push(Target::Road(index, i));
                }
            }
            let built: HashSet<IVec2> = roads
                .iter()
                .flat_map(|road| road.points.iter().step_by(2))
                .flat_map(|point| near_cells(point.position))
                .collect();
            let plan = Plan {
                low,
                high,
                starts: &[Door::of(&town.1, &gate, 0.0)],
                goals: &doors,
                blocked: &|at| built.contains(&cell_of(at)) || !own_land(at),
            };
            let Some((goal, route)) = route::search(height, &plan) else {
                continue;
            };
            let (mut road, to, onward) = match &targets[goal] {
                Target::Place(to) => {
                    let road = profile::profile(height, &route, &[&town.1, &to.1], None);
                    (road, *to, Vec::new())
                }
                Target::Road(index, i) => {
                    let Met { ends, road: host } = &met[*index];
                    let meet = host.points[*i];
                    let road = profile::profile(height, &route, &[&town.1], Some(meet));
                    // On to the end of that road that is not this town.
                    if ends[1].0 == town.0 {
                        let back = host.points[..*i].iter().rev().copied().collect();
                        (road, ends[0], back)
                    } else {
                        (road, ends[1], host.points[i + 1..].to_vec())
                    }
                }
            };
            road.rails = railings::wanted(
                &road.points,
                &[&town.1, &to.1],
                height,
                RAILED,
                railings::BEND,
            );
            links.push(Link {
                way: [&road.points[..], &onward].concat(),
                road: Arc::new(road),
                to,
            });
        }
        links
    }
}

/// The links that may come within reach of the square from `low` to `high`,
/// by the town they start at.
pub(super) fn links_near(
    roads: &RoadMap,
    low: Vec2,
    high: Vec2,
    height: &TerrainHeight,
) -> Vec<(Placed, Arc<[Link]>)> {
    let reach = REACH + INFLUENCE;
    towns_near(low - reach, high + reach, height)
        .map(|town| (town, roads.links(&town, height)))
        .collect()
}

/// The hill towns centred in the square from `low` to `high`, in a fixed
/// order.
pub(super) fn towns_near(
    low: Vec2,
    high: Vec2,
    height: &TerrainHeight,
) -> impl Iterator<Item = Placed> {
    let (first, last) = (TownMap::cell_of(low), TownMap::cell_of(high));
    (first.x..=last.x)
        .flat_map(move |x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
        .filter_map(|cell| height.town_in_cell(cell))
        .map(|town| (SiteMap::region_of(town.site.center), town.site))
        .filter(move |(_, site)| site.center.cmpge(low).all() && site.center.cmple(high).all())
}

/// Where another road may meet `road`: the point, and the side it comes
/// from.
fn junctions(road: &Road) -> impl Iterator<Item = (usize, Vec2)> {
    let points = &road.points;
    let ramp = road.ramp().map(|ramp| ramp.foot.xz());
    (END_CLEAR..points.len().saturating_sub(END_CLEAR))
        .step_by(EVERY)
        .filter(move |&i| {
            let around = &points[i - AROUND..=i + AROUND];
            let rise = points[i + 3].height - points[i - 3].height;
            let run = points[i + 3].position.distance(points[i - 3].position);
            around.iter().all(|p| !p.bridge && p.canal == 0.0)
                && rise.abs() < LEVEL * run
                && ramp.is_none_or(|foot| foot.distance(points[i].position) > RAMP_CLEAR)
        })
        .flat_map(|i| {
            let right = railings::right(points, i);
            [(i, right), (i, -right)]
        })
}

/// Side of the cells that tell whether a point is near a road, in metres.
const CELL: f32 = 8.0;

fn cell_of(at: Vec2) -> IVec2 {
    (at / CELL).floor().as_ivec2()
}

/// The cells within `CLEAR` of a point.
fn near_cells(at: Vec2) -> impl Iterator<Item = IVec2> {
    let cells = (CLEAR / CELL).ceil() as i32;
    let middle = cell_of(at);
    (-cells..=cells)
        .flat_map(move |x| (-cells..=cells).map(move |z| middle + IVec2::new(x, z)))
        .filter(move |cell| ((cell.as_vec2() + 0.5) * CELL).distance(at) < CLEAR)
}
