//! The road across each of the Spires (`spires/`) and how it joins the
//! others: from both shores a spur runs to the nearest road or free way into
//! a place. Laid after every other road, which it keeps clear of; none of
//! them looks at it. Where no way on is found the road ends on the shore.

use std::{collections::HashSet, sync::Arc};

use bevy::prelude::*;

use super::{
    INFLUENCE, MAX_LENGTH, Placed, RAILED, Road, RoadMap, RoadPoint, climb,
    links::{self, APPROACH, Grid},
    ordered, pairs_near, profile, railings,
    route::{self, Door, Plan},
    sites_within, tunnels,
};
use crate::terrain::{
    TerrainHeight,
    sites::PAD_BLEND,
    smoothstep,
    spires::{Crossing, ROAD_REACH},
};

/// How far from its shore a spur may go, along each axis, in metres.
const REACH: f32 = 1200.0;
/// What ending on another road costs against ending in a place, in metres.
const JUNCTION: f32 = 250.0;
/// The most a spur may climb for each metre it leads away.
const CLIMB: f32 = 0.07;
/// How often to look for a way without a high bank.
const TRIES: usize = 3;
/// The road's points, 4 m apart, over which it comes to the land's height at
/// a shore, and how much of a step it can take up there.
const LANDFALL: usize = 34;
const STEP: f32 = 9.0;

/// A road a spur may end on: between which places, and its whole way.
struct Host {
    ends: [Placed; 2],
    road: Arc<Road>,
    way: Vec<RoadPoint>,
}

enum Target {
    Place(Placed),
    Road(usize, usize),
}

/// A road from a shore, and on from its end to a place.
pub(super) struct Spur {
    road: Arc<Road>,
    to: Placed,
    onward: Vec<RoadPoint>,
}

impl RoadMap {
    /// The roads over the Spires and their spurs that may come within
    /// `around` metres of the square from `low` to `high`.
    pub(super) fn sea_roads(
        &self,
        low: Vec2,
        high: Vec2,
        around: f32,
        height: &TerrainHeight,
    ) -> Vec<Arc<Road>> {
        let around = INFLUENCE + around;
        let mut roads = Vec::new();
        for (cell, crossing) in height
            .biomes
            .crossings(low, high, around + ROAD_REACH + REACH)
        {
            let off = |at: Vec2| (at - at.clamp(low, high)).abs().max_element();
            if off(crossing.center()) < ROAD_REACH + around {
                roads.push(self.sea_road(cell, &crossing, height));
            }
            for (shore, at) in crossing.shores().into_iter().enumerate() {
                if off(at) < REACH + around {
                    let spur = self.spur(cell, &crossing, shore, height);
                    roads.extend(spur.map(|spur| spur.road.clone()));
                }
            }
        }
        roads
    }

    /// The whole ways over the Spires around `at` that lead from one place
    /// to another, and those places.
    pub(super) fn sea_joins(
        &self,
        at: Vec2,
        height: &TerrainHeight,
    ) -> Vec<([Placed; 2], Vec<RoadPoint>)> {
        height
            .biomes
            .crossings(at, at, ROAD_REACH + TO_PLACE)
            .into_iter()
            .filter_map(|(cell, crossing)| {
                let [near, far] = [0, 1].map(|shore| self.spur(cell, &crossing, shore, height));
                let (near, far) = (near?, far?);
                let back = near
                    .onward
                    .iter()
                    .rev()
                    .chain(near.road.points.iter().rev());
                let mut way: Vec<RoadPoint> = back.copied().collect();
                let over = self.sea_road(cell, &crossing, height);
                way.extend_from_slice(&over.points);
                way.extend_from_slice(&far.road.points);
                way.extend_from_slice(&far.onward);
                Some(([near.to, far.to], way))
            })
            .collect()
    }

    /// Lays the road of the Spires in `cell` and its spurs, ahead of need.
    pub(crate) fn prepare_sea_road(&self, cell: IVec2, height: &TerrainHeight) {
        if let Some(crossing) = height.biomes.crossing_in_cell(cell) {
            for shore in 0..2 {
                self.spur(cell, &crossing, shore, height);
            }
        }
    }

    /// The road from shore to shore. It ends at the height of the land, or
    /// as near to it as it can come; a spur sees to the rest.
    fn sea_road(&self, cell: IVec2, crossing: &Crossing, height: &TerrainHeight) -> Arc<Road> {
        self.sea_roads.get_or_init(cell, || {
            let mut points: Vec<RoadPoint> = (crossing.road().into_iter())
                .map(|spot| RoadPoint {
                    position: spot.at,
                    height: spot.y,
                    bridge: spot.bridge,
                    track: 0.0,
                    canal: 0.0,
                    rest: 0.0,
                    tunnel: tunnels::OPEN,
                    tilt: Vec2::ZERO,
                })
                .collect();
            for _ in 0..2 {
                let end = points[0];
                let land = height.raw(end.position.x, end.position.y);
                let rise = (land - end.height).clamp(-STEP, STEP);
                for (i, point) in points.iter_mut().take(LANDFALL).enumerate() {
                    point.height += rise * smoothstep(LANDFALL as f32, 2.0, i as f32);
                }
                points.reverse();
            }
            Arc::new(Road {
                rails: [vec![false; points.len()], vec![false; points.len()]],
                viaducts: 0..points.len(),
                points,
                ..default()
            })
        })
    }

