//! Land shaped along one side of a road, such as a canal or a lay-by: how
//! much of it reaches a point.

use bevy::prelude::*;

use super::{HALF_WIDTH, RoadPoint, RoadSegment, SHOULDER, smoothstep};

/// The strip at a point.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    /// How much of it there is, 0 to 1: it tapers off at its ends.
    pub amount: f32,
    /// Distance from its road's middle, and the road's height.
    pub distance: f32,
    pub road: f32,
}

/// The strip within `reach` of its road that reaches `point` most, from the
/// roads in `segments`. `share` is how much of one a road point has, above 0
/// on its right and below on its left. Each road's segments follow each other
/// there.
pub(super) fn among(
    segments: &[RoadSegment],
    point: Vec2,
    reach: f32,
    share: impl Fn(&RoadPoint) -> f32,
) -> Option<Strip> {
    // The nearest point of each road, with the strip on this side of it.
    let mut roads: Vec<Strip> = Vec::new();
    let mut end = Vec2::NAN;
    for segment in segments {
        let (distance, road) = segment.nearest(point);
        let along = segment.1.position - segment.0.position;
        let side = along.perp_dot(point - segment.0.position).signum();
        let strip = Strip {
            amount: (share(&road) * side).max(0.0),
            distance,
            road: road.height,
        };
        match roads.last_mut() {
            Some(last) if end == segment.0.position => {
                if distance < last.distance {
                    *last = strip;
                }
            }
            _ => roads.push(strip),
        }
        end = segment.1.position;
    }
    // It fades out towards the shoulder of any other road. Roads that
    // share a trunk lie at one distance and leave it whole.
    let open = |strip: &Strip| {
        let closed = |other: &Strip| {
            let apart = smoothstep(0.0, 1.5, (other.distance - strip.distance).abs());
            let edge = HALF_WIDTH + SHOULDER;
            apart * smoothstep(edge + 14.0, edge + 1.0, other.distance)
        };
        roads.iter().map(|o| 1.0 - closed(o)).product::<f32>()
    };
    roads
        .iter()
        .filter(|strip| strip.amount > 0.0 && strip.distance < reach)
        .map(|strip| Strip {
            amount: strip.amount * open(strip),
            ..*strip
        })
        .max_by(|a, b| a.amount.total_cmp(&b.amount))
        .filter(|strip| strip.amount > 0.0)
}
