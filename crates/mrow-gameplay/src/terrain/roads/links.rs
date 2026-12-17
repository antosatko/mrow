//! Roads out of places by the ways out that no road between places uses
//! (`RoadMap::road`), so no main street just ends and roads run through.
//!
//! A hill town's go to a place nearby, best of all one that only one road
//! reaches; failing that they meet another road in a junction and close a
//! loop. Any other place whose roads all come in on one side gets a link out
//! of the other, that loops around to a road nearby. A link never crosses a
//! road on its way. It keeps to the land nearer its own town than any other
//! town, or nearer its own place than any other place, so links need not know
//! of each other; only those of places look at those of towns.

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
use crate::terrain::{
    SiteKind, SiteMap, TerrainHeight, TownMap,
    sites::{Entrance, PAD_BLEND},
};

/// How far from its town's centre a link may go, along each axis, in metres.
pub(super) const REACH: f32 = 1300.0;
/// The same for a place that is no town.
const PLACE_REACH: f32 = 520.0;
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
/// Metres without a junction past a hill town's rim, and around a ramp truck.
const RIM_CLEAR: f32 = 170.0;
const RAMP_CLEAR: f32 = 70.0;
/// How often to look for a way with fewer than `BANKS` points on a high bank.
const TRIES: usize = 3;
const BANKS: usize = 4;
/// How near a driveway's inner end a road that uses it starts.
const USES: f32 = 6.0;

/// A road out of a hill town or another place, which it starts at.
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
    /// The links out of `home`. Cached; whoever asks first finds them.
    pub(super) fn links(&self, home: &Placed, height: &TerrainHeight) -> Arc<[Link]> {
        let known = self
            .links
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&home.0)
            .cloned();
        let answer = known.unwrap_or_else(|| {
            let mut links = self.links.write().unwrap_or_else(PoisonError::into_inner);
            links.entry(home.0).or_default().clone()
        });
        answer
            .get_or_init(|| self.lay_links(home, height).into())
            .clone()
    }

    fn lay_links(&self, home: &Placed, height: &TerrainHeight) -> Vec<Link> {
        let center = home.1.center;
        let town = home.1.kind == SiteKind::HillTown;
        let reach = if town { REACH } else { PLACE_REACH };
        let (low, high) = (center - reach, center + reach);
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
        if met.is_empty() {
            return Vec::new();
        }
        let places: Vec<Placed> = sites_within(height, center, reach * 2.0);
        // Those of hill towns are laid first.
        let laid: Vec<Arc<Road>> = if town {
            Vec::new()
        } else {
            let around = REACH + INFLUENCE;
            towns_near(low - around, high + around, height)
                .flat_map(|town| {
                    let links = self.links(&town, height);
                    let roads: Vec<_> = links.iter().map(|link| link.road.clone()).collect();
                    roads
                })
                .collect()
        };
        let others: Vec<Vec2> = if town {
            towns_near(low - REACH, high + REACH, height)
                .map(|other| other.1.center)
                .filter(|other| *other != center)
                .collect()
        } else {
            (places.iter().map(|place| place.1.center))
                .filter(|other| *other != center)
                .collect()
        };
        let own_land = |at: Vec2| {
            let away = at.distance_squared(center);
            others.iter().all(|other| other.distance_squared(at) > away)
        };

        let mut links: Vec<Link> = Vec::new();
        for gate in height.entrances(&home.1) {
            let roads: Vec<Arc<Road>> = (met.iter().map(|met| met.road.clone()))
                .chain(laid.iter().cloned())
                .chain(links.iter().map(|link| link.road.clone()))
                .collect();
            let used = |door: &Entrance| {
                let leaves = |points: [Option<&RoadPoint>; 2]| {
                    let [Some(end), Some(next)] = points else {
                        return false;
                    };
                    end.position.distance(door.inner) < USES
                        && (next.position - end.position).dot(door.out) > 0.0
                };
                roads.iter().map(|road| &road.points).any(|points| {
                    leaves([points.first(), points.get(1)])
                        || leaves([points.last(), points.iter().nth_back(1)])
                })
            };
            if used(&gate) {
                continue;
            }
            // Nothing runs through a place without roads.
            if !town && !height.entrances(&home.1).iter().any(&used) {
                break;
            }
            let mut doors = Vec::new();
            let mut targets = Vec::new();
            for place in &places {
                if !town || place.0 == home.0 || !own_land(place.1.center) {
                    continue;
                }
                let (taken, free): (Vec<_>, Vec<_>) =
                    (height.entrances(&place.1).into_iter()).partition(&used);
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
                    let rim = if town { RIM_CLEAR } else { 0.0 };
                    if !clear || at.distance(center) < home.1.radius() + rim || !own_land(at) {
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
            let find = |start: Door, avoid: &[Vec2]| {
                let plan = Plan {
                    low,
                    high,
                    starts: &[start],
                    goals: &doors,
                    blocked: &|at| built.contains(&cell_of(at)) || !own_land(at),
                    avoid,
                };
                route::search(height, &plan)
            };
            let lay = |avoid: &[Vec2]| {
                let door = || Door::of(&home.1, &gate, 0.0);
                let (goal, route) = match find(door(), avoid)? {
                    (_, route) if route.loops() => {
                        find(door().near(), avoid).filter(|(_, route)| !route.loops())?
                    }
                    found => found,
                };
                Some(match &targets[goal] {
                    Target::Place(to) => {
                        let road = profile::profile(height, &route, &[&home.1, &to.1], None);
                        (road, *to, Vec::new())
                    }
                    Target::Road(index, i) => {
                        let Met { ends, road: host } = &met[*index];
                        let meet = host.points[*i];
                        let road = profile::profile(height, &route, &[&home.1], Some(meet));
                        // On to the end of that road that is not here.
                        if ends[1].0 == home.0 {
                            let back = host.points[..*i].iter().rev().copied().collect();
                            (road, ends[0], back)
                        } else {
                            (road, ends[1], host.points[i + 1..].to_vec())
                        }
                    }
                })
            };
            // Nobody misses a link that could only run along a high bank.
            let mut avoid = Vec::new();
            let found = (0..TRIES).find_map(|_| {
                let found = lay(&avoid)?;
                let banks = profile::banks(&found.0, height);
                let low = banks.len() < BANKS;
                avoid.extend(banks);
                low.then_some(found)
            });
            let Some((mut road, to, onward)) = found else {
                continue;
            };
            road.rails = railings::wanted(
                &road.points,
                &[&home.1, &to.1],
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
/// by the hill town or place they start at.
pub(super) fn links_near(
    roads: &RoadMap,
    low: Vec2,
    high: Vec2,
    height: &TerrainHeight,
) -> Vec<(Placed, Arc<[Link]>)> {
    let around = PLACE_REACH + INFLUENCE;
    let (near_low, near_high) = (low - around, high + around);
    let places = sites_within(
        height,
        (low + high) / 2.0,
        near_low.distance(near_high) / 2.0,
    );
    let places = places.into_iter().filter(|(_, site)| {
        let at = site.center;
        site.kind != SiteKind::HillTown && at.cmpge(near_low).all() && at.cmple(near_high).all()
    });
    let reach = REACH + INFLUENCE;
    towns_near(low - reach, high + reach, height)
        .chain(places)
        .map(|home| (home, roads.links(&home, height)))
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
            around
                .iter()
                .all(|p| !p.bridge && p.canal == 0.0 && p.rest == 0.0)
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
