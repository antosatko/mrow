//! The race from an old tank (`RaceKind::Tank`). There is one, which lies in
//! wait near the start and then comes after the car (`hunters/tank.rs`,
//! `hunters/chase.rs`). What its shells do is in `race/shelled.rs`.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceNote};
use crate::{car::Car, enemies::EnemyOrders, hunters::Stalker};

pub(super) fn run(
    entry: Res<RaceEntry>,
    stalker: Res<Stalker>,
    mut race: ResMut<Race>,
    mut orders: ResMut<EnemyOrders>,
    cars: Query<&Transform, With<Car>>,
) {
    if entry.0.kind != RaceKind::Tank {
        return;
    }
    orders.tank = race.is_running();
    race.trains.clear();
    race.note = None;
    let (Some(tank), Ok(car), true) = (stalker.0, cars.single(), race.is_running()) else {
        return;
    };
    race.trains.push(tank.xz());
    let to = tank - car.translation;
    race.note = Some(if to.dot(race.course.direction(race.along)) < 0.0 {
        RaceNote::TankBehind(to.length())
    } else {
        RaceNote::TankAhead(to.length())
    });
}