    /// The way on from one of a crossing's two shores.
    fn spur(
        &self,
        cell: IVec2,
        crossing: &Crossing,
        shore: usize,
        height: &TerrainHeight,
    ) -> Option<Arc<Spur>> {
        self.spurs.get_or_init((cell, shore), || {
            let road = self.sea_road(cell, crossing, height);
            let last = road.points.len() - 1;
            let (end, before) = if shore == 0 { (0, 2) } else { (last, last - 2) };
            let (end, before) = (road.points[end], road.points[before]);
            let out = (end.position - before.position).normalize_or(Vec2::X);
            self.lay_spur(end, out, height).map(Arc::new)
        })
    }

    /// The best way from the shore at `start`, heading `out`, to the roads.
    fn lay_spur(&self, start: RoadPoint, out: Vec2, height: &TerrainHeight) -> Option<Spur> {
        let end = start.position;
        let (low, high) = (end - REACH, end + REACH);
        let mut hosts: Vec<Host> = pairs_near(low, high, height)
            .into_iter()
            .filter_map(|(a, b)| {
                let road = self.road(&a, &b, height)?;
                let (a, b) = ordered(&a, &b);
                Some(Host {
                    ends: [*a, *b],
                    way: road.points.clone(),
                    road,
                })
            })
            .collect();
        for (home, links) in links::links_near(self, low, high, height) {
            hosts.extend(links.iter().map(|link| Host {
                ends: [home, link.to],
                road: link.road.clone(),
                way: link.way.clone(),
            }));
        }
        let climbs: Vec<Arc<Road>> = climb::stations_near(low, high, height)
            .filter_map(|(cell, _)| self.climb(cell, height))
            .collect();
        let places = sites_within(height, end, REACH * 1.5);
        let mut doors = Vec::new();
        let mut targets = Vec::new();
        // Whether a road may climb from the shore to `to` at `at`.
        let climbable = |at: Vec2, to: f32| (to - start.height).abs() < end.distance(at) * CLIMB;
        for place in &places {
            if !climbable(place.1.center, place.1.ground) {
                continue;
            }
            for entrance in height.entrances(&place.1) {
                if !hosts.iter().any(|host| links::uses(&host.road, &entrance)) {
                    doors.push(Door::of(&place.1, &entrance, 0.0));
                    targets.push(Target::Place(*place));
                }
            }
        }
        for (index, host) in hosts.iter().enumerate() {
            for (i, side) in links::junctions(&host.road) {
                let at = host.road.points[i].position;
                let clear = places.iter().all(|(_, place)| {
                    place.center.distance(at) > place.radius() + PAD_BLEND + APPROACH
                });
                if !clear
                    || !climbable(at, host.road.points[i].height)
                    || at.cmplt(low).any()
                    || at.cmpgt(high).any()
                {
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
        let built: Grid = (hosts.iter().map(|host| &host.road))
            .chain(&climbs)
            .flat_map(|road| road.points.iter().step_by(2))
            .flat_map(|point| links::near_cells(point.position))
            .collect::<HashSet<_>>();
        let shore = Door {
            inner: end,
            edge: end + out * 20.0,
            gate: end + out * 60.0,
            out,
            cost: 0.0,
        };
        let lay = |avoid: &[Vec2]| {
            let find = |starts: &[Door]| {
                let plan = Plan {
                    low,
                    high,
                    starts,
                    goals: &doors,
                    blocked: &|at| built.contains(&links::cell_of(at)),
                    avoid,
                };
                route::search(height, &plan)
            };
            let (goal, route) = match find(&shore.either())? {
                (_, route) if route.loops() => find(&[shore.near()])?,
                found => found,
            };
            Some(match &targets[goal] {
                Target::Place(to) => (
                    profile::profile(height, &route, &[&to.1], &[start]),
                    *to,
                    Vec::new(),
                ),
                Target::Road(index, i) => {
                    let host = &hosts[*index];
                    let meet = host.road.points[*i];
                    let road = profile::profile(height, &route, &[], &[start, meet]);
                    // On to the nearer of the places that road joins.
                    let after = host.way.len() - i;
                    let (to, onward) = if after < *i {
                        (host.ends[1], host.way[i + 1..].to_vec())
                    } else {
                        (host.ends[0], host.way[..*i].iter().rev().copied().collect())
                    };
                    (road, to, onward)
                }
            })
        };
        let mut avoid = Vec::new();
        let mut best: Option<(usize, Road, Placed, Vec<RoadPoint>)> = None;
        for _ in 0..TRIES {
            let Some((road, to, onward)) = lay(&avoid) else {
                break;
            };
            let banks = profile::banks(&road, height);
            let high = banks.len();
            if best.as_ref().is_none_or(|(least, ..)| high < *least) {
                best = Some((high, road, to, onward));
            }
            if high < 4 {
                break;
            }
            avoid.extend(banks);
        }
        let (_, mut road, to, onward) = best?;
        height.railways.level(&mut road.points, height);
        tunnels::bore(&mut road.points, height, |low, high| {
            (hosts.iter().map(|host| host.road.points.clone()))
                .chain(height.railways.points_near(low, high, height))
                .collect()
        });
        road.rails = railings::wanted(&road.points, &[&to.1], height, RAILED, railings::BEND);
        Some(Spur {
            road: Arc::new(road),
            to,
            onward,
        })
    }
}

/// How far from a place a sea road that leads to it may be, in metres.
const TO_PLACE: f32 = MAX_LENGTH * 1.5;
