//! Where roads that were laid apart meet: the height they agree on there.

use std::sync::Arc;

use bevy::prelude::*;

use super::{RoadMap, RoadPoint, RoadSegment, flat, key_of, ordered, pairs_near};
use crate::terrain::{Site, SiteKind, TerrainHeight, smoothstep};

/// Side of the squares junctions are looked for in, in metres.
const SQUARE: f32 = 256.0;
/// Roads whose middles come this close share their surface.
const TOUCH: f32 = 5.0;
/// Less than this between two roads is no step.
const STEP: f32 = 0.3;
/// Between junctions along two roads that run side by side.
const APART: f32 = 24.0;
/// A junction is level this far out.
const LEVEL: f32 = 8.0;
/// Nearest and furthest the roads are back at their own heights.
const REACH: [f32; 2] = [36.0, 96.0];

/// A place where two roads would lie at different heights: the slope they
/// share there instead.
#[derive(Clone, Copy, Debug)]
pub(super) struct Junction {
    at: Vec2,
    height: f32,
    /// Its rise per metre.
    slope: Vec2,
    /// How far out it moves the roads, and by how much at most.
    reach: f32,
    most: f32,
}

impl Junction {
    /// What brings a road that would lie at `height` at `at` to this slope,
    /// and how much of that counts there, 0 to 1. Roads far over or under it
    /// are left alone.
    fn pull(&self, at: Vec2, height: f32) -> (f32, f32) {
        let away = self.at.distance(at);
        let off = self.height + self.slope.dot(at - self.at) - height;
        let over = self.most + 0.1 * away;
        let share =
            smoothstep(self.reach, LEVEL, away) * smoothstep(over + 5.0, over + 1.0, off.abs());
        (off.clamp(-self.most, self.most), share)
    }
}

impl RoadMap {
    /// Brings `points` to the slope of each junction they pass. What
    /// happens to a point depends only on where it lies, so roads that share
    /// a trunk still agree, and part from it without a step.
    pub(super) fn level(&self, points: &mut [RoadPoint], height: &TerrainHeight) {
        let mut squares: Vec<IVec2> = Vec::new();
        for point in points.iter() {
            let low = ((point.position - REACH[1]) / SQUARE).floor().as_ivec2();
            let high = ((point.position + REACH[1]) / SQUARE).floor().as_ivec2();
            for x in low.x..=high.x {
                for z in low.y..=high.y {
                    let square = IVec2::new(x, z);
                    if !squares.contains(&square) {
                        squares.push(square);
                    }
                }
            }
        }
        // In one order for every road.
        squares.sort_by_key(|square| (square.x, square.y));
        let junctions: Vec<Junction> = squares
            .into_iter()
            .flat_map(|square| self.junctions(square, height).to_vec())
            .collect();
        for point in points {
            // The nearer a junction, the more it counts; at one, only it.
            let (mut most, mut total, mut sum) = (0.0f32, 0.0, 0.0);
            for junction in &junctions {
                let (off, share) = junction.pull(point.position, point.height);
                let weight = share / (1.001 - share);
                most = most.max(share);
                total += weight;
                sum += weight * off;
            }
            if total > 0.0 {
                point.height += sum / total * most;
            }
        }
    }

    /// The junctions in `square`, cached.
    fn junctions(&self, square: IVec2, height: &TerrainHeight) -> Arc<[Junction]> {
        self.junctions.get_or_init(square, || {
            let low = square.as_vec2() * SQUARE;
            let high = low + SQUARE;
            let mut pairs = pairs_near(low, high, height);
            pairs.sort_by_key(|(a, b)| flat(key_of(a, b)));
            let roads: Vec<_> = pairs
                .iter()
                .filter_map(|(a, b)| {
                    let (a, b) = ordered(a, b);
                    let points = self.merged(a, b, height)?;
                    // The stretch in and around the square.
                    let near = |p: &RoadPoint| {
                        p.position.cmpge(low - TOUCH * 2.0).all()
                            && p.position.cmple(high + TOUCH * 2.0).all()
                    };
                    points.iter().any(near).then_some((points, [a.1, b.1]))
                })
                .collect();
            let mut found = Vec::new();
            for (index, (road, sites)) in roads.iter().enumerate() {
                for (other, others) in &roads[index + 1..] {
                    let sites = [sites[0], sites[1], others[0], others[1]];
                    let touching = touching(road, other, low, high);
                    let meet = |touch| meet([road, other], touch, &sites);
                    found.extend(touching.into_iter().filter_map(meet));
                }
            }
            found.into()
        })
    }
}

