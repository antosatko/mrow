//! The race with a car for each third of it (`RaceKind::Relay`): everyone
//! goes over into the next at full speed, through a gate.

use bevy::prelude::*;

use super::{Course, Race, RaceEntry, RaceKind};
use crate::{
    audio::{Sfx, SoundCue},
    car::{Car, swap_car},
    particles::{self, Burst as _},
    vehicle::{VehicleBuild, VehicleModel},
};

const fn leg(model: VehicleModel, driving: [u8; 4]) -> VehicleBuild {
    let [power, speed, grip, handling] = driving;
    VehicleBuild {
        model,
        levels: [power, speed, grip, handling, 1, 1, 1],
        custom: None,
    }
}

/// Each faster than the one before it.
pub(super) const LEGS: [VehicleBuild; 3] = [
    leg(VehicleModel::Hatchback, [6, 5, 7, 9]),
    leg(VehicleModel::Buggy, [9, 7, 8, 8]),
    leg(VehicleModel::Rally, [10, 10, 9, 8]),
];

/// Where along `course` the next cars wait.
fn changes(course: &Course) -> impl Iterator<Item = f32> + '_ {
    let count = course.gates.len();
    (1..LEGS.len()).map(move |leg| course.gates[(count * leg / LEGS.len()).max(1) - 1].along)
}

/// The car for a place along `course`.
pub(super) fn car(course: &Course, along: f32) -> VehicleBuild {
    let done = changes(course).filter(|change| along >= *change).count();
    LEGS[done.min(LEGS.len() - 1)]
}

/// Puts the player into the car they should be in, also back into the first
/// one when it starts over.
pub(super) fn run(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    build: Res<VehicleBuild>,
    players: Query<&Transform, With<Car>>,
) {
    if entry.0.kind != RaceKind::Relay || race.course.gates.is_empty() {
        return;
    }
    // Only gates that were passed count.
    let passed = (race.next.checked_sub(1)).map_or(0.0, |last| race.course.gates[last].along);
    let next = car(&race.course, passed);
    let Ok(player) = players.single() else {
        return;
    };
    if build.model == next.model {
        return;
    }
    commands.run_system_cached_with(swap_car, next);
    if race.is_running() {
        let at = player.translation;
        commands.write_message(SoundCue::flat(Sfx::Deploy));
        commands.burst(move |p| particles::metal_sparks(p, at, Vec3::Y * 4.0, 1.5));
    }
}
