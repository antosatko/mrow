//! Refitting the car being driven: other parts or paint, live and also while
//! the drive is paused. Its looks, lamps, gun and utilities follow the build
//! by themselves; this carries over what it drives, wears and shoots like.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Car, CarDamage, CarTuning, player_tuning, swap::swap_car};
use crate::{
    GameMode,
    parts::RefitRequest,
    vehicle::{VehicleBuild, VehicleModel, WeaponTuning},
    weapons::WeaponEnergy,
};

pub(super) fn refit(
    mut commands: Commands,
    mut request: ResMut<RefitRequest>,
    mode: Res<GameMode>,
    mut build: ResMut<VehicleBuild>,
    mut tuning: ResMut<CarTuning>,
    mut damage: ResMut<CarDamage>,
    mut weapons: ResMut<WeaponTuning>,
    mut energy: ResMut<WeaponEnergy>,
    mut cars: Query<&mut Mass, With<Car>>,
) {
    // Only the hatchback takes parts: another car makes way for it first.
    if request.0.is_some() && build.model != VehicleModel::Hatchback {
        commands.run_system_cached_with(swap_car, VehicleModel::Hatchback);
        return;
    }
    let Some(custom) = request.bypass_change_detection().0.take() else {
        return;
    };
    // A wreck cannot be mended by bolting plates to it.
    if build.custom == Some(custom) || damage.wrecked() {
        return;
    }
    let mut next = VehicleBuild::refitted(custom);
    if mode.is_zen() {
        next = next.maxed();
    }
    *build = next;
    tuning.set_if_neq(player_tuning(&build, *mode));
    for mut mass in &mut cars {
        mass.set_if_neq(Mass(tuning.mass));
    }
    // As worn, and as charged, as before.
    let worn = damage.fraction();
    if damage.max != tuning.durability {
        *damage = CarDamage::new(tuning.durability);
        damage.current *= worn;
    }
    weapons.set_if_neq(build.weapon_tuning());
    if energy.max != weapons.energy {
        let charged = energy.current / energy.max.max(1.0);
        energy.max = weapons.energy;
        energy.current = energy.max * charged;
    }
}
