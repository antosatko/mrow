//! Which cuts become tunnels, and where a point lies beside one.
//!
//! A tunnel replaces a cut only where the hill stands well over the road for
//! long enough. Its portals lie across the road; between them the ground is
//! the natural hill, and `crate::tunnels` builds the tube under it.

use bevy::prelude::*;

use super::{Road, RoadPoint, RoadSegment, railings::right, smoothstep};
use crate::terrain::{CHUNK_SIZE, TerrainHeight};

/// `RoadPoint::tunnel` where no portal is near.
pub(in crate::terrain) const OPEN: f32 = -80.0;
/// Half the width inside; the road in the open has 5 m a side with its
/// shoulders, and a wall beside it needs more room to see and steer.
pub const TUNNEL_HALF_WIDTH: f32 = 6.5;
/// Height inside along the middle and where the vault springs from the walls.
pub const TUNNEL_CROWN: f32 = 6.0;
pub const TUNNEL_SPRING: f32 = 2.6;
/// Thickness of the lining, outside of which the hill lies.
pub(crate) const LINING: f32 = 0.5;
/// How far each side of a portal its headwall reaches along the road and
/// across it. The ground is open within the headwall's depth.
pub(crate) const HEADWALL: (f32, f32) = (1.8, 10.5);

/// The least hill over the road's middle and `BESIDE` metres to its sides.
const COVER: [f32; 2] = [7.4, 4.8];
const BESIDE: f32 = 7.5;
/// The shortest tunnel, and how high the hill must rise over it somewhere:
/// lesser cuts stay open.
const SHORTEST: f32 = 48.0;
const HIGHEST: f32 = 10.0;
/// Room to any other road.
const ROAD_CLEAR: f32 = 45.0;
/// Points beyond each portal that must be as clear as the tunnel.
const AROUND: usize = 4;

/// A tunnel along a road.
#[derive(Clone, Debug, PartialEq)]
pub struct Tunnel {
    /// The road's middle from portal to portal, on its surface.
    pub line: Vec<Vec3>,
    /// Height of the ground at the top of each portal's headwall.
    pub lips: [f32; 2],
}

impl Tunnel {
    /// The point halfway along.
    pub fn middle(&self) -> Vec3 {
        // The same whichever way it is listed.
        let count = self.line.len();
        self.line[(count - 1) / 2].midpoint(self.line[count / 2])
    }

    /// The 64 m cells of its middle and its portals. It stands while any of
    /// them does, since a long one is seen at one end with the rest out of
    /// view.
    pub fn cells(&self) -> Vec<IVec2> {
        let ends = [self.line[0], self.line[self.line.len() - 1]];
        let mut cells = Vec::with_capacity(3);
        for at in [self.middle(), ends[0], ends[1]] {
            let cell = (at.xz() / CHUNK_SIZE).floor().as_ivec2();
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
        cells
    }
}

/// Where a point is beside a road with a tunnel.
#[derive(Clone, Copy, Debug)]
pub struct Bore {
    /// Metres past the nearest portal, negative outside.
    pub inside: f32,
    /// The nearest point of the road's middle, and its height.
    pub road: Vec2,
    pub height: f32,
    /// Distance from that point.
    pub distance: f32,
}

impl Bore {
    /// The tunnel road nearest `point` among `segments`, if that is the
    /// nearest road there.
    pub(in crate::terrain) fn among(segments: &[RoadSegment], point: Vec2) -> Option<Self> {
        if !segments.iter().any(RoadSegment::bored) {
            return None;
        }
        let (distance, road) = segments
            .iter()
            .map(|segment| segment.nearest(point))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        (road.tunnel > OPEN).then_some(Self {
            inside: road.tunnel,
            road: road.position,
            height: road.height,
            distance,
        })
    }

    /// Height of the vault's underside over a point here, above the sea.
    pub fn vault(&self) -> f32 {
        self.height + vault(self.distance)
    }

    /// Whether something at height `y` is in the tube, not on the hill.
    pub fn holds(&self, y: f32) -> bool {
        self.inside > -HEADWALL.0
            && self.distance < TUNNEL_HALF_WIDTH + LINING
            && (self.height - 3.0..self.height + TUNNEL_CROWN + LINING).contains(&y)
    }

