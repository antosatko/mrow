//! Lines of electricity poles: one along every road between places, on the
//! verge just past the shoulder, wired from pole to pole. A blocked spot
//! moves a few metres along the road; failing that the wires span over it,
//! and a stretch too broken to carry wires has no poles at all.

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;

use super::{
    HALF_WIDTH, Ramp, Road, RoadPoint, RoadSample, SHOULDER,
    railings::right,
    ramps::mix,
    roadside::{RAILWAY, Roadside},
};
use crate::terrain::TerrainHeight;

/// Distance of a pole from the road's middle: on the verge, inside the
/// trees and fences that line some roads.
const OFFSET: f32 = HALF_WIDTH + SHOULDER + 1.0;
/// Road points (4 m apart) from one pole to the next, and how many a pole
/// may move along the road to find a spot.
const SPACING: usize = 12;
const SHIFT: usize = 3;
/// Most the natural ground at a pole may lie above or below the road, so
/// none stands on a cut wall or an embankment's slope. (The shaped height
/// is not known yet: it needs the roads being laid out.)
const STEP: f32 = 2.5;
/// Longest span of wire, which may reach over one missing pole.
const LONGEST: f32 = 100.0;
/// Fewest poles in a wired run; shorter runs are left out.
const SHORTEST: usize = 3;

/// One electricity pole beside a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub at: Vec2,
    /// Unit vector its cross-arm lies along, across the road.
    pub across: Vec2,
    /// The next pole along the line, which its wires run to.
    pub next: Option<(Vec2, Vec2)>,
    /// Picks the pole's model and whether a utility box stands at its foot.
    pub key: u64,
}

/// Adds the poles along road `index` of `roads` to `found`, by cell.
/// `sample` gives the cell a point is in, whether that is in the tile, and
/// the nearest road there.
pub(super) fn line(
    roads: &[Arc<Road>],
    index: usize,
    ramps: &[Ramp],
    height: &TerrainHeight,
    sample: &impl Fn(Vec2) -> Option<(usize, bool, RoadSample)>,
    found: &mut HashMap<usize, Roadside>,
) {
    // No wires cross the sea.
    if !roads[index].viaducts.is_empty() {
        return;
    }
    let points = &roads[index].points;
    let earlier = &roads[..index];
    let Some(first) = points.first() else {
        return;
    };
    // A shared trunk's line belongs to its first road.
    let shared = |at: Vec2| {
        earlier.iter().any(|other| {
            other
                .points
                .iter()
                .any(|p| p.position.distance_squared(at) < 0.1)
        })
    };
    let side = side(points, earlier);
    let spot = |i: usize| {
        let point = points[i];
        let across = right(points, i) * side;
        let at = point.position + across * OFFSET;
        let firm = !point.bridge
            && point.track < 0.1
            && !shared(point.position)
            && !height.on_site(at, 3.0)
            && !height.near_water(at, 2.0)
            && !height.railways.near(at, RAILWAY, height)
            && !on_ramp(ramps, at)
            && sample(at).is_none_or(|(_, _, nearest)| verge(&nearest))
            && (height.raw(at.x, at.y) - point.height).abs() < STEP;
        firm.then_some((at, across))
    };
    // Each pole's spot: the nearest firm one to its place along the road.
    let mut spots: Vec<Option<(Vec2, Vec2)>> = (0..points.len())
        .step_by(SPACING)
        .map(|i| {
            (0..=SHIFT)
                .flat_map(|d| [i.checked_add(d), i.checked_sub(d)])
                .flatten()
                .filter(|&j| j < points.len())
                .find_map(&spot)
        })
        .collect();
    let mut next: Vec<Option<usize>> = (0..spots.len())
        .map(|k| {
            let (from, _) = spots[k]?;
            let to = (k + 1..spots.len().min(k + 3)).find(|&j| spots[j].is_some())?;
            (spots[to]?.0.distance(from) <= LONGEST).then_some(to)
        })
        .collect();
    drop_short_runs(&mut spots, &mut next);
    let key =
        mix(u64::from(first.position.x.to_bits()) << 32 | u64::from(first.position.y.to_bits()));
    for (k, spot) in spots.iter().enumerate() {
        let Some((at, across)) = *spot else {
            continue;
        };
        let Some((cell, true, _)) = sample(at) else {
            continue;
        };
        found.entry(cell).or_default().poles.push(Pole {
            at,
            across,
            next: next[k].and_then(|j| spots[j]),
            key: mix(key ^ k as u64),
        });
    }
}

/// Which side of the road its line runs on: its right, unless it starts or
/// ends on an earlier road's trunk that runs the other way, whose line it
/// then carries on.
fn side(points: &[RoadPoint], earlier: &[Arc<Road>]) -> f32 {
    for i in [0, points.len() - 1] {
        let at = points[i].position;
        for other in earlier {
            let Some(j) = other
                .points
                .iter()
                .position(|p| p.position.distance_squared(at) < 0.1)
            else {
                continue;
            };
            return if right(points, i).dot(right(&other.points, j)) < 0.0 {
                -1.0
            } else {
                1.0
            };
        }
    }
    1.0
}

/// Whether a pole may stand where `nearest` is the nearest road: off every
/// road and shoulder, canal bank and lay-by.
fn verge(nearest: &RoadSample) -> bool {
    nearest.distance > HALF_WIDTH + SHOULDER + 0.5
        && !nearest.canal.is_some_and(|canal| canal.bank() > 0.0)
        && !nearest.lay_by.is_some_and(|lay_by| lay_by.clear())
}

/// Whether `at` is where a ramp truck and its run-up stand.
fn on_ramp(ramps: &[Ramp], at: Vec2) -> bool {
    ramps.iter().any(|ramp| {
        let offset = at - ramp.foot.xz();
        let forward = ramp.forward.xz().normalize_or_zero();
        (-30.0..40.0).contains(&offset.dot(forward)) && offset.perp_dot(forward).abs() < 8.0
    })
}

/// Leaves out the poles of runs shorter than `SHORTEST`, wires and all.
fn drop_short_runs(spots: &mut [Option<(Vec2, Vec2)>], next: &mut [Option<usize>]) {
    let mut fed = vec![false; spots.len()];
    for &to in next.iter().flatten() {
        fed[to] = true;
    }
    for start in 0..spots.len() {
        if spots[start].is_none() || fed[start] {
            continue;
        }
        let (mut run, mut last) = (vec![start], start);
        while let Some(to) = next[last] {
            run.push(to);
            last = to;
        }
        if run.len() < SHORTEST {
            for k in run {
                spots[k] = None;
                next[k] = None;
            }
        }
    }
}
