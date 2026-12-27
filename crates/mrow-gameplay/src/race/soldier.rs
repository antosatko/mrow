//! The race past an old tank (`RaceKind::Tank`), which prowls the woods
//! beside the way with its spotter (`hunters/tank.rs`). It sees badly and
//! shells the place it takes the car to be; a shell does no damage here, but
//! throws the car.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RacePhase};
use crate::{
    camera::CameraShake,
    car::{Blow, Car, CarHit},
    enemies::EnemyOrders,
};

/// Blows weaker than this are bullets, which do nothing.
const SHELL: f32 = 2.0;
/// How a shell throws the car: up and aside (m/s), and round (radians/s).
const UP: f32 = 7.5;
const ASIDE: f32 = 5.0;
const ROUND: f32 = 2.4;
/// Seconds before the next one can.
const AGAIN: f32 = 1.0;

pub(super) fn run(
    time: Res<Time>,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    mut orders: ResMut<EnemyOrders>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageReader<CarHit>,
    mut cars: Query<(&mut LinearVelocity, &mut AngularVelocity), With<Car>>,
    mut thrown: Local<f32>,
) {
    if entry.0.kind != RaceKind::Tank {
        hits.clear();
        return;
    }
    // There is always one about: when it falls behind, the next wood has one.
    orders.tank = race.phase == RacePhase::Running;
    *thrown -= time.delta_secs();
    let hit = (hits.read()).any(|hit| hit.from == Blow::Enemy && hit.impact > SHELL);
    if !hit || *thrown > 0.0 || race.phase != RacePhase::Running {
        return;
    }
    *thrown = AGAIN;
    let Ok((mut velocity, mut spin)) = cars.single_mut() else {
        return;
    };
    let way = Vec2::from_angle(race.clock * 7.3);
    velocity.0 += Vec3::new(way.x * ASIDE, UP, way.y * ASIDE);
    spin.0 += Vec3::new(way.y, 0.6 * way.x.signum(), -way.x) * ROUND;
    shake.add(0.8);
}
