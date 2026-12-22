//! Where railings stand: along the outside of sharp bends (the steeper the
//! road, the sharper a bend must be) and, more often than not, along the
//! open side of raised stretches. Never against a hillside the road is cut
//! into, on a place's driveway, across another road, or in short bits.

use std::sync::Arc;

use bevy::prelude::*;

use super::{HALF_WIDTH, Road, RoadPoint, RoadSegment, ramps::mix};
use crate::terrain::{Site, TerrainHeight, sites::PAD_BLEND};

/// Distance of a railing from the road's centre line: on the shoulder.
const OFFSET: f32 = HALF_WIDTH + 1.1;
/// Points (4 m apart) on each side of a point its bend is measured over.
const SPAN: usize = 5;
/// Bend over that span, in degrees, that earns a railing on a level road,
/// and what each unit of grade adds (a 9% grade adds 9 degrees).
pub(super) const BEND: f32 = 10.0;
const BEND_PER_GRADE: f32 = 100.0;
/// How far out from the centre line the land beside the road is judged.
const BESIDE: f32 = 9.0;
/// Land this far below the road makes it raised; this far above, cut in.
const RAISED: f32 = 2.0;
const CUT: f32 = 0.6;
/// How far from the middle of a railway a railing keeps.
const RAILWAY: f32 = 8.0;
/// Breaks in a stretch up to this many points are closed.
const GAP: usize = 4;
/// Points a railing runs on past the stretch that needs it.
const LEAD: usize = 3;
/// Fewest points a railing covers: 36 m.
const SHORTEST: usize = 10;
/// Longest a length between two points may be, in metres.
const LONGEST: f32 = 6.5;

/// One straight length of railing (about 4 m) along a road's edge, at the
/// road's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub start: Vec3,
    pub end: Vec3,
}

/// Which points of a road between `sites` want a railing, on its right and
/// left side; `raised_chance` is the percent of raised stretches that do, and
/// `sharp` the bend in degrees (on the level) from which its outside does.
pub(super) fn wanted(
    points: &[RoadPoint],
    sites: &[&Site],
    height: &TerrainHeight,
    raised_chance: u64,
    sharp: f32,
) -> [Vec<bool>; 2] {
    let count = points.len();
    let mut wanted = [vec![false; count], vec![false; count]];
    if count <= 2 * SPAN {
        return wanted;
    }
    for (side, wanted) in wanted.iter_mut().enumerate() {
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let mut bends = vec![false; count];
        let mut raised = vec![false; count];
        let mut barred = vec![true; count];
        for i in SPAN..count - SPAN {
            let (before, here, after) = (points[i - SPAN], points[i], points[i + SPAN]);
            let on_pad = sites
                .iter()
                .any(|site| site.center.distance(here.position) < site.radius() + PAD_BLEND * 0.5);
            if on_pad || here.bridge {
                continue;
            }
            let beside = here.position + right(points, i) * sign * BESIDE;
            let drop = here.height - height.raw(beside.x, beside.y);
            // Nor across a railway.
            let edge = here.position + right(points, i) * sign * OFFSET;
            barred[i] = drop < -CUT || height.railways.near(edge, RAILWAY, height);
            raised[i] = drop > RAISED;
            let (into, out) = (
                here.position - before.position,
                after.position - here.position,
            );
            // Positive where the road turns right; the outside is the left.
            let turn = into.angle_to(out).to_degrees() * -sign;
            let grade = (after.height - before.height).abs() / (into.length() + out.length());
            bends[i] = turn > sharp + BEND_PER_GRADE * grade;
        }
        close_gaps(&mut bends);
        close_gaps(&mut raised);
        for (first, last) in runs(&raised) {
            let at = points[first].position;
            let hash = mix(u64::from(at.x.to_bits()) << 32 | u64::from(at.y.to_bits()));
            if last - first >= GAP && hash % 100 < raised_chance {
                bends[first..=last].fill(true);
            }
        }
        for (first, last) in runs(&bends) {
            wanted[first.saturating_sub(LEAD)..=(last + LEAD).min(count - 1)].fill(true);
        }
        for (wanted, barred) in wanted.iter_mut().zip(barred) {
            *wanted &= !barred;
        }
    }
    wanted
}

