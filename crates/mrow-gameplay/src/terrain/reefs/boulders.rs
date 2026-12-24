//! Loose boulders of the Reefs: fallen under the cliffs, dumped along the
//! earth pier's flanks, and strewn over the cove's beach.

use bevy::prelude::*;

use super::{
    WATER_LEVEL,
    ground::{Ground, LAND},
    layout::Layout,
};
use crate::terrain::{SplitMix, solids::surface::Shape};

#[derive(Clone, Copy, Debug)]
pub(super) struct Boulder {
    pub at: Vec3,
    pub r: f32,
}

/// Boulders that are built together, and the bounds they lie in.
#[derive(Clone, Debug)]
pub(super) struct Heap {
    pub boulders: Vec<Boulder>,
    pub low: Vec2,
    pub high: Vec2,
}

/// Longest side of a heap's bounds, about, in metres.
const HEAP: f32 = 60.0;

/// Every boulder of a coast, in heaps by where they lie.
pub(super) fn strew(
    ground: &Ground,
    layout: &Layout,
    taken: &dyn Fn(Vec2) -> bool,
    rng: &mut SplitMix,
) -> Vec<Heap> {
    let mut all = Vec::new();
    let mut lay = |at: Vec2, r: f32, sunk: f32| {
        let y = ground.at(at, LAND, layout);
        if y > WATER_LEVEL - 3.2 {
            let at = at.extend(y + r * (0.45 - sunk)).xzy();
            all.push(Boulder { at, r });
        }
    };
    // Along both flanks of the pier and round its head: big ones low down.
    let pier = &layout.pier;
    let across = pier.way.perp();
    for _ in 0..330 {
        let low = rng.unit();
        let r = 0.45 + 0.75 * rng.unit() * (0.4 + 0.6 * low);
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let along = 5.0 + rng.unit() * (pier.length - 9.0);
        let off = 3.6 + 0.9 + low * 4.2;
        let at = if rng.unit() < 0.7 {
            pier.root + pier.way * along + across * side * off
        } else {
            pier.end() + Vec2::from_angle(rng.unit() * std::f32::consts::TAU) * (off + 4.6)
        };
        if !pier.takes(at, r * 0.6) {
            lay(at, r, 0.1);
        }
    }
    // Fallen from the cliff, thickest here and there.
    for _ in 0..520 {
        let x = (rng.unit() - 0.5) * 840.0;
        let thick = ground.n(Vec2::new(x, 0.0), 45.0, 25.0);
        if ground.in_cove(x) > 0.02 || thick < rng.unit() * 0.9 - 0.45 {
            continue;
        }
        let out = 1.0 + rng.unit().powi(2) * 13.0;
        let r = 0.6 + rng.unit().powi(3) * 2.6;
        let at = Vec2::new(x, ground.coast(x) + out);
        if !taken(at) {
            lay(at, r, 0.05);
        }
    }
    // On the beach, mostly to its sides.
    for _ in 0..110 {
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let x = ground.cove + side * (10.0 + 34.0 * rng.unit().sqrt());
        let at = Vec2::new(x, ground.coast(x) + 9.0 - rng.unit() * 24.0);
        let r = 0.25 + rng.unit().powi(3) * 1.5;
        if !pier.takes(at, 5.0) && layout.road.off(at, 6.0) > 5.0 && !taken(at) {
            lay(at, r, 0.2);
        }
    }

    let mut heaps: std::collections::BTreeMap<(i32, i32), Vec<Boulder>> = default();
    for boulder in all {
        let place = (boulder.at.xz() / HEAP).floor().as_ivec2();
        heaps.entry((place.x, place.y)).or_default().push(boulder);
    }
    (heaps.into_values())
        .map(|boulders| {
            let low = boulders.iter().map(|b| b.at.xz() - b.r * 1.3);
            let high = boulders.iter().map(|b| b.at.xz() + b.r * 1.3);
            Heap {
                low: low.reduce(Vec2::min).unwrap_or_default(),
                high: high.reduce(Vec2::max).unwrap_or_default(),
                boulders,
            }
        })
        .collect()
}

/// A heap's mesh: each boulder a ball broken flat on several sides.
pub(super) fn mesh(heap: &Heap, seed: u32, fine: bool) -> Shape {
    let mut shape = Shape::default();
    for boulder in &heap.boulders {
        let place = (boulder.at.xz() * 16.0).round().as_ivec2();
        let mut rng = SplitMix::new(seed, place);
        let ball = |rng: &mut SplitMix| {
            Vec3::new(rng.unit() - 0.5, rng.unit() - 0.5, rng.unit() - 0.5).normalize_or(Vec3::Y)
        };
        let cuts: Vec<_> = (0..9)
            .map(|_| (ball(&mut rng), 0.62 + 0.3 * rng.unit()))
            .collect();
        let squash = Vec3::new(1.0 + 0.35 * rng.unit(), 0.72 + 0.2 * rng.unit(), 1.0);
        let turn = Quat::from_rotation_y(rng.unit() * std::f32::consts::TAU)
            * Quat::from_rotation_x((rng.unit() - 0.5) * 0.7);
        // The small ones can do with fewer faces.
        let rows = if fine && boulder.r > 0.8 { 7 } else { 4 };
        ball_mesh(&mut shape, rows, |way| {
            let mut far = 1.12f32;
            for (cut, depth) in &cuts {
                let facing = way.dot(*cut);
                if facing > 0.05 {
                    far = far.min(depth / facing);
                }
            }
            boulder.at + turn * (way * far * squash) * boulder.r
        });
    }
    shape
}

/// Adds a ball of `rows` rows, each point put where `place` says.
fn ball_mesh(shape: &mut Shape, rows: u32, place: impl Fn(Vec3) -> Vec3) {
    let around = rows * 2;
    let way = |row: u32, k: u32| {
        let (up, out) = (row as f32 / rows as f32 * std::f32::consts::PI).sin_cos();
        let turn = Vec2::from_angle((k % around) as f32 / around as f32 * std::f32::consts::TAU);
        Vec3::new(turn.x * up, out, turn.y * up)
    };
    let first = shape.positions.len() as u32;
    for row in 0..=rows {
        for k in 0..around {
            let ahead = way(row, k);
            // Its slope, from two points beside it.
            let side = ahead.any_orthonormal_vector();
            let other = ahead.cross(side);
            let near = |by: Vec3| place((ahead + by * 0.12).normalize());
            let normal = (near(side) - near(-side)).cross(near(other) - near(-other));
            let normal = normal.normalize_or(ahead);
            let normal = if normal.dot(ahead) < 0.0 {
                -normal
            } else {
                normal
            };
            // The underside lies in the dark.
            let air = 0.35 + 0.65 * ((ahead.y + 0.7) / 1.1).clamp(0.0, 1.0);
            shape.push(place(ahead), normal, Vec2::new(air, 0.0));
        }
    }
    for row in 0..rows {
        for k in 0..around {
            let (a, b) = (row * around + k, row * around + (k + 1) % around);
            let (c, d) = (a + around, b + around);
            shape.indices.extend([a, b, c, b, d, c].map(|i| first + i));
        }
    }
}
