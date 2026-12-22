//! Shared trunks: where a road leaves a site alongside an earlier road from
//! the same site, it takes that road's points exactly (position, height,
//! bridges) up to the last place the two come within `SNAP` of each other,
//! then eases off onto its own course, so the two read as one road that
//! forks instead of two that part and cross again.

use bevy::prelude::*;

use super::{RoadPoint, tunnels};
use crate::terrain::smoothstep;

/// How close a road must run to a trunk to join it, in metres.
const SNAP: f32 = 25.0;
/// How far a road may stray from a trunk and still rejoin it, in metres.
const APART: f32 = 120.0;
/// Longest the trunk's way to a later meeting may be, as a share of the
/// road's own way there.
const DETOUR: f32 = 1.3;
/// Points over which a fork eases from the trunk onto its own course.
const EASE: usize = 12;
/// Points of its own a road keeps at its far end, to ease off the trunk and
/// then come straight into the place there.
const ARRIVAL: usize = EASE + 16;
/// How close two roads' river crossings must be to share one bridge.
const SHARE: f32 = 40.0;
/// Longest step a road may take between points (they are 4 m apart).
const JUMP: f32 = 16.0;

/// `road` (from the shared site outward) following `trunk` (from the same
/// site) as far as it runs alongside it.
pub(super) fn follow(road: &[RoadPoint], trunk: &[RoadPoint]) -> Vec<RoadPoint> {
    // Out of the other side of the place.
    if let ([a, b, ..], [c, d, ..]) = (road, trunk)
        && (b.position - a.position).dot(d.position - c.position) < 0.0
    {
        return road.to_vec();
    }
    let joined = follow_unchecked(road, trunk);
    if sound(&joined, road) {
        joined
    } else {
        road.to_vec()
    }
}

fn follow_unchecked(road: &[RoadPoint], trunk: &[RoadPoint]) -> Vec<RoadPoint> {
    if trunk.len() < 2 {
        return road.to_vec();
    }
    let alongside = road
        .iter()
        .map(|point| nearest(trunk, point.position))
        .take_while(|near| near.0 < APART)
        .enumerate()
        .filter(|(index, near)| {
            index + ARRIVAL < road.len()
                && near.0 < SNAP
                && near.1 as f32 <= *index as f32 * DETOUR + EASE as f32
        })
        .last()
        .map_or(0, |(index, _)| index + 1);
    // Joining only at the very end, or for the whole way, is no fork.
    if alongside < 4 || alongside >= road.len() - 1 {
        return road.to_vec();
    }
    let (_, segment, point) = nearest(trunk, road[alongside - 1].position);
    let mut joined: Vec<RoadPoint> = trunk[..=segment].to_vec();
    let mut resume = alongside;
    // A fork just short of a river would cross it on a second bridge beside
    // the trunk's: take the trunk's bridge, and fork on the far bank.
    let ahead = segment + 1..(segment + 1 + EASE + 6).min(trunk.len());
    if let Some(mut end) = ahead.filter(|&index| trunk[index].bridge).next_back() {
        while end + 1 < trunk.len() && trunk[end + 1].bridge {
            end += 1;
        }
        let past = (end + 4).min(trunk.len() - 1);
        joined = trunk[..=past].to_vec();
        let at = trunk[past].position;
        resume = (alongside..road.len())
            .min_by(|&a, &b| {
                road[a]
                    .position
                    .distance(at)
                    .total_cmp(&road[b].position.distance(at))
            })
            .unwrap_or(alongside);
        // Past the road's own crossing, if it lies just beyond.
        while resume < road.len() - 1
            && road[resume..(resume + EASE).min(road.len())]
                .iter()
                .any(|p| p.bridge)
        {
            resume += 1;
        }
    } else {
        joined.push(point);
    }
    for (step, own) in road[resume..].iter().enumerate() {
        let ease = smoothstep(0.0, 1.0, (step + 1) as f32 / EASE as f32);
        if ease >= 1.0 {
            joined.push(*own);
            continue;
        }
        let (_, _, on_trunk) = nearest(trunk, own.position);
        joined.push(RoadPoint {
            position: on_trunk.position.lerp(own.position, ease),
            height: on_trunk.height + (own.height - on_trunk.height) * ease,
            bridge: own.bridge && on_trunk.bridge,
            track: 0.0,
            canal: 0.0,
            rest: 0.0,
            tunnel: tunnels::OPEN,
            tilt: Vec2::ZERO,
        });
    }
    joined
}

