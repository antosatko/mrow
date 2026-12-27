//! Skipping across the sea: with a float ring round it, the player's car,
//! meeting the sea fast enough over deep water, bounces off the surface like a thrown pebble, losing a
//! little speed each time, until it is too slow and sinks in.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Car, CarControls, CarTuning, upright};
use crate::{
    camera::CameraShake,
    terrain::{Terrain, WATER_LEVEL},
    utilities::{Utility, UtilitySlots},
};

/// Slowest flat speed that still skips, in m/s (55 km/h).
pub const SKIP_SPEED: f32 = 55.0 / 3.6;
/// Share of flat speed each skip keeps.
const KEEP: f32 = 0.97;
/// How far steering turns the way at each skip, in radians.
const LEAN: f32 = 0.32;
/// Upward speed after a skip: a base plus a share of flat speed, in m/s.
const HOP: (f32, f32) = (3.5, 0.09);
/// The sea floor must be at least this far under the surface, so a shallow
/// beach is driven through rather than skipped on.
const DEEP: f32 = 1.2;

/// The car skipped off the sea at this point, going this fast (m/s).
#[derive(Message, Clone, Copy, Debug)]
pub struct CarSkipped {
    pub at: Vec3,
    pub speed: f32,
}

pub(super) fn skim(
    physics: Res<Time<Physics>>,
    tuning: Res<CarTuning>,
    terrain: Res<Terrain>,
    controls: Res<CarControls>,
    slots: Res<UtilitySlots>,
    mut shake: ResMut<CameraShake>,
    mut skipped: MessageWriter<CarSkipped>,
    mut cars: Query<
        (
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
) {
    if physics.is_paused() || !slots.working(Utility::FloatRing) {
        return;
    }
    let Ok((mut position, mut rotation, mut linear, mut angular)) = cars.single_mut() else {
        return;
    };
    let bottom = position.0.y - tuning.body_half_size.y;
    let flat = linear.0.xz();
    let speed = flat.length();
    if bottom > WATER_LEVEL || linear.0.y >= 0.0 || speed < SKIP_SPEED {
        return;
    }
    let ground = terrain.height.height(position.0.x, position.0.z);
    if ground > WATER_LEVEL - DEEP {
        return;
    }
    // Off the surface again, nose level and heading along the skid.
    position.0.y = WATER_LEVEL + tuning.body_half_size.y;
    let lean = Quat::from_rotation_y(controls.steer_input * LEAN);
    let kept = (lean * Vec3::new(flat.x, 0.0, flat.y)).xz() * KEEP;
    let hop = HOP.0 + HOP.1 * speed + 0.25 * -linear.0.y;
    linear.0 = Vec3::new(kept.x, hop, kept.y);
    let yaw = (-kept.x).atan2(-kept.y);
    rotation.0 = rotation.0.slerp(upright(yaw), 0.6);
    angular.0 = Vec3::new(0.0, angular.0.y * 0.5, 0.0);
    shake.add(0.15);
    skipped.write(CarSkipped {
        at: Vec3::new(position.0.x, WATER_LEVEL, position.0.z),
        speed,
    });
}
