//! The race along a railway line with a train behind (`RaceKind::Chased`).
//! Coaches lie across one track, so the car has to keep changing over to
//! the other, where trains come the other way. The one behind clears its
//! track of them.

use bevy::prelude::*;

use super::{
    Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict, course::START_LINE,
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::Car,
    particles::{self, Burst},
    railways::{HALT, NOSE, Special, Timetable, TrainAssets, stand},
    terrain::{Line, TRACK_SIDE},
};

/// Where on the line the grid is, just ahead of the train in the station.
pub(super) const RUN_FROM: f32 = 110.0;
/// The train behind: how hard it pulls, its speed right behind the car at
/// the start and at the end, and once it is `FAR` metres back.
const PULL: f32 = 6.0;
const CLOSE: (f32, f32) = (41.0, 46.0);
const FASTEST: f32 = 58.0;
const FAR: f32 = 90.0;
/// How far from the middle between the tracks still counts as on them, and
/// the seconds a car may be off them.
const TRACKSIDE: f32 = 4.4;
const ASTRAY: f32 = 2.5;

/// The first coach across the track, the least and the most between two, and
/// how close to the station the last may be, in metres.
const FIRST: f32 = 260.0;
const BETWEEN: (f32, f32) = (190.0, 290.0);
const LAST: f32 = 160.0;
/// How far to the side of its track one lies, its turn and lean, in radians,
/// and half the length of track it takes up.
const ASIDE: f32 = 2.4;
const TURN: f32 = 0.38;
const LEAN: f32 = 0.09;
const HALF: f32 = 10.0;

/// The trains that come the other way: how far ahead they start, how far
/// behind they are done with, the speeds they may go, and how near one gets
/// before its speed is settled.
const AHEAD: f32 = 750.0;
const PASSED: f32 = 70.0;
const SPEEDS: [f32; 4] = [18.0, 24.0, 30.0, 36.0];
const SETTLED: f32 = 220.0;

/// A coach lying across the track, by where it is along the line.
#[derive(Component)]
pub(super) struct Wreckage(f32);

/// A coach knocked off the track, and the seconds until it is gone.
#[derive(Component)]
pub(super) struct Flung {
    velocity: Vec3,
    spin: Vec3,
    left: f32,
}

/// The train behind, in the station, and the first to come.
pub(super) fn trains(behind: Special, end: f32) -> [Option<Special>; 2] {
    let behind = Special {
        pull: PULL,
        most: CLOSE.0,
        ..behind
    };
    [Some(behind), Some(coming(RUN_FROM, end))]
}

/// A train on its way to a car `along` the line.
fn coming(along: f32, end: f32) -> Special {
    let mut train = Special::new((along + AHEAD).min(end), -AHEAD);
    train.pull = 3.0;
    train.most = SPEEDS[2];
    train.speed = SPEEDS[2];
    train
}

/// Where coaches lie, in metres along `line`: none in tunnels, where they
/// could not be seen in time.
fn places(line: &Line) -> Vec<f32> {
    let mut places = Vec::new();
    let mut along = RUN_FROM + FIRST;
    let mut number = 0u32;
    while along < line.length() - LAST {
        let at = line.at(along).xz();
        let near = |a: &&crate::terrain::RoadPoint| a.position.distance(at) < 60.0;
        if (line.points().iter().filter(near)).all(|point| point.tunnel <= 0.0) {
            places.push(along);
        }
        number += 1;
        let share = (number * 7 % 10) as f32 / 9.0;
        along += BETWEEN.0 + (BETWEEN.1 - BETWEEN.0) * share;
    }
    places
}

/// Lays the coaches out while the car waits on the grid.
pub(super) fn lay_out(
    mut commands: Commands,
    race: Res<Race>,
    entry: Res<RaceEntry>,
    assets: Res<TrainAssets>,
    laid: Query<(), With<Wreckage>>,
) {
    if entry.0.kind != RaceKind::Chased
        || !matches!(race.phase, RacePhase::Grid(_))
        || !laid.is_empty()
        || !assets.ready()
    {
        return;
    }
    let Some(line) = &race.course.line else {
        return;
    };
    for (number, along) in places(line).into_iter().enumerate() {
        let at = line.at(along);
        let way = (line.at(along + 4.0) - at).normalize_or(Vec3::NEG_Z);
        let left = Vec3::Y.cross(way).normalize_or_zero();
        let turn = if number % 2 == 0 { TURN } else { -TURN };
        let rotation = Transform::default().looking_to(way, Vec3::Y).rotation
            * Quat::from_rotation_y(turn)
            * Quat::from_rotation_z(LEAN);
        let coach = stand(
            &mut commands,
            &assets,
            at + left * (TRACK_SIDE + ASIDE),
            rotation,
        );
        commands.entity(coach).insert((Wreckage(along), RacePart));
    }
}