/// A road where another touches it, and its rise per metre along its way.
type Touch = (RoadPoint, Vec2, f32);

/// A road at `point` between its points `from` and `to`.
fn touch(point: RoadPoint, from: RoadPoint, to: RoadPoint) -> Touch {
    let way = to.position - from.position;
    let length = way.length().max(0.1);
    (point, way / length, (to.height - from.height) / length)
}

/// Where `road` touches `other` between `low` and `high` at another height,
/// the closest first, `APART` from each other.
fn touching(road: &[RoadPoint], other: &[RoadPoint], low: Vec2, high: Vec2) -> Vec<[Touch; 2]> {
    let mut close: Vec<(f32, [Touch; 2])> = Vec::new();
    for (index, point) in road.iter().enumerate() {
        if !(point.position.cmpge(low).all() && point.position.cmplt(high).all()) {
            continue;
        }
        for pair in other.windows(2) {
            // Points lie 4 m apart, at most 16 m where roads join.
            if pair[0].position.distance_squared(point.position) > 441.0 {
                continue;
            }
            let (away, there) = RoadSegment(pair[0], pair[1]).nearest(point.position);
            if away < TOUCH && (there.height - point.height).abs() > STEP {
                let from = road[index.saturating_sub(1)];
                let to = road[(index + 1).min(road.len() - 1)];
                close.push((
                    away,
                    [touch(*point, from, to), touch(there, pair[0], pair[1])],
                ));
            }
        }
    }
    close.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut kept: Vec<[Touch; 2]> = Vec::new();
    for (_, touch) in close {
        let at = touch[0].0.position;
        if (kept.iter()).all(|[(other, ..), _]| other.position.distance(at) > APART) {
            kept.push(touch);
        }
    }
    kept
}

/// The slope that rises by `grades` along the unit vectors `ways`, or evenly
/// where those run nearly the same way.
fn slope(ways: [Vec2; 2], grades: [f32; 2]) -> Vec2 {
    let [a, mut b] = ways;
    let mut grade = grades[1];
    let across = a.perp_dot(b);
    if across.abs() > 0.4 {
        return Vec2::new(grades[0] * b.y - grade * a.y, grade * a.x - grades[0] * b.x) / across;
    }
    if a.dot(b) < 0.0 {
        (b, grade) = (-b, -grade);
    }
    (a + b).normalize_or_zero() * (grades[0] + grade) / 2.0
}

/// The junction of two `roads` that touch, if they can be moved there: a
/// place's ground stays, and so does a bridge.
fn meet(roads: [&[RoadPoint]; 2], touch: [Touch; 2], sites: &[Site]) -> Option<Junction> {
    let at = touch[0].0.position.midpoint(touch[1].0.position);
    let [a, b] =
        touch.map(|(point, way, grade)| point.height + (at - point.position).dot(way) * grade);
    // Clear of the ground of the places the roads join.
    let ground = (sites.iter())
        .filter(|site| site.kind != SiteKind::Town)
        .map(|site| site.center.distance(at) - site.radius())
        .fold(f32::INFINITY, f32::min);
    if ground < LEVEL {
        return None;
    }
    let decks = roads.map(|road| {
        (road.iter().filter(|point| point.bridge))
            .map(|point| point.position.distance(at))
            .fold(f32::INFINITY, f32::min)
    });
    let height = match decks.map(|deck| deck < REACH[0]) {
        [true, false] => a,
        [false, true] => b,
        // Between two decks, neither sinks to the water.
        [true, true] => a.max(b),
        [false, false] => a.midpoint(b),
    };
    let most = (a - height).abs().max((b - height).abs());
    // At most 7.5 % on top of the roads' own grade.
    let wanted = (REACH[0] + most * 20.0).min(REACH[1]);
    // A deck further off than that stays as it is.
    let decks = decks.into_iter().filter(|deck| *deck >= REACH[0]);
    let clear = decks.fold(ground, f32::min);
    Some(Junction {
        at,
        height,
        slope: slope(touch.map(|touch| touch.1), touch.map(|touch| touch.2)),
        reach: wanted.min(clear).max(LEVEL + 4.0),
        most,
    })
}
