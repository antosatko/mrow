//! Swapping the car being driven for another model, live.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Car, CarDamage, CarTuning, player_tuning, spawn_player};
use crate::{
    GameMode,
    parts::CustomCar,
    vehicle::{VehicleBuild, VehicleModel},
    weapons::arm_vehicle,
};

/// Replaces the player's car with a stock `model` (at its best in Zen), in
/// the same place, at the same speed and as worn. The old car goes with all
/// that hangs on it; the new one gets its body, lights, gun, utilities and
/// engine as a car at the start of a drive does.
pub(crate) fn swap_car(
    In(model): In<VehicleModel>,
    mut commands: Commands,
    mode: Res<GameMode>,
    mut build: ResMut<VehicleBuild>,
    mut tuning: ResMut<CarTuning>,
    mut damage: ResMut<CarDamage>,
    cars: Query<
        (
            Entity,
            &Position,
            &Rotation,
            &LinearVelocity,
            &AngularVelocity,
        ),
        With<Car>,
    >,
) {
    let Ok((old, position, rotation, linear, angular)) = cars.single() else {
        return;
    };
    *build = if mode.has_parts() && model == VehicleModel::Hatchback {
        VehicleBuild::refitted(CustomCar::default())
    } else {
        VehicleBuild::stock(model)
    };
    if mode.is_zen() {
        *build = build.maxed();
    }
    let radius = tuning.wheel_radius;
    *tuning = player_tuning(&build, *mode);
    let worn = damage.fraction();
    *damage = CarDamage::new(tuning.durability);
    damage.current *= worn;

    // Bigger wheels need the body higher over the same ground.
    let up = rotation.0 * Vec3::Y * (tuning.wheel_radius - radius);
    let place = Transform::from_translation(position.0 + up).with_rotation(rotation.0);
    commands.entity(old).despawn();
    let car = spawn_player(&mut commands, &tuning, place);
    commands.entity(car).insert((*linear, *angular));
    commands.run_system_cached(arm_vehicle);
}