/// How the car stands with the trains, and what those do.
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut timetable: ResMut<Timetable>,
    mut shake: ResMut<CameraShake>,
    cars: Query<&Transform, With<Car>>,
    coaches: Query<(Entity, &Wreckage, &Transform), Without<Car>>,
) {
    if entry.0.kind != RaceKind::Chased || race.phase != RacePhase::Running {
        return;
    }
    let (Some(line), Ok(car)) = (race.course.line.clone(), cars.single()) else {
        return;
    };
    let at = car.translation;
    let along = race.along() + RUN_FROM - START_LINE;
    let [Some(behind), Some(ahead)] = &mut timetable.trains else {
        return;
    };

    let gap = along - (behind.x + NOSE);
    let close = CLOSE
        .0
        .lerp(CLOSE.1, (along / line.length()).clamp(0.0, 1.0));
    behind.most = close.lerp(FASTEST, (gap / FAR).clamp(0.0, 1.0).powi(2));
    for (coach, wreckage, place) in &coaches {
        if behind.x + NOSE < wreckage.0 - HALF {
            continue;
        }
        let blast = place.translation + Vec3::Y * 1.5;
        commands.write_message(SoundCue::at(Sfx::Explosion, blast));
        commands.burst(move |p| particles::explosion(p, blast, Vec3::Y, 5.0));
        shake.add(0.45 * (1.0 - at.distance(blast) / 90.0).max(0.0));
        let way = (line.at(wreckage.0 + 4.0) - line.at(wreckage.0)).normalize_or_zero();
        let left = Vec3::Y.cross(way);
        // Nothing is left to run into, wherever it comes down.
        commands
            .entity(coach)
            .remove::<(
                Wreckage,
                avian3d::prelude::RigidBody,
                avian3d::prelude::Collider,
            )>()
            .insert(Flung {
                velocity: way * behind.most * 0.5 + left * 16.0 + Vec3::Y * 11.0,
                spin: way * 2.2 + Vec3::Y * 1.4,
                left: 5.0,
            });
    }

    let end = line.length() - HALT;
    let far = ahead.x - NOSE - along;
    if far < -PASSED - 2.0 * NOSE && end - along > AHEAD * 0.4 {
        *ahead = coming(along, end);
        ahead.go = true;
    } else if far > SETTLED {
        // It comes past where the other track is free.
        let pace = race.course.speed(race.along()).min(CLOSE.1);
        let room = |speed: f32| {
            let meet = along + far * pace / (pace + speed) + NOSE * 0.6;
            (coaches.iter())
                .map(|(_, wreckage, _)| (wreckage.0 - meet).abs())
                .fold(f32::INFINITY, f32::min)
        };
        ahead.most = (SPEEDS.into_iter())
            .max_by(|a, b| room(*a).total_cmp(&room(*b)))
            .unwrap_or(SPEEDS[2]);
    }

    let off = at.xz().distance(line.at(along).xz()) > TRACKSIDE;
    race.astray = if off {
        race.astray + time.delta_secs()
    } else {
        0.0
    };
    race.note = Some(if off {
        RaceNote::OffTrack((ASTRAY - race.astray).max(0.0))
    } else {
        RaceNote::TrainBehind(gap.max(0.0))
    });
    if gap < 0.0 {
        race.verdict = Some(Verdict::Lost(Loss::Caught));
    } else if race.astray > ASTRAY {
        race.verdict = Some(Verdict::Lost(Loss::OffTracks));
    }
}

/// Coaches the train has knocked aside fly off and are gone.
pub(super) fn fling(
    mut commands: Commands,
    time: Res<Time>,
    mut flung: Query<(Entity, &mut Flung, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (coach, mut flung, mut transform) in &mut flung {
        flung.velocity.y -= 9.81 * dt;
        transform.translation += flung.velocity * dt;
        let turned = Quat::from_scaled_axis(flung.spin * dt) * transform.rotation;
        transform.rotation = turned.normalize();
        flung.left -= dt;
        if flung.left <= 0.0 {
            commands.entity(coach).despawn();
        }
    }
}