/// The lengths of railing along `roads` in and around the square from
/// `low` to `high`. `roads` must hold every road near the square, in an
/// order that does not depend on the square.
pub(super) fn lengths(roads: &[Arc<Road>], low: Vec2, high: Vec2) -> Vec<Rail> {
    // Enough room around the square to tell how long a railing in it is.
    let margin = Vec2::splat((SHORTEST + 4) as f32 * 4.6);
    let (low, high) = (low - margin, high + margin);
    let inside = |at: Vec2| at.cmpge(low).all() && at.cmple(high).all();
    let ramps: Vec<_> = roads.iter().filter_map(|road| road.ramp()).collect();
    let rests: Vec<_> = roads.iter().filter_map(|road| road.rest).collect();
    let on_road = |at: Vec2| {
        roads.iter().any(|road| {
            road.points
                .windows(2)
                .any(|pair| RoadSegment(pair[0], pair[1]).nearest(at).0 < OFFSET - 0.3)
        })
    };
    let mut lengths = Vec::new();
    for (index, road) in roads.iter().enumerate() {
        for (side, wanted) in road.rails.iter().enumerate() {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let edge = |i: usize| road.points[i].position + right(&road.points, i) * sign * OFFSET;
            let stands: Vec<bool> = (0..road.points.len())
                .map(|i| {
                    let center = road.points[i].position;
                    if !wanted[i] || !inside(center) {
                        return false;
                    }
                    let at = edge(i);
                    // A shared trunk's railings belong to its first road.
                    let shared = roads[..index].iter().any(|other| {
                        other
                            .points
                            .iter()
                            .any(|p| p.position.distance_squared(center) < 0.1)
                    });
                    let on_ramp = ramps.iter().any(|ramp| {
                        let offset = at - ramp.foot.xz();
                        let forward = ramp.forward.xz().normalize_or_zero();
                        (-10.0..34.0).contains(&offset.dot(forward))
                            && offset.perp_dot(forward).abs() < 4.0
                    });
                    let at_rest = rests.iter().any(|rest| rest.covers(at, 1.0));
                    !shared && !on_road(at) && !on_ramp && !at_rest
                })
                .collect();
            // At a kink, as where a road forks off a trunk, the edge jumps
            // across the road: the railing breaks off there.
            let joins: Vec<bool> = (0..road.points.len().saturating_sub(1))
                .map(|i| {
                    stands[i]
                        && stands[i + 1]
                        && edge(i).distance(edge(i + 1)) < LONGEST
                        && !on_road(edge(i).midpoint(edge(i + 1)))
                })
                .collect();
            for (first, last) in runs(&joins) {
                if last - first + 2 < SHORTEST {
                    continue;
                }
                let corner = |i: usize| edge(i).extend(road.points[i].height).xzy();
                lengths.extend((first..=last).map(|i| Rail {
                    start: corner(i),
                    end: corner(i + 1),
                }));
            }
        }
    }
    lengths
}

/// Unit vector to the right of the road at point `i`.
pub(super) fn right(points: &[RoadPoint], i: usize) -> Vec2 {
    let before = points[i.saturating_sub(1)].position;
    let after = points[(i + 1).min(points.len() - 1)].position;
    (after - before).normalize_or_zero().perp()
}

/// The first and last index of each run of `true`.
fn runs(flags: &[bool]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, _) in flags.iter().enumerate().filter(|(_, flag)| **flag) {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == i => *last = i,
            _ => runs.push((i, i)),
        }
    }
    runs
}

/// Joins runs at most `GAP` points apart.
fn close_gaps(flags: &mut [bool]) {
    for pair in runs(flags).windows(2) {
        if pair[1].0 - pair[0].1 <= GAP + 1 {
            flags[pair[0].1..pair[1].0].fill(true);
        }
    }
}
