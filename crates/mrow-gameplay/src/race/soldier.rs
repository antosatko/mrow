//! The race from an old tank (`RaceKind::Tank`). There is one, which lies in
//! wait near the start and then comes after the car (`hunters/tank.rs`,
//! `hunters/chase.rs`). What its shells do is in `race/shelled.rs`.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceNote, rivals::Rival};
use crate::{car::Car, enemies::EnemyOrders, hunters::Stalker, weapons::Bombard};

/// How much further than its own reach a shell wrecks one of the others.
const WRECKS: f32 = 1.4;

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

/// The others are blown up by the shells that come down on them.
pub(super) fn wreck_others(
    time: Res<Time>,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    mut fired: MessageReader<Bombard>,
    mut coming: Local<Vec<(Bombard, f32)>>,
    mut rivals: Query<&mut Rival>,
) {
    if entry.0.kind != RaceKind::Tank || !race.is_running() {
        fired.clear();
        coming.clear();
        return;
    }
    coming.extend(fired.read().map(|shell| (*shell, shell.caliber.flight)));
    coming.retain_mut(|(shell, left)| {
        *left -= time.delta_secs();
        if *left > 0.0 {
            return true;
        }
        let reach = shell.caliber.reach * WRECKS;
        for mut rival in &mut rivals {
            if !rival.out && rival.at.distance(shell.to.xz()) < reach {
                rival.out = true;
            }
        }
        false
    });
}