    /// Whether this is at a portal, where the headwall stands and nothing
    /// may grow.
    pub fn at_portal(&self) -> bool {
        self.inside.abs() < HEADWALL.0 + 1.2 && self.distance < HEADWALL.1 + 0.5
    }

    /// The lowest the hill's skirts may hang here without showing inside.
    pub(in crate::terrain) fn roof(&self) -> Option<f32> {
        (self.inside > 0.0 && self.distance < TUNNEL_HALF_WIDTH + 2.0 * LINING)
            .then_some(self.height + TUNNEL_CROWN + LINING)
    }
}

/// Height of the vault's underside above the road, `distance` from its middle.
pub fn vault(distance: f32) -> f32 {
    let across = (distance / TUNNEL_HALF_WIDTH).min(1.0);
    TUNNEL_SPRING + (TUNNEL_CROWN - TUNNEL_SPRING) * (1.0 - across * across).sqrt()
}

/// Whether a square of the ground, with these at its corners, lies in the
/// opening of a portal.
pub(in crate::terrain) fn opens(corners: [Option<Bore>; 4]) -> bool {
    let [Some(a), Some(b), Some(c), Some(d)] = corners else {
        return false;
    };
    let corners = [a, b, c, d];
    corners.iter().any(|at| at.inside > 0.0)
        && corners.iter().any(|at| at.inside <= 0.0)
        && corners
            .iter()
            .any(|at| at.distance < TUNNEL_HALF_WIDTH + LINING)
}

/// Extra room beside the road running up to a portal, so the open cut is as
/// wide as the tunnel.
pub(super) fn flare(tunnel: f32) -> f32 {
    2.2 * smoothstep(-26.0, -6.0, tunnel)
}

impl RoadPoint {
    /// Whether no tunnel or run-up to one is here.
    pub(super) fn in_the_open(&self) -> bool {
        self.tunnel <= OPEN
    }
}

impl RoadSegment {
    pub(in crate::terrain) fn bored(&self) -> bool {
        self.0.tunnel > OPEN || self.1.tunnel > OPEN
    }
}

impl Road {
    /// The tunnels along this road.
    pub fn tunnels(&self, height: &TerrainHeight) -> Vec<Tunnel> {
        let points = &self.points;
        runs(points.iter().map(|point| point.tunnel > 0.0))
            .into_iter()
            .filter(|&(first, last)| first > 0 && last + 1 < points.len())
            .map(|(first, last)| {
                let portal = |outer: usize, inner: usize| {
                    let (outer, inner) = (points[outer], points[inner]);
                    let t = outer.tunnel / (outer.tunnel - inner.tunnel);
                    let at = outer.position.lerp(inner.position, t);
                    let into = (inner.position - outer.position).normalize_or_zero();
                    let lip = (-4..=4)
                        .map(|across| {
                            let at = at + into * HEADWALL.0 + into.perp() * across as f32 * 2.0;
                            height.raw(at.x, at.y)
                        })
                        .fold(f32::MIN, f32::max);
                    let y = outer.height + (inner.height - outer.height) * t;
                    (at.extend(y).xzy(), lip)
                };
                let (start, end) = (portal(first - 1, first), portal(last + 1, last));
                let inner = points[first..=last]
                    .iter()
                    .map(|point| point.position.extend(point.height).xzy());
                Tunnel {
                    line: std::iter::once(start.0)
                        .chain(inner)
                        .chain([end.0])
                        .collect(),
                    lips: [start.1, end.1],
                }
            })
            .collect()
    }
}

/// Marks the stretches of `points` that run in tunnels. `others` gives the
/// points of every road that may cross a square.
///
/// Roads that share a trunk must agree on its tunnels, so this looks only at
/// the points around each stretch, and bores none where roads part.
pub(in crate::terrain) fn bore(
    points: &mut [RoadPoint],
    height: &TerrainHeight,
    others: impl Fn(Vec2, Vec2) -> Vec<Vec<RoadPoint>>,
) {
    let covered = |i: usize| {
        let (here, across) = (points[i], right(points, i) * BESIDE);
        let over = |at: Vec2| height.raw(at.x, at.y) - here.height;
        !here.bridge
            && over(here.position) > COVER[0]
            && over(here.position + across) > COVER[1]
            && over(here.position - across) > COVER[1]
            && wild(here.position, height)
    };
    let worthy = |&(first, last): &(usize, usize)| {
        let length: f32 = points[first..=last]
            .windows(2)
            .map(|pair| pair[0].position.distance(pair[1].position))
            .sum();
        let highest = points[first..=last]
            .iter()
            .map(|p| height.raw(p.position.x, p.position.y) - p.height)
            .fold(0.0, f32::max);
        first >= AROUND && last + AROUND < points.len() && length >= SHORTEST && highest >= HIGHEST
    };
    let found: Vec<(usize, usize)> = runs((0..points.len()).map(covered))
        .into_iter()
        .filter(worthy)
        .flat_map(|(first, last)| {
            // What is left of it clear of other roads.
            let clear = clear(points, first, last, &others);
            runs(clear.into_iter())
                .into_iter()
                .map(move |(a, b)| (first + a, first + b))
        })
        .filter(worthy)
        .collect();
    for (first, last) in found {
        // Portals lie halfway between the last covered point and the next.
        let mut along = vec![0.0; points.len()];
        for i in 1..points.len() {
            along[i] = along[i - 1] + points[i - 1].position.distance(points[i].position);
        }
        let start = along[first].midpoint(along[first - 1]);
        let end = along[last].midpoint(along[last + 1]);
        for (point, along) in points.iter_mut().zip(along) {
            let inside = (along - start).min(end - along);
            point.tunnel = point.tunnel.max(inside);
        }
    }
}

/// Whether the ground at `at` is as nature left it: clear of water, and of
/// what is levelled for places and the start.
fn wild(at: Vec2, height: &TerrainHeight) -> bool {
    at.length() > 100.0
        && !height.near_water(at, 12.0)
        && height.town_near(at).is_none()
        && height.place_at(at).is_none()
}

/// Which of `points[first..=last]` have no other road near. Where two roads
/// share a stretch, both come to the same: it is clear of either once they
/// part.
fn clear(
    points: &[RoadPoint],
    first: usize,
    last: usize,
    others: &impl Fn(Vec2, Vec2) -> Vec<Vec<RoadPoint>>,
) -> Vec<bool> {
    let stretch = &points[first..=last];
    let (low, high) = (stretch.iter()).fold((Vec2::MAX, Vec2::MIN), |(low, high), p| {
        (low.min(p.position), high.max(p.position))
    });
    let (low, high) = (low - ROAD_CLEAR, high + ROAD_CLEAR);
    let nearby = |road: &[RoadPoint]| -> Vec<Vec2> {
        (road.iter().map(|point| point.position))
            .filter(|at| at.cmpge(low).all() && at.cmple(high).all())
            .collect()
    };
    let within = |road: &[Vec2], at: Vec2, reach: f32| {
        (road.iter()).any(|point| point.distance_squared(at) < reach * reach)
    };
    let own = nearby(points);
    let mut clear = vec![true; stretch.len()];
    for other in others(low, high) {
        let other = nearby(&other);
        let apart = |road: &[Vec2], from: &[Vec2]| -> Vec<Vec2> {
            (road.iter().copied())
                .filter(|&at| !within(from, at, 0.1))
                .collect()
        };
        let (theirs, ours) = (apart(&other, &own), apart(&own, &other));
        for (clear, point) in clear.iter_mut().zip(stretch) {
            let at = point.position;
            *clear &= !within(&theirs, at, ROAD_CLEAR)
                && !(within(&other, at, 0.1) && within(&ours, at, ROAD_CLEAR));
        }
    }
    clear
}

/// The first and last index of each run of `true`.
fn runs(flags: impl Iterator<Item = bool>) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, _) in flags.enumerate().filter(|(_, flag)| *flag) {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == i => *last = i,
            _ => runs.push((i, i)),
        }
    }
    runs
}
