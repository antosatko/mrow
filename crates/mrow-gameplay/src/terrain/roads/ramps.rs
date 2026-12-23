//! Where ramp trucks park: now and then a road with a long, straight, gentle
//! stretch gets one on its shoulder, facing along the road, so a driver
//! sees it coming from far off and can line up for the jump. Chosen from
//! the road itself, so the same truck stands in the same place every time.

use bevy::prelude::*;

use super::{HALF_WIDTH, Road, SHOULDER};

/// Share of roads that get a ramp truck (where one fits at all).
const CHANCE: u64 = 50;
/// Road points (4 m apart) that must run straight and gentle on each side
/// of the ramp's foot: the run-up one way, the truck and its landing the
/// other, whichever way the truck faces.
const STRAIGHT: usize = 30;
/// Road points kept clear at each end, near the places the road joins.
const END_CLEAR: usize = 40;
/// Most a straight stretch's points may stray from its chord, in metres.
const STRAY: f32 = 1.5;
/// Steepest grade along the stretch.
const GRADE: f32 = 0.06;
/// Truck width; it stands with its outer side at the shoulder's edge.
pub const TRUCK_WIDTH: f32 = 2.8;

/// A ramp truck: the ramp's foot on the road surface, and the way it
/// faces (the way a car jumping it drives), level with the road's grade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub foot: Vec3,
    pub forward: Vec3,
}

/// The ramp truck on `road`, if it gets one.
pub(super) fn ramp(road: &Road) -> Option<Ramp> {
    if road.climb || !road.viaducts.is_empty() {
        return None;
    }
    let points = &road.points;
    let (first, last) = (*points.first()?, *points.last()?);
    let mut hash = mix(first.position.x.to_bits() as u64
        ^ (first.position.y.to_bits() as u64) << 32
        ^ mix(last.position.x.to_bits() as u64 ^ (last.position.y.to_bits() as u64) << 32));
    if hash % 100 >= CHANCE || points.len() < 2 * (END_CLEAR + STRAIGHT) {
        return None;
    }
    let fits = |index: usize| {
        let stretch = &points[index - STRAIGHT..=index + STRAIGHT];
        let (a, b) = (stretch[0].position, stretch[stretch.len() - 1].position);
        let chord = (b - a).normalize_or_zero();
        stretch.iter().all(|point| {
            !point.bridge
                && point.in_the_open()
                && (point.position - a).perp_dot(chord).abs() < STRAY
        }) && stretch.windows(2).all(|pair| {
            (pair[1].height - pair[0].height).abs()
                < GRADE * pair[0].position.distance(pair[1].position)
        })
    };
    let candidates: Vec<usize> = (END_CLEAR + STRAIGHT..points.len() - END_CLEAR - STRAIGHT)
        .filter(|&index| fits(index))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    hash = mix(hash);
    let index = candidates[(hash % candidates.len() as u64) as usize];
    // Either way along the road.
    let ahead = if hash & 1 << 40 == 0 { 7 } else { -7 };
    let foot = points[index];
    let toward = points[(index as isize + ahead) as usize];
    let forward = (toward.position.extend(toward.height).xzy()
        - foot.position.extend(foot.height).xzy())
    .normalize();
    // On the right-hand shoulder, its outer side at the shoulder's edge.
    let right = Vec3::new(-forward.z, 0.0, forward.x).normalize();
    let offset = HALF_WIDTH + SHOULDER - TRUCK_WIDTH / 2.0;
    Some(Ramp {
        foot: foot.position.extend(foot.height).xzy() + right * offset,
        forward,
    })
}

/// SplitMix64's finaliser: scrambles `value` into a well-spread hash.
pub(in crate::terrain) fn mix(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
