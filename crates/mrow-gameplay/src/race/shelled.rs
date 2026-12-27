//! What shells do to the car in the races with guns in them
//! (`RaceKind::shells`): the only damage a race does. Four wreck it.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Loss, Race, RaceEntry, RaceKind, RacePhase, Verdict};
use crate::{
    camera::CameraShake,
    car::{Blow, Car, CarDamage, CarHit},
};

/// Blows weaker than this are bullets.
const SHELL: f32 = 2.0;
/// Shares of a whole car a shell and a bullet take.
const HURTS: f32 = 0.27;
const STINGS: f32 = 0.008;
/// How a shell pushes the car: up and aside (m/s), and round (radians/s). It
/// stays in the driver's hands.
const UP: f32 = 2.6;
const ASIDE: f32 = 3.5;
const ROUND: f32 = 0.8;
/// Seconds after one in which the next does nothing.
const SPARED: f32 = 2.0;

pub(super) fn run(
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut damage: ResMut<CarDamage>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageReader<CarHit>,
    mut cars: Query<(&mut LinearVelocity, &mut AngularVelocity), With<Car>>,
    mut spared: Local<f32>,
) {
    // Every race starts with a whole car.
    if race.waiting() && damage.current < damage.max {
        *damage = CarDamage::new(damage.max);
    }
    if !entry.0.kind.shells() || race.phase != RacePhase::Running || race.verdict.is_some() {
        hits.clear();
        return;
    }
    *spared -= time.delta_secs();
    let Ok((mut velocity, mut spin)) = cars.single_mut() else {
        return;
    };
    let (mut shell, mut lost) = (false, 0.0);
    for hit in hits.read().filter(|hit| hit.from == Blow::Enemy) {
        if hit.impact > SHELL {
            shell = true;
        } else {
            lost += STINGS;
        }
    }
    if shell && *spared <= 0.0 {
        *spared = SPARED;
        lost += HURTS;
        let way = Vec2::from_angle(race.clock * 7.3);
        velocity.0 += Vec3::new(way.x * ASIDE, UP, way.y * ASIDE);
        spin.0 += Vec3::Y * way.x.signum() * ROUND;
        shake.add(0.7);
    }
    if lost > 0.0 {
        damage.current = (damage.current - lost * damage.max).max(0.0);
        if damage.wrecked() {
            race.verdict = Some(Verdict::Lost(if entry.0.kind == RaceKind::Tank {
                Loss::Shot
            } else {
                Loss::Shelled
            }));
        }
    }
}
