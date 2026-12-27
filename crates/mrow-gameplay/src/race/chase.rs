//! The race along a railway line with a train behind (`RaceKind::Chased`).
//! Coaches lie across one track, so the car has to keep changing over to
//! the other, where trains come the other way. The one behind clears its
//! track of them. It is faster than the car: only the levers on the way
//! (`race/levers.rs`) hold it up.

use bevy::prelude::*;

use super::{
    Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict,
    course::START_LINE,
    levers::{self, Lever, LeverLook},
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
/// The train behind: how hard it pulls out of the station and later, its
/// speed whatever the car does, and what it falls to over thrown points.
const PULL: (f32, f32) = (4.0, 12.0);
const SPEED: f32 = 54.0;
const JOLTED: f32 = 16.0;
const BRAKES: f32 = 26.0;
/// It is never further back than about this.
const FAR: f32 = 170.0;
/// The speed a car is taken to go at, to time the trains it meets.
const CAR: f32 = 45.0;
/// Seconds the player is told that the points held it up.
const TOLD: f32 = 1.6;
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

/// What thrown points do to the train.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Jolt {
    /// It is held up for so many seconds.
    Slowed(f32),
    Derailed,
}

/// The train behind, as the levers have left it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct Runaway {
    /// Seconds it is still held up, and since it last was.
    held: f32,
    told: f32,
    started: bool,
    derailed: bool,
    /// Seconds until its wreck blows up again, and how often it will.
    blast: f32,
    blasts: u8,
}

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
        pull: PULL.0,
        most: SPEED,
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
    look: Res<LeverLook>,
    mut runaway: ResMut<Runaway>,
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
    *runaway = Runaway::default();
    levers::lay_out(&mut commands, &look, line, &places(line));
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
    mut runaway: ResMut<Runaway>,
    mut levers: Query<&mut Lever>,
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
    let dt = time.delta_secs();
    runaway.held -= dt;
    runaway.told -= dt;
    match levers::jolt(&mut commands, &line, behind.x + NOSE, &mut levers) {
        Some(Jolt::Slowed(seconds)) => {
            runaway.held = seconds;
            runaway.told = TOLD;
            runaway.started = true;
        }
        Some(Jolt::Derailed) => {
            runaway.derailed = true;
            runaway.told = f32::INFINITY;
            runaway.blasts = 6;
        }
        None => {}
    }
    (behind.most, behind.pull) = if runaway.derailed {
        (0.0, BRAKES)
    } else if runaway.held > 0.0 {
        (JOLTED, BRAKES)
    } else if runaway.started {
        (SPEED + (gap - FAR).max(0.0), PULL.1)
    } else {
        (SPEED + (gap - FAR).max(0.0), PULL.0)
    };
    runaway.blast -= dt;
    if runaway.blasts > 0 && runaway.blast <= 0.0 {
        // Carriage by carriage, from the front.
        let back = f32::from(6 - runaway.blasts) * 13.0;
        runaway.blasts -= 1;
        runaway.blast = 0.28;
        let at = line.at(behind.x + NOSE - back) + Vec3::Y * 2.0;
        commands.write_message(SoundCue::at(Sfx::TrainBlown, at));
        commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 7.0));
        shake.add(0.6 * (1.0 - car.translation.distance(at) / 200.0).max(0.0));
    }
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
        let pace = race.course.speed(race.along()).min(CAR);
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
    } else if runaway.derailed {
        RaceNote::Derailed
    } else if runaway.told > 0.0 {
        RaceNote::HeldUp(gap.max(0.0))
    } else {
        RaceNote::TrainBehind(gap.max(0.0))
    });
    if gap < 0.0 && !runaway.derailed {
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
