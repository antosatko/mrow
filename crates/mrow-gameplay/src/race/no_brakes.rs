//! The race with a truck that blows up when it is too slow for too long
//! (`RaceKind::NoBrakes`). How fast it must go rises on the way.

use avian3d::prelude::{AngularVelocity, LinearVelocity};
use bevy::prelude::*;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePart, RacePhase, Verdict,
    course::START_LINE,
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::Car,
    particles::{self, Burst as _},
};

/// The limit at the start and the finish in km/h, and the steps it rises by.
const LIMIT: (f32, f32) = (75.0, 125.0);
const RISE: f32 = 5.0;
/// How much more it asks for by the finish, and from which share of the way.
const LATE: (f32, f32) = (12.0, 0.65);
const KMH: f32 = 3.6;
/// Medal times are this share of what other races would give.
pub(super) const HURRY: f32 = 0.74;
/// The speedometer rounds: a speed it shows as the limit is enough (m/s).
const SHOWN: f32 = 0.25;
/// Seconds to get up to speed, and those the fuse burns; it recovers at this
/// many times the rate.
const GRACE: f32 = 7.0;
const FUSE: f32 = 2.5;
const RECOVERS: f32 = 0.6;
/// The longest a clean drive of the course may be under the limit, in seconds.
const FORCED: f32 = 2.2;
/// Bends that cannot be taken faster than this many times the limit ask for
/// something. The road with the most of them is chosen, out of so many.
const CLOSE: f32 = 1.3;
pub(super) const TRIES: usize = 24;
/// How far apart the gates are, which keep the truck on the road.
pub(super) const GATES: f32 = 150.0;
/// The floor of the truck's bed, about its middle.
const BED: f32 = -0.05;
/// What is in the back: the model, where on the truck, and its turn.
const LOAD: [(&str, Vec3, f32); 5] = [
    ("props/gas-bottle.glb", Vec3::new(-0.3, BED, 1.3), 0.0),
    ("props/gas-bottle.glb", Vec3::new(0.03, BED, 1.24), 1.0),
    ("props/gas-bottle.glb", Vec3::new(0.32, BED, 1.36), 2.2),
    ("props/gas-bottle.glb", Vec3::new(-0.16, BED, 1.72), 0.7),
    ("props/gas-bottle.glb", Vec3::new(0.2, BED, 1.75), 3.0),
];
/// How fast it is thrown up when it goes, in m/s.
const THROWN: f32 = 11.0;

/// The limit in m/s, `share` of the way.
fn limit(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    let late = ((share - LATE.1) / (1.0 - LATE.1)).max(0.0);
    let wanted = LIMIT.0.lerp(LIMIT.1, share) + LATE.0 * late;
    (wanted / RISE).floor() * RISE / KMH
}

/// How much of a clean drive of `course` goes close to the limit or under
/// it, from 0 to 1; none if it cannot be kept to.
pub(super) fn demands(course: &Course) -> Option<f32> {
    const STEP: f32 = 4.0;
    let finish = course.gates.last().map_or(0.0, |gate| gate.along);
    let long = (finish - START_LINE).max(1.0);
    let (mut under, mut close): (f32, f32) = (0.0, 0.0);
    // The first hundred metres go under the grace.
    let steps = 25..(long / STEP) as usize;
    let count = steps.len().max(1) as f32;
    for index in steps {
        let gone = index as f32 * STEP;
        let pace = course.speed(START_LINE + gone);
        let least = limit(gone / long);
        if pace < least * CLOSE {
            close += 1.0;
        }
        if pace >= least {
            under = 0.0;
            continue;
        }
        under += STEP / pace;
        if under > FORCED {
            return None;
        }
    }
    Some(close / count)
}

/// What is in the back of the truck.
#[derive(Component)]
pub(super) struct Load;

/// The lamp on it, which blinks while the fuse burns.
#[derive(Component)]
pub(super) struct Warning;

/// Loads the truck.
pub(super) fn load(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    race: Res<Race>,
    server: Res<AssetServer>,
    trucks: Query<Entity, With<Car>>,
    loaded: Query<(), With<Load>>,
    mut lamps: Query<&mut PointLight, With<Warning>>,
) {
    if entry.0.kind != RaceKind::NoBrakes {
        return;
    }
    let burning = matches!(race.note, Some(RaceNote::SpeedUp { .. }));
    let on = burning && race.is_running() && (race.clock * 5.0).fract() < 0.5;
    for mut lamp in &mut lamps {
        lamp.intensity = if on { 90_000.0 } else { 0.0 };
    }
    let Ok(truck) = trucks.single() else {
        return;
    };
    if !loaded.is_empty() {
        return;
    }
    for (model, at, turn) in LOAD {
        commands.spawn((
            Name::new("Load"),
            Load,
            RacePart,
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(model))),
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)),
            ChildOf(truck),
        ));
    }
    commands.spawn((
        Name::new("Warning lamp"),
        Warning,
        RacePart,
        PointLight {
            color: Color::srgb(1.0, 0.12, 0.05),
            intensity: 0.0,
            range: 9.0,
            ..default()
        },
        Transform::from_translation(Vec3::new(0.0, BED + 1.0, 1.5)),
        ChildOf(truck),
    ));
}

pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut shake: ResMut<CameraShake>,
    mut fuse: Local<f32>,
    mut cars: Query<(&Transform, &mut LinearVelocity, &mut AngularVelocity), With<Car>>,
) {
    if entry.0.kind != RaceKind::NoBrakes {
        return;
    }
    if race.phase != RacePhase::Running {
        *fuse = FUSE;
        return;
    }
    let Ok((car, mut velocity, mut spin)) = cars.single_mut() else {
        return;
    };
    let finish = race.course.gates.last().map_or(0.0, |gate| gate.along);
    let least = limit((race.along - START_LINE) / (finish - START_LINE).max(1.0));
    if race.clock < GRACE {
        race.note = Some(RaceNote::SpeedUp {
            least,
            left: GRACE - race.clock,
        });
        return;
    }
    let dt = time.delta_secs();
    if velocity.length() >= least - SHOWN {
        *fuse = (*fuse + RECOVERS * dt).min(FUSE);
        race.note = Some(RaceNote::StayAbove(least));
        return;
    }
    // A tick for every half second of it.
    let before = (*fuse * 2.0).ceil();
    *fuse -= dt;
    race.note = Some(RaceNote::SpeedUp {
        least,
        left: fuse.max(0.0),
    });
    if (*fuse * 2.0).ceil() < before {
        commands.write_message(SoundCue::flat(Sfx::Countdown));
    }
    if *fuse > 0.0 || race.verdict.is_some() {
        return;
    }
    let at = car.translation;
    commands.write_message(SoundCue::at(Sfx::Explosion, at));
    commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 6.0));
    shake.add(0.9);
    velocity.y += THROWN;
    spin.0 += car.rotation * Vec3::new(2.5, 0.0, 3.5);
    race.verdict = Some(Verdict::Lost(Loss::Blown));
}
