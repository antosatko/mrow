//! Where rivers join. Rivers are traced apart, so two that find the same
//! valley would run down it side by side as one wide, ragged band of
//! water. Instead a big river ends where it reaches a longer big river, and
//! a small river where it reaches a big one.

use bevy::{platform::collections::HashMap, prelude::*};

use super::{Lake, RiverPath, RiverPoint};

/// Side of the cells points are bucketed in for neighbour lookups.
const BUCKET: f32 = 32.0;
/// Widest a river gets, for how far apart touching points can be.
const WIDEST: f32 = 20.0;

/// The points of the rivers others may run into, bucketed by place.
pub(super) struct Joined<'a> {
    rivers: Vec<&'a [RiverPoint]>,
    buckets: HashMap<IVec2, Vec<(u32, u32)>>,
}

impl<'a> Joined<'a> {
    pub fn new(rivers: impl IntoIterator<Item = &'a [RiverPoint]>) -> Self {
        let rivers: Vec<&[RiverPoint]> = rivers.into_iter().collect();
        let mut buckets: HashMap<IVec2, Vec<(u32, u32)>> = HashMap::default();
        for (r, river) in rivers.iter().enumerate() {
            for (i, point) in river.iter().enumerate() {
                let cell = (point.position / BUCKET).floor().as_ivec2();
                buckets.entry(cell).or_default().push((r as u32, i as u32));
            }
        }
        Self { rivers, buckets }
    }

    /// The first point of `course` whose channel touches one of these
    /// rivers.
    pub fn joined_at(&self, course: &[RiverPoint]) -> Option<usize> {
        course.iter().position(|point| {
            let reach = point.width + WIDEST;
            let low = ((point.position - reach) / BUCKET).floor().as_ivec2();
            let high = ((point.position + reach) / BUCKET).floor().as_ivec2();
            (low.x..=high.x).any(|x| {
                (low.y..=high.y).any(|z| {
                    let near = self.buckets.get(&IVec2::new(x, z));
                    near.into_iter().flatten().any(|&(r, i)| {
                        let other = self.rivers[r as usize][i as usize];
                        let touch = point.width + other.width;
                        point.position.distance_squared(other.position) < touch * touch
                    })
                })
            })
        })
    }
}

/// `river` up to and with the point where it joins one of `into`, keeping
/// only the lakes still on it; `None` if nothing is left.
pub(super) fn cut(river: &RiverPath, into: &Joined) -> Option<RiverPath> {
    let Some(end) = into.joined_at(&river.points) else {
        return Some(river.clone());
    };
    let points = river.points[..=end].to_vec();
    if points.len() < 2 {
        return None;
    }
    let on_course = |lake: &Lake| {
        let reach = lake.radius * Lake::SPREAD + WIDEST;
        (points.iter()).any(|point| point.position.distance(lake.center) < reach)
    };
    let lakes = river.lakes.iter().copied().filter(on_course).collect();
    Some(RiverPath { points, lakes })
}
