//! The race in a helicopter's searchlight (`RaceKind::Spotlight`): nothing
//! else shows the way. The light goes along a road at its own changing pace
//! and strays from side to side; each second out of it is taken off what the
//! player has.

use bevy::prelude::*;

use super::{Loss, Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict, course::START_LINE};
use crate::{
    car::Car,
    enemies::EnemyOrders,
    hunters::{Caller, Search},
};

/// Seconds in the dark the player has, and the most for each medal.
pub(super) const DARK: f32 = 12.0;
pub(super) const MEDALS: [f32; 3] = [2.0, 5.0, DARK];
/// How far from the light's middle still counts as in it, in metres.
const LIT: f32 = 9.5;
/// Share of the course's speed it goes at, its limits in m/s, and how much of
/// it its pace changes by.
const PACE: f32 = 0.8;
const SPEEDS: (f32, f32) = (9.0, 25.0);
const RESTLESS: f32 = 0.42;
/// How far to the side it strays, in metres.
const STRAYS: f32 = 6.0;
/// Seconds it takes to get going.
const STARTING: f32 = 5.0;

pub(super) fn run(
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut search: ResMut<Search>,
    mut orders: ResMut<EnemyOrders>,
    cars: Query<&Transform, With<Car>>,
) {
    if entry.0.kind != RaceKind::Spotlight {
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    if matches!(race.phase, RacePhase::Grid(_)) {
        race.light = START_LINE - 4.0;
        orders.called = Some(Caller::Search);
    }
    let clock = race.clock;
    let running = race.phase == RacePhase::Running;
    let mut speed = 0.0;
    if running {
        let restless = (clock * 0.55).sin() * 0.6 + (clock * 1.37 + 1.0).sin() * 0.4;
        speed = (race.course.speed(race.light) * PACE).clamp(SPEEDS.0, SPEEDS.1)
            * (1.0 + RESTLESS * restless)
            * (clock / STARTING).min(1.0);
        race.light += speed * time.delta_secs();
    }
    let forward = race.course.direction(race.light);
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let aside = STRAYS * (clock * 0.43).sin() * (clock / STARTING).min(1.0);
    let spot = race.course.at(race.light) + right * aside;
    search.0 = Some((spot, forward * speed));
    if !running {
        return;
    }
    let off = car.translation.xz().distance(spot.xz());
    race.trains.clear();
    race.trains.push(spot.xz());
    let left = race.left.unwrap_or(DARK);
    if off > LIT {
        let left = left - time.delta_secs();
        race.left = Some(left);
        race.note = Some(RaceNote::InTheDark(off - LIT));
        if left <= 0.0 {
            race.verdict = Some(Verdict::Lost(Loss::Dark));
        }
    } else {
        race.note = Some(RaceNote::InTheLight);
    }
    let end = race.course.gates.last().map_or(0.0, |gate| gate.along);
    if race.light >= end && race.verdict.is_none() {
        race.verdict = Some(Verdict::Won(DARK - race.left.unwrap_or(DARK)));
    }
}