/// `road` crossing rivers on `trunk`'s bridges wherever it would otherwise
/// cross within `SHARE` of one: it eases onto the trunk before the bridge
/// and back onto its own course after, so two roads that meet at a river
/// share one bridge rather than building two side by side.
pub(super) fn share_crossings(road: &[RoadPoint], trunk: &[RoadPoint]) -> Vec<RoadPoint> {
    let shared = share_unchecked(road, trunk);
    if sound(&shared, road) {
        shared
    } else {
        road.to_vec()
    }
}

/// Whether `points`, a merge of `road` with a trunk, went right: it ends where
/// `road` does, has no step longer than `JUMP` (joining a trunk out of order
/// would leave one) and never doubles back.
fn sound(points: &[RoadPoint], road: &[RoadPoint]) -> bool {
    let end = |points: &[RoadPoint]| points.last().map(|point| point.position);
    let ways = || {
        points
            .windows(2)
            .map(|pair| pair[1].position - pair[0].position)
    };
    end(points) == end(road)
        && ways().all(|way| way.length() < JUMP)
        && ways().zip(ways().skip(1)).all(|(a, b)| a.dot(b) >= 0.0)
}

fn share_unchecked(road: &[RoadPoint], trunk: &[RoadPoint]) -> Vec<RoadPoint> {
    let mut road = road.to_vec();
    if trunk.len() < 2 {
        return road;
    }
    for (first, last) in runs(trunk) {
        let middle = (trunk[first].position + trunk[last].position) / 2.0;
        let Some((own_first, own_last)) = runs(&road)
            .into_iter()
            .find(|&(a, b)| ((road[a].position + road[b].position) / 2.0).distance(middle) < SHARE)
        else {
            continue;
        };
        // The trunk from a little before its bridge to a little after.
        let (from, to) = (first.saturating_sub(2), (last + 2).min(trunk.len() - 1));
        let before = own_first.saturating_sub(2);
        let after = (own_last + 2).min(road.len() - 1);
        let mut merged: Vec<RoadPoint> = Vec::with_capacity(road.len());
        // Ease in over the points before, onto the trunk.
        let lead = before.saturating_sub(EASE);
        merged.extend_from_slice(&road[..lead]);
        for (step, own) in road[lead..before].iter().enumerate() {
            let toward = smoothstep(0.0, 1.0, (step + 1) as f32 / (EASE + 1) as f32);
            merged.push(blend(*own, nearest(trunk, own.position).2, toward));
        }
        merged.extend_from_slice(&trunk[from..=to]);
        // And back off it over the points after.
        let tail = (after + EASE).min(road.len() - 1);
        for (step, own) in road[after + 1..=tail].iter().enumerate() {
            let toward = smoothstep(0.0, 1.0, 1.0 - (step + 1) as f32 / (EASE + 1) as f32);
            merged.push(blend(*own, nearest(trunk, own.position).2, toward));
        }
        merged.extend_from_slice(&road[tail + 1..]);
        road = merged;
    }
    road
}

/// The runs of bridge points in `points`: first and last index of each.
fn runs(points: &[RoadPoint]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, point) in points.iter().enumerate() {
        match (point.bridge, start) {
            (true, None) => start = Some(index),
            (false, Some(first)) => {
                runs.push((first, index - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(first) = start {
        runs.push((first, points.len() - 1));
    }
    runs
}

/// `own` moved `toward` (0 to 1) onto `trunk`'s point beside it, never a
/// bridge (the eases lie on land either side of the crossing).
fn blend(own: RoadPoint, trunk: RoadPoint, toward: f32) -> RoadPoint {
    RoadPoint {
        position: own.position.lerp(trunk.position, toward),
        height: own.height + (trunk.height - own.height) * toward,
        bridge: false,
        track: 0.0,
        canal: 0.0,
        rest: 0.0,
        tunnel: tunnels::OPEN,
        tilt: Vec2::ZERO,
    }
}

/// Distance from `at` to the trunk, the index of the nearest segment's
/// first point, and the trunk's point there.
fn nearest(trunk: &[RoadPoint], at: Vec2) -> (f32, usize, RoadPoint) {
    let mut best = (f32::INFINITY, 0, trunk[0]);
    for (index, pair) in trunk.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let along = b.position - a.position;
        let t = ((at - a.position).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let position = a.position + along * t;
        let distance = at.distance(position);
        if distance < best.0 {
            best = (
                distance,
                index,
                RoadPoint {
                    position,
                    height: a.height + (b.height - a.height) * t,
                    bridge: a.bridge && b.bridge,
                    track: 0.0,
                    canal: 0.0,
                    rest: 0.0,
                    tunnel: tunnels::OPEN,
                    tilt: Vec2::ZERO,
                },
            );
        }
    }
    best
}
