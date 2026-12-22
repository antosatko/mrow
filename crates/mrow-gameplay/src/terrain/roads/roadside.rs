//! What lines the roads, per 64 m cell: through farmland the water of the
//! canals beside them (`canal.rs` digs them), lines of trees, and fences;
//! along every road, a line of electricity poles (`poles.rs`).

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;

use super::{
    HALF_WIDTH, Road, RoadPoint, RoadSample, RoadSegment, SHOULDER,
    canal::{OFFSET, SURFACE, WATER, WET},
    channel::Channel,
    poles::{self, Pole},
    railings::right,
};
use crate::terrain::{TerrainHeight, farmland::Lining};

/// Distance of a line of trees from the road's middle.
const TREES: f32 = HALF_WIDTH + SHOULDER + 3.5;
/// Distance of a fence from the road's middle: just short of the fields.
const FENCE: f32 = HALF_WIDTH + 9.0;
/// Shortest and longest length of fence beside one step of the road; on a
/// sharper bend there is a gap.
const LENGTHS: std::ops::Range<f32> = 2.0..5.6;
/// How far from the middle of a railway all of it keeps.
pub(super) const RAILWAY: f32 = 9.0;
/// Road points (4 m apart) from one tree to the next.
const SPACING: usize = 3;

/// What lines the roads in one cell.
#[derive(Clone, Debug, Default)]
pub struct Roadside {
    /// Canals deep enough for water; `channel.rs` tells which hold it.
    pub canals: Vec<Channel>,
    /// Where each tree stands, and its kind (`Farmland::planted`).
    pub trees: Vec<(Vec2, u32)>,
    /// The two ends of each length of fence.
    pub fences: Vec<[Vec2; 2]>,
    pub poles: Vec<Pole>,
}

/// What lines `roads`, by cell. `cell` gives the index of the cell a point
/// is in or next to, whether it is in it, and the segments that reach it.
pub(super) fn along<'a>(
    roads: &[Arc<Road>],
    height: &TerrainHeight,
    cell: impl Fn(Vec2) -> Option<(usize, bool, &'a [RoadSegment])>,
) -> HashMap<usize, Roadside> {
    let mut found: HashMap<usize, Roadside> = HashMap::new();
    let ramps: Vec<_> = roads.iter().filter_map(|road| road.ramp()).collect();
    let sample = |at: Vec2| {
        let (index, inside, segments) = cell(at)?;
        Some((index, inside, RoadSample::among(segments, at)?))
    };
    for (index, road) in roads.iter().enumerate().filter(|(_, road)| !road.climb) {
        let points = &road.points;
        // What lines a shared trunk belongs to its first road.
        let shared = |at: Vec2| {
            roads[..index].iter().any(|other| {
                let mut others = other.points.iter();
                others.any(|p| p.position.distance_squared(at) < 0.1)
            })
        };
        // Roads sharing a trunk can disagree on how far its canal goes; the
        // ground has the longest one, so any of them may draw its water.
        let drawn = |a: Vec2, b: Vec2| {
            let at = |p: &RoadPoint, q: Vec2| p.position.distance_squared(q) < 0.1;
            roads[..index].iter().any(|other| {
                other.points.windows(2).any(|pair| {
                    pair[0].canal + pair[1].canal != 0.0
                        && (at(&pair[0], a) && at(&pair[1], b)
                            || at(&pair[0], b) && at(&pair[1], a))
                })
            })
        };
        // The canal's water at a point on the side `sign`, and how much of
        // the canal is left there.
        let water = |i: usize, sign: f32| {
            let side = right(points, i) * sign;
            let middle = points[i].position + side * OFFSET;
            let canal = sample(middle).and_then(|(_, _, road)| road.canal);
            let end = (
                middle.extend(points[i].height - WATER).xzy(),
                side * SURFACE,
            );
            (end, canal.map_or(0.0, |canal| canal.amount))
        };
        for i in 1..points.len() {
            let sign = points[i - 1].canal + points[i].canal;
            if sign == 0.0 || drawn(points[i - 1].position, points[i].position) {
                continue;
            }
            let (a, b) = (water(i - 1, sign.signum()), water(i, sign.signum()));
            // It runs on to where its bed has risen above it.
            if a.1.max(b.1) > WET
                && let Some((index, true, _)) = cell((a.0.0.xz() + b.0.0.xz()) / 2.0)
            {
                let side = found.entry(index).or_default();
                side.canals.push(Channel { ends: [a.0, b.0] });
            }
        }
        for (i, pair) in points.windows(2).enumerate() {
            let middle = pair[0].position.midpoint(pair[1].position);
            if pair.iter().any(|point| point.bridge || point.track > 0.1)
                || cell(middle).is_none()
                || height.farmland_at(middle) < 0.6
            {
                continue;
            }
            let (lining, amount, _) = height.farmland.lining(middle);
            if lining != Lining::Fence || amount < 0.3 || shared(pair[0].position) {
                continue;
            }
            for side in [1.0, -1.0] {
                let post = |j: usize| points[j].position + right(points, j) * side * FENCE;
                let ends = [post(i), post(i + 1)];
                let Some((index, true, _)) = sample(ends[0].midpoint(ends[1])) else {
                    continue;
                };
                let stands = ends.into_iter().all(|at| {
                    sample(at).is_none_or(|(_, _, road)| !road.clear())
                        && !height.on_site(at, 4.0)
                        && !height.near_water(at, 2.5)
                        && !height.railways.near(at, RAILWAY, height)
                });
                if stands && LENGTHS.contains(&ends[0].distance(ends[1])) {
                    found.entry(index).or_default().fences.push(ends);
                }
            }
        }
        poles::line(roads, index, &ramps, height, &sample, &mut found);
        for (i, point) in points.iter().enumerate().step_by(SPACING) {
            if point.bridge || cell(point.position).is_none() {
                continue;
            }
            if height.farmland_at(point.position) < 0.6 {
                continue;
            }
            let (lining, amount, _) = height.farmland.lining(point.position);
            if lining != Lining::Trees || amount < 0.5 || shared(point.position) {
                continue;
            }
            for side in [1.0, -1.0] {
                let at = point.position + right(points, i) * side * TREES;
                let Some((index, true, road)) = sample(at) else {
                    continue;
                };
                if !road.clear()
                    && !height.on_site(at, 4.0)
                    && !height.near_water(at, 2.5)
                    && !height.railways.near(at, RAILWAY, height)
                {
                    found
                        .entry(index)
                        .or_default()
                        .trees
                        .push((at, height.farmland.planted(point.position)));
                }
            }
        }
    }
    found
}
