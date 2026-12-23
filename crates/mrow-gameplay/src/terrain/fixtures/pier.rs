//! What a car drives on and bumps into on the pier's two halves, laid to the
//! measures of `tools/blender_pier.py`.

use avian3d::prelude::Collider;
use bevy::prelude::*;

/// Length of a half, half the deck's width, and where the landing place of
/// the head starts and half its width.
const LONG: f32 = 40.0;
const HALF: f32 = 3.3;
const HEAD: f32 = 27.0;
const WIDE: f32 = 8.0;

/// The solid shape of the half from the shore, or of the `head`.
pub(super) fn shape(head: bool) -> Collider {
    let mut parts = Vec::new();
    // From corner to corner.
    let mut block = |a: Vec3, b: Vec3| {
        let size = (b - a).abs();
        let solid = Collider::cuboid(size.x, size.y, size.z);
        parts.push((a.midpoint(b), Quat::IDENTITY, solid));
    };
    let (top, under) = (-0.005, -0.4);
    let start = if head { 0.0 } else { -4.0 };
    let narrow = if head { HEAD } else { LONG };
    block(Vec3::new(start, under, -HALF), Vec3::new(narrow, top, HALF));
    for side in [-1.0, 1.0] {
        let edge = side * (HALF - 0.12);
        block(
            Vec3::new(start.max(-1.0), top, edge - 0.1),
            Vec3::new(narrow, 0.29, edge + 0.1),
        );
        if !head {
            continue;
        }
        let edge = side * WIDE;
        block(
            Vec3::new(HEAD, top, edge - 0.1),
            Vec3::new(LONG, 0.29, edge + 0.1),
        );
        // The corner posts, with their carvings.
        block(
            Vec3::new(LONG - 0.75, under, side * (WIDE + 0.1)),
            Vec3::new(LONG - 0.35, 2.4, side * (WIDE + 0.55)),
        );
    }
    if head {
        block(Vec3::new(HEAD, under, -WIDE), Vec3::new(LONG, top, WIDE));
        block(
            Vec3::new(LONG - 0.22, top, -WIDE),
            Vec3::new(LONG, 0.29, WIDE),
        );
        // The crane, which Blender's Y puts at the game's -Z, and across
        // from it the crates and the lamp.
        block(
            Vec3::new(LONG - 5.5, top, -WIDE + 1.1),
            Vec3::new(LONG - 4.5, 3.0, -WIDE + 2.1),
        );
        block(
            Vec3::new(LONG - 5.05, top, WIDE - 1.95),
            Vec3::new(LONG - 2.7, 1.5, WIDE - 0.8),
        );
        block(
            Vec3::new(LONG - 1.35, top, WIDE - 1.55),
            Vec3::new(LONG - 1.05, 3.6, WIDE - 1.25),
        );
    }
    Collider::compound(parts)
}
