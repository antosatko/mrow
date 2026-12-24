//! The repair kit: mends the car bit by bit while nobody is after it.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Utility, UtilitySlots};
use crate::{
    audio::Score,
    bosses::BossFight,
    car::{Blow, CarDamage, CarHit},
};

/// Share of the car's durability it mends in a second, and seconds without a
/// hit before it starts.
const RATE: f32 = 0.01;
const QUIET: f32 = 6.0;

pub(super) fn repair(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    slots: Res<UtilitySlots>,
    (score, boss): (Res<Score>, Res<BossFight>),
    mut hits: MessageReader<CarHit>,
    mut damage: ResMut<CarDamage>,
    mut quiet: Local<f32>,
) {
    if physics.is_paused() {
        return;
    }
    let hit = hits.read().any(|hit| hit.from == Blow::Enemy);
    if hit || score.0.fight() || boss.0.is_some() {
        *quiet = 0.0;
        return;
    }
    *quiet += time.delta_secs();
    let whole = damage.current >= damage.max || damage.wrecked();
    if *quiet > QUIET && !whole && slots.working(Utility::RepairKit) {
        let mended = damage.current + damage.max * RATE * time.delta_secs();
        damage.current = mended.min(damage.max);
    }
}
