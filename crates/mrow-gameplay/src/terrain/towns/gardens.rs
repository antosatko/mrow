//! The gardens of the suburbs: every house's own fence, wall or hedge along
//! the street with a gap for its path, fences between neighbours, and now
//! and then a car on a drive beside the house.

use bevy::prelude::*;

use super::{
    geometry::{Corner, inside, segment_distance},
    houses::{Block, Building, Style},
    things::{Thing, run},
};
use crate::terrain::{SplitMix, fixtures::Fixture};

/// Length of a piece of any fence.
const PIECE: f32 = 2.4;
/// Half the gap for a garden path, and for a drive.
const GATE: f32 = 0.95;
const DRIVE: f32 = 1.7;
/// Models of parked cars.
pub(super) const CARS: u32 = 5;

/// A paved strip from the pavement to a house: its ends and half its width.
#[derive(Clone, Copy, Debug)]
pub(super) struct Strip {
    pub from: Vec2,
    pub to: Vec2,
    pub half: f32,
}

/// Lays out the gardens of a block lined with villas.
pub(super) fn fence(block: &mut Block, corners: &[Corner], rng: &mut SplitMix) {
    let n = corners.len();
    let houses: Vec<Building> = (block.buildings.iter())
        .filter(|house| house.style == Style::Suburb)
        .cloned()
        .collect();
    for i in 0..n {
        let (a, b) = (corners[i].at, corners[(i + 1) % n].at);
        if !corners[i].street || a.distance(b) < 6.0 {
            continue;
        }
        let along = (b - a).normalize_or(Vec2::X);
        let inward = along.perp();
        // The houses that front this side, in order: how far along their
        // middles are, half their width, and how far back they stand.
        let mut row: Vec<(f32, f32, f32)> = (houses.iter())
            .filter_map(|house| {
                let front = house.corners[0].midpoint(house.corners[1]);
                let faces = (house.corners[1] - house.corners[0]).normalize_or_zero();
                let back = (front - a).dot(inward);
                let t = (front - a).dot(along);
                (faces.dot(along) > 0.9
                    && (0.0..12.0).contains(&back)
                    && (0.0..a.distance(b)).contains(&t))
                .then_some((t, house.size().x / 2.0, back))
            })
            .collect();
        row.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, &(t, half, back)) in row.iter().enumerate() {
            let start = match k {
                0 => 0.0,
                _ => (row[k - 1].0 + row[k - 1].1 + t - half) / 2.0,
            };
            let end = match row.get(k + 1) {
                Some(next) => (t + half + next.0 - next.1) / 2.0,
                None => a.distance(b),
            };
            // No garden wider than its house warrants.
            let (start, end) = (start.max(t - half - 9.0), end.min(t + half + 9.0));
            let kind = match (rng.unit() * 10.0) as u32 {
                0..3 => 0,
                3..5 => 1,
                5..8 => 2,
                _ => 3,
            };
            let on = |t: f32, back: f32| a + along * t + inward * back;
            let mut gaps = vec![(t, GATE)];
            block.strips.push(Strip {
                from: on(t, -0.1),
                to: on(t, back),
                half: 0.75,
            });
            let beside = t + half + 2.3;
            if end - beside > DRIVE * 0.9 && rng.unit() < 0.45 {
                gaps.push((beside, DRIVE));
                block.strips.push(Strip {
                    from: on(beside, -0.1),
                    to: on(beside, back + 5.5),
                    half: 1.45,
                });
                if rng.unit() < 0.7 {
                    let at = on(beside, back + 2.6);
                    let nose = if rng.unit() < 0.5 { inward } else { -inward };
                    let car = Thing::facing(Fixture::ParkedCar, at, nose, rng.next() as u32 % CARS);
                    block.things.push(car);
                }
            }
            let mut from = start;
            for (gap, wide) in gaps {
                if gap - wide > from + 0.5 {
                    let piece = run(
                        Fixture::GardenFence,
                        on(from, 0.2),
                        on(gap - wide, 0.2),
                        PIECE,
                        kind,
                    );
                    block.things.extend(piece);
                }
                from = gap + wide;
            }
            if end > from + 0.5 {
                let piece = run(
                    Fixture::GardenFence,
                    on(from, 0.2),
                    on(end, 0.2),
                    PIECE,
                    kind,
                );
                block.things.extend(piece);
            }
            // Between this garden and the next.
            if k + 1 < row.len() && rng.unit() < 0.75 {
                let kind = if rng.unit() < 0.5 { 2 } else { 3 };
                let (near, far) = (on(end, 1.2), on(end, back + 10.0));
                let clear = inside(&block.plot, far)
                    && (houses.iter()).all(|house| {
                        segment_distance(house.center(), near, far)
                            > house.size().min_element() / 2.0 + 0.5
                    });
                if clear {
                    let piece = run(Fixture::GardenFence, near, far, PIECE, kind);
                    block.things.extend(piece);
                }
            }
        }
    }
    let strips = &block.strips;
    let on_strip = |at: Vec2| {
        (strips.iter()).any(|strip| segment_distance(at, strip.from, strip.to) < strip.half + 1.2)
    };
    block.trees.retain(|(at, _)| !on_strip(*at));
}
