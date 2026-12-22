//! A railway station: its colliders, and what is drawn without its model.

use bevy::prelude::*;

use super::Builder;
use crate::{
    places::pieces::{Building, Paint, Piece, Shape},
    terrain::PLATFORM,
};

/// The pieces of a railway station, its track along X and its town towards
/// -Z, level with the track's bed. They match `tools/blender_railway.py`.
pub fn rail_station() -> Vec<Piece> {
    let mut b = Builder {
        pieces: Vec::new(),
        origin: Vec3::ZERO,
        yaw: 0.0,
        stands_for: None,
        ground: &|_| 0.0,
    };
    b.building(Building::RailStation, 0, rail_station_parts);
    b.pieces
}

/// Two platforms with ramps at their ends, and a building and a canopy on
/// the town's side.
fn rail_station_parts(b: &mut Builder) {
    const EDGE: f32 = 3.85;
    const TOP: f32 = 1.15;
    const LONG: f32 = PLATFORM;
    /// Length of a ramp.
    const RAMP: f32 = 8.0;
    for (side, deep) in [(-1.0, 5.0), (1.0, 4.0)] {
        let z = side * (EDGE + deep / 2.0);
        b.add(
            Shape::Block,
            Vec3::new(0.0, TOP / 2.0 - 0.2, z),
            Vec3::new(LONG * 2.0, TOP + 0.4, deep),
            Paint::Concrete,
            true,
        );
        for end in [-1.0, 1.0] {
            let slope = (TOP / RAMP).atan();
            let turn = Quat::from_rotation_z(-end * slope);
            let top = Vec3::new(end * (LONG + RAMP / 2.0), TOP / 2.0, z);
            b.pieces.push(Piece {
                shape: Shape::Block,
                center: top - turn * Vec3::Y * 0.2,
                size: Vec3::new(RAMP.hypot(TOP), 0.4, deep),
                rotation: turn,
                paint: Paint::Concrete,
                solid: true,
                stands_for: b.stands_for,
            });
        }
        // The fence behind it, left out where the building stands.
        let z = side * (EDGE + deep - 0.1);
        let lengths: &[(f32, f32)] = if side < 0.0 {
            &[(-42.0, 56.0), (42.0, 56.0)]
        } else {
            &[(0.0, 140.0)]
        };
        for &(x, long) in lengths {
            b.add(
                Shape::Block,
                Vec3::new(x, TOP + 0.55, z),
                Vec3::new(long, 1.1, 0.08),
                Paint::Steel,
                true,
            );
        }
        for lamp in -3..=3i8 {
            if side > 0.0 || lamp.abs() > 1 {
                b.add(
                    Shape::Column,
                    Vec3::new(
                        f32::from(lamp) * 20.0,
                        TOP + 1.8,
                        side * (EDGE + deep - 0.9),
                    ),
                    Vec3::new(0.16, 3.6, 0.16),
                    Paint::Steel,
                    true,
                );
            }
        }
    }
    let hall = Vec3::new(0.0, 0.0, -(EDGE + 8.5));
    b.add(
        Shape::Block,
        hall.with_y(2.3),
        Vec3::new(22.0, 5.4, 7.0),
        Paint::Brick,
        true,
    );
    b.add(
        Shape::Roof,
        hall.with_y(6.35),
        Vec3::new(23.2, 2.9, 8.1),
        Paint::RoofDark,
        true,
    );
    b.add(
        Shape::Block,
        hall + Vec3::new(0.0, 0.3, -4.5),
        Vec3::new(4.0, 0.9, 2.2),
        Paint::Concrete,
        true,
    );
    for post in -4..=4i8 {
        b.add(
            Shape::Block,
            Vec3::new(f32::from(post) * 5.0, TOP + 1.6, -(EDGE + 1.55)),
            Vec3::new(0.14, 3.2, 0.14),
            Paint::Steel,
            true,
        );
    }
    b.add(
        Shape::Block,
        Vec3::new(0.0, 4.65, -(EDGE + 2.9)),
        Vec3::new(41.0, 0.1, 4.3),
        Paint::RoofDark,
        true,
    );
}
