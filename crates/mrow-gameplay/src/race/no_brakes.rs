//! The race with a truck that blows up when it is too slow for too long
//! (`RaceKind::NoBrakes`). How fast it must go rises on the way.

use avian3d::prelude::{AngularVelocity, LinearVelocity};
use bevy::prelude::*;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict, course::START_LINE,
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::Car,
    particles::{self, Burst as _},
};

/// The limit at the start and the finish in km/h, and the steps it rises by.
const LIMIT: (f32, f32) = (60.0, 100.0);
const RISE: f32 = 5.0;
const KMH: f32 = 3.6;
/// Seconds to get up to speed, and those the fuse burns; it recovers at this
/// many times the rate.
const GRACE: f32 = 7.0;
const FUSE: f32 = 3.0;
const RECOVERS: f32 = 1.5;
/// The longest a clean drive of the course may be under the limit, in seconds.
const FORCED: f32 = 1.5;
/// How fast it is thrown up when it goes, in m/s.
const THROWN: f32 = 11.0;

/// The limit in m/s, `share` of the way.
fn limit(share: f32) -> f32 {
    let wanted = LIMIT.0.lerp(LIMIT.1, share.clamp(0.0, 1.0));
    (wanted / RISE).floor() * RISE / KMH
}

/// Whether a clean drive of `course` can keep to the limit.
pub(super) fn drivable(course: &Course) -> bool {
    const STEP: f32 = 4.0;
    let finish = course.gates.last().map_or(0.0, |gate| gate.along);
    let long = (finish - START_LINE).max(1.0);
    let mut under: f32 = 0.0;
    // The first hundred metres go under the grace.
    for index in 25..(long / STEP) as usize {
        let gone = index as f32 * STEP;
        let pace = course.speed(START_LINE + gone);
        if pace >= limit(gone / long) {
            under = 0.0;
            continue;
        }
        under += STEP / pace;
        if under > FORCED {
            return false;
        }
    }
    true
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
    if velocity.length() >= least {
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
