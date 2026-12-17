//! The reset key in a race: the car's trail of places where it last drove on
//! the course, and putting it back on one. A car that flew or cut its way
//! ahead is set back to where it left, never further on.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Race, RacePhase};
use crate::{
    car::{AiCar, Car, CarTuning, upright},
    controls::{ActionInput, InputAction},
    notifications::GameNotice,
    terrain::{Terrain, WATER_LEVEL},
    ui_stack::UiStack,
    utilities::{Utilities, Utility},
};

/// Metres between places, and how many are kept.
const SPACING: f32 = 12.0;
const LONGEST: usize = 40;
/// How far from the middle of a road still counts as on it.
const ON_ROAD: f32 = 5.5;
/// How high over the ground a car that drives is at most.
const DRIVING: f32 = 1.8;
/// A place this near the car is where it got into trouble, so the one before
/// it is used.
const HERE: f32 = 8.0;
/// Room a car put back needs around it.
const ROOM: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec3,
    yaw: f32,
    along: f32,
}

#[derive(Resource, Debug, Default)]
pub(super) struct Trail(Vec<Spot>);

/// Notes where the car drives while it is on the course.
pub(super) fn mark_trail(
    race: Res<Race>,
    terrain: Res<Terrain>,
    utilities: Res<Utilities>,
    cars: Query<&Transform, With<Car>>,
    mut trail: ResMut<Trail>,
) {
    if race.phase != RacePhase::Running {
        if !trail.0.is_empty() {
            trail.0.clear();
        }
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let at = car.translation;
    let spaced = |spot: &Spot| spot.at.xz().distance(at.xz()) > SPACING;
    if (car.rotation * Vec3::Y).y < 0.8 || !trail.0.last().is_none_or(spaced) {
        return;
    }
    let spot = if race.course.on_road {
        // Past a gate it has not been through there is nothing to go back to.
        let missed = race
            .next_gate()
            .is_some_and(|gate| race.along >= gate.along - 1.0);
        let (along, off) = race.course.nearest(at.xz(), race.along, SPACING, SPACING);
        let pose = race.pose(along, 0.0);
        if missed || off > ON_ROAD || (at.y - pose.position.y).abs() > DRIVING {
            return;
        }
        Spot {
            at: pose.position,
            yaw: pose.yaw,
            along,
        }
    } else {
        let ground = terrain.height.height(at.x, at.z);
        let floats = [Utility::Propeller, Utility::FloatRing]
            .into_iter()
            .any(|utility| utilities.has_fitted(utility));
        if at.y - ground.max(WATER_LEVEL) > DRIVING || (ground < WATER_LEVEL && !floats) {
            return;
        }
        let forward = car.rotation * Vec3::NEG_Z;
        Spot {
            at: at.with_y(ground.max(WATER_LEVEL)),
            yaw: (-forward.x).atan2(-forward.z),
            along: race.along,
        }
    };
    if trail.0.len() >= LONGEST {
        trail.0.remove(0);
    }
    trail.0.push(spot);
}

/// Puts the car at the last place on its trail, standing. Pressed again
/// there, it goes one further back.
#[allow(clippy::type_complexity)]
pub(super) fn back_to_course(
    input: ActionInput,
    ui: Res<UiStack>,
    tuning: Res<CarTuning>,
    mut race: ResMut<Race>,
    mut trail: ResMut<Trail>,
    others: Query<&Transform, (With<AiCar>, Without<Car>)>,
    mut cars: Query<
        (
            &mut Transform,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
    mut notices: MessageWriter<GameNotice>,
) {
    if !ui.is_empty()
        || !input.just_pressed(InputAction::ResetCar)
        || race.phase != RacePhase::Running
    {
        return;
    }
    let Ok((mut transform, mut position, mut rotation, mut linear, mut angular)) =
        cars.single_mut()
    else {
        return;
    };
    let free = |at: Vec3| {
        others
            .iter()
            .all(|other| other.translation.distance(at) > ROOM)
    };
    while let Some(spot) = trail.0.last()
        && (spot.at.xz().distance(position.0.xz()) < HERE || !free(spot.at))
    {
        trail.0.pop();
    }
    let spot = trail.0.last().copied().unwrap_or_else(|| {
        let (along, side) = race.grid(race.field - 1);
        let pose = race.pose(along, side);
        Spot {
            at: pose.position,
            yaw: pose.yaw,
            along,
        }
    });
    race.along = spot.along;
    position.0 = spot.at + Vec3::Y * (tuning.wheel_radius + 0.8);
    rotation.0 = upright(spot.yaw);
    // Moved as well, so the car does not slide there over a step.
    transform.translation = position.0;
    transform.rotation = rotation.0;
    linear.0 = Vec3::ZERO;
    angular.0 = Vec3::ZERO;
    notices.write(GameNotice::CarReset);
}
