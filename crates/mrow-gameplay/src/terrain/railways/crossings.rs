//! Level crossings: roads rise or dip to the rails' height where they meet
//! a line in the open, and lean with it where it climbs. Under a viaduct they dip as far as they must, and
//! over a tunnel they keep off its roof.

use std::sync::Arc;

use bevy::prelude::*;

use super::{RAIL_TOP, RailCell, RailwayMap};
use crate::terrain::{CHUNK_SIZE, TerrainHeight, roads::RoadPoint, smoothstep};

/// Height of a viaduct over a road under it, and of a road over the bed of a
/// tunnel.
const HEADROOM: f32 = 6.5;
const COVER: f32 = 8.0;
/// Metres each side of the line in which the road lies level with the rails,
/// the most along the road where it crosses at a slant, and where the road is
/// its own again: a stretch per metre it is moved, but at
/// least the shortest.
const FLAT: f32 = 6.5;
const LONGEST: f32 = 24.0;
const PER_METRE: f32 = 20.0;
const SHORTEST: f32 = 34.0;

/// Where a road crosses a line on its own level.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crossing {
    pub at: Vec2,
    /// Unit vectors along the road and along the line.
    pub road: Vec2,
    pub rails: Vec2,
    /// How much the line climbs per metre.
    pub climb: f32,
}

impl RailwayMap {
    /// The level crossings on the 64 m cell `cell` and just around it.
    pub(crate) fn crossings(&self, cell: IVec2, height: &TerrainHeight) -> Vec<Crossing> {
        let mut found: Vec<Crossing> = Vec::new();
        let Some(rails) = self.on(cell, height) else {
            return found;
        };
        for road in height.roads.segments(cell, height).iter() {
            let pair = road.ends();
            for rail in &rails.segments {
                let Some((t, track)) = meets(&pair, rail.ends()) else {
                    continue;
                };
                let at = pair[0].position.lerp(pair[1].position, t);
                // Roads that share a trunk cross as one.
                let known = found.iter().any(|other| other.at.distance(at) < 8.0);
                if known || pair[0].bridge || track.bridge || track.tunnel > 0.0 {
                    continue;
                }
                let [from, to] = rail.ends();
                let long = from.position.distance(to.position).max(0.1);
                let way = |[from, to]: [RoadPoint; 2]| (to.position - from.position).normalize();
                found.push(Crossing {
                    at,
                    road: way(pair),
                    rails: way(rail.ends()),
                    climb: (to.height - from.height) / long,
                });
            }
        }
        found
    }

    /// Whether a road from `from` to `to`, at most 60 m apart, would cross
    /// track in the open.
    pub(in crate::terrain) fn crossed(&self, from: Vec2, to: Vec2, height: &TerrainHeight) -> bool {
        let middle = from.midpoint(to);
        let Some(rails) = self.on((middle / CHUNK_SIZE).floor().as_ivec2(), height) else {
            return false;
        };
        rails.segments.iter().any(|segment| {
            let [a, b] = segment.ends();
            let side = |at: Vec2, from: Vec2, to: Vec2| (to - from).perp_dot(at - from) > 0.0;
            a.tunnel <= 0.0
                && side(a.position, from, to) != side(b.position, from, to)
                && side(from, a.position, b.position) != side(to, a.position, b.position)
        })
    }

    /// Brings `points`, those of a road, to a height at which it can cross
    /// each line it meets.
    ///
    /// Roads that share a trunk must agree on it, so what a crossing does
    /// depends only on the road around it.
    pub(in crate::terrain) fn level(&self, points: &mut [RoadPoint], height: &TerrainHeight) {
        let mut crossings: Vec<(usize, f32, RoadPoint, f32, [Vec2; 2])> = Vec::new();
        let mut last: Option<(IVec2, Option<Arc<RailCell>>)> = None;
        for (i, pair) in points.windows(2).enumerate() {
            let cell = (pair[0].position / CHUNK_SIZE).floor().as_ivec2();
            if last.as_ref().is_none_or(|(at, _)| *at != cell) {
                last = Some((cell, self.on(cell, height)));
            }
            let Some((_, Some(rails))) = &last else {
                continue;
            };
            for rail in &rails.segments {
                let ends = rail.ends();
                if let Some((t, rail)) = meets(pair, ends) {
                    let ways = [[pair[0], pair[1]], ends]
                        .map(|[a, b]| (b.position - a.position).normalize_or_zero());
                    let slant = ways[0].perp_dot(ways[1]).abs();
                    let flat = (FLAT / slant.max(0.1)).min(LONGEST);
                    // How the line climbs, along the road and across it.
                    let long = ends[0].position.distance(ends[1].position).max(0.1);
                    let climb = ways[1] * (ends[1].height - ends[0].height) / long;
                    let onward = ways[0] * climb.dot(ways[0]);
                    crossings.push((i, t, rail, flat, [onward, climb - onward]));
                }
            }
        }
        if crossings.is_empty() {
            return;
        }
        let mut along = vec![0.0; points.len()];
        for i in 1..points.len() {
            along[i] = along[i - 1] + points[i - 1].position.distance(points[i].position);
        }
        let end = along[points.len() - 1];
        let before: Vec<f32> = points.iter().map(|point| point.height).collect();
        for (i, t, rails, flat, [onward, aside]) in crossings {
            let road = before[i] + (before[i + 1] - before[i]) * t;
            let moved = if rails.tunnel > 0.0 {
                // Its roof stays under ground.
                (rails.height + COVER - road).max(0.0)
            } else if rails.bridge {
                // Under it, dipping where it must.
                (rails.height - HEADROOM - road).min(0.0)
            } else {
                rails.height + RAIL_TOP - road
            };
            if points[i].bridge || (moved == 0.0 && (rails.bridge || rails.tunnel > 0.0)) {
                continue;
            }
            let at = points[i].position.lerp(points[i + 1].position, t);
            let crossing = along[i] + (along[i + 1] - along[i]) * t;
            let reach = (moved.abs() * PER_METRE)
                .max(SHORTEST + flat - FLAT)
                .min(crossing.min(end - crossing).max(flat * 2.0));
            let level = !rails.bridge && rails.tunnel <= 0.0;
            for (point, along) in points.iter_mut().zip(&along) {
                let away = (along - crossing).abs();
                if away < reach {
                    point.height += moved * smoothstep(reach, flat, away);
                }
                if level && away < flat + FLAT {
                    let top = rails.height + RAIL_TOP + onward.dot(point.position - at);
                    let share = smoothstep(flat + FLAT, flat, away);
                    point.height += (top - point.height) * share;
                    point.tilt = point.tilt.lerp(aside, share);
                }
            }
        }
    }
}

/// Where the stretch of road `pair` crosses a stretch of track: how far
/// along it, and the track there.
fn meets(pair: &[RoadPoint], rails: [RoadPoint; 2]) -> Option<(f32, RoadPoint)> {
    let (from, way) = (pair[0].position, pair[1].position - pair[0].position);
    let start = rails[0].position - from;
    if start.length_squared() > 400.0 {
        return None;
    }
    let along = rails[1].position - rails[0].position;
    let turn = way.perp_dot(along);
    if turn.abs() < 1e-6 {
        return None;
    }
    let (t, u) = (start.perp_dot(along) / turn, start.perp_dot(way) / turn);
    ((0.0..1.0).contains(&t) && (0.0..1.0).contains(&u)).then(|| {
        let height = rails[0].height + (rails[1].height - rails[0].height) * u;
        (t, RoadPoint { height, ..rails[0] })
    })
}
