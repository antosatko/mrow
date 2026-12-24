//! The enemies' way: along a town's streets to where they want to be, and
//! round whatever stands before them elsewhere.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{layers::GameLayer, terrain::Terrain};

/// Seconds between two looks for the way through a town.
const RENEW: f32 = 1.1;
/// Speeds (m/s) down a straight street and round its tightest corner.
const STREET_SPEED: f32 = 23.0;
const CORNER_SPEED: f32 = 7.5;
/// The turn (radians) that calls for `CORNER_SPEED`.
const CORNER: f32 = 1.2;
/// Ways looked at round an obstacle, off the one wanted, in radians.
const ROUND: [f32; 9] = [0.0, 0.35, -0.35, 0.7, -0.7, 1.15, -1.15, 1.7, -1.7];
/// Metres of free way that a radian of detour is worth.
const DETOUR: f32 = 5.0;

/// The streets an enemy follows, about 4 m from point to point.
#[derive(Debug, Default)]
pub(super) struct Route {
    points: Vec<Vec3>,
    age: f32,
}

impl Route {
    /// One whose first look comes at its own time, so that they do not all
    /// look in the same frame.
    pub(super) fn staggered(share: f32) -> Self {
        Self {
            points: Vec::new(),
            age: RENEW * share,
        }
    }

    /// Where to steer and how fast on the way from `from` to `to`, while it
    /// leads through a town.
    pub(super) fn follow(
        &mut self,
        terrain: &Terrain,
        (from, to): (Vec3, Vec3),
        speed: f32,
        dt: f32,
    ) -> Option<(Vec3, f32)> {
        self.age += dt;
        if self.age > RENEW {
            self.age = 0.0;
            self.points = terrain
                .height
                .town_near(from.xz())
                .map(|town| town.way(from.xz(), to.xz()))
                .unwrap_or_default();
            // It ends at a junction, which may lie past the goal.
            if let Some(end) = nearest(&self.points, to) {
                self.points.truncate(end + 1);
            }
        }
        let at = nearest(&self.points, from)?;
        let left = self.points.len() - 1 - at;
        if left < 2 {
            return None;
        }
        let point = |ahead: usize| self.points[(at + ahead).min(self.points.len() - 1)];
        let ahead = 2 + (speed.max(0.0) * 0.1) as usize;
        let near = (point(ahead) - point(0)).xz();
        let far = (point(ahead + 4) - point(ahead)).xz();
        let turn = if far.length_squared() > 0.1 {
            near.angle_to(far).abs()
        } else {
            0.0
        };
        let wanted = STREET_SPEED.lerp(CORNER_SPEED, (turn / CORNER).min(1.0));
        Some((point(ahead), wanted))
    }
}

fn nearest(points: &[Vec3], to: Vec3) -> Option<usize> {
    let off = |i: &usize| points[*i].xz().distance_squared(to.xz());
    (0..points.len()).min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// Free metres ahead of `from` along `way`, at most `look`. Slopes that can
/// be driven up are free.
fn free(spatial: &SpatialQuery, from: Vec3, way: Vec3, look: f32) -> f32 {
    let Ok(way) = Dir3::new(way) else {
        return look;
    };
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    match spatial.cast_ray(from + Vec3::Y * 0.2, way, look, true, &filter) {
        Some(hit) if hit.normal.y.abs() < 0.55 => hit.distance,
        _ => look,
    }
}

/// Whether nothing solid is between two points.
pub(super) fn in_sight(spatial: &SpatialQuery, from: Vec3, to: Vec3) -> bool {
    let (from, to) = (from + Vec3::Y * 1.1, to + Vec3::Y * 0.6);
    let Ok((way, length)) = Dir3::new_and_length(to - from) else {
        return true;
    };
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    spatial.cast_ray(from, way, length, true, &filter).is_none()
}

/// The way nearest to `wanted` (level, of length 1) that is free for `look`
/// metres, or the freest.
pub(super) fn around(spatial: &SpatialQuery, from: Vec3, wanted: Vec3, look: f32) -> Vec3 {
    let mut best = (f32::MIN, wanted);
    for off in ROUND {
        let way = Quat::from_rotation_y(off) * wanted;
        let open = free(spatial, from, way, look);
        if open >= look {
            return way;
        }
        let worth = open - off.abs() * DETOUR;
        if worth > best.0 {
            best = (worth, way);
        }
    }
    best.1
}
