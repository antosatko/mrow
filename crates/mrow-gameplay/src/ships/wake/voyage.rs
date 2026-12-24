//! How woken wrecks move: the sea gives them up slowly, water
//! pouring off their sides; they sail figures of eight off the pier while they fight, and go down at last.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Fight, HEALTH, Stage, Woken};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    particles::{self, Burst as _},
    terrain::{Terrain, WATER_LEVEL},
};

/// Seconds after the start each begins to rise, the big one last, and the
/// seconds that takes a gunboat and the big one.
const RISING: (f32, f32, f32) = (4.5, 2.0, 7.0);
const HEAVE: (f32, f32) = (8.0, 11.0);
/// How far it founders before that (m), until its decks are awash.
const SETTLE: f32 = 4.6;
/// Seconds water still pours off the decks once it is up.
const DRAIN: f32 = 4.0;
/// Seconds all of it takes.
pub(super) const EMERGENCE: f32 = RISING.2 + HEAVE.1 + 1.0;
/// Half the length and half the width of the figure of eight they sail (m),
/// and the radians of it a second; the big one's and a gunboat's.
const EIGHT: [(f32, f32, f32); 2] = [(58.0, 21.0, 0.036), (44.0, 17.0, 0.068)];
/// Seconds to get under way, and how fast they answer the helm (radians a
/// second).
const START: f32 = 16.0;
const HELM: [f32; 2] = [0.06, 0.11];
/// Water they need under them, and room between two (m).
const DRAUGHT: f32 = 2.6;
const APART: f32 = 48.0;
/// Seconds a ship takes to go under, and how deep.
pub(super) const SINKING: f32 = 12.0;
const DEPTH: f32 = 15.0;

/// The way a woken ship takes, in the frame of where it lay.
#[derive(Component, Clone, Copy)]
pub(super) struct Course {
    /// How it lay as a wreck.
    rest: Transform,
    /// Its figure of eight, and how far round it is.
    eight: (f32, f32, f32),
    round: f32,
    heading: f32,
    /// Seconds since it woke, and since it set sail.
    age: f32,
    sailed: f32,
    spray: f32,
}

impl Course {
    pub(super) fn new(rest: Transform, big: bool) -> Self {
        Self {
            rest,
            eight: EIGHT[usize::from(!big)],
            round: 0.0,
            heading: 0.0,
            age: 0.0,
            sailed: 0.0,
            spray: 0.0,
        }
    }

    fn at(&self, round: f32) -> Vec3 {
        let (long, wide, _) = self.eight;
        self.rest.translation.with_y(0.0)
            + Vec3::new(wide * (2.0 * round).sin(), 0.0, -long * round.sin())
    }

    /// Where it goes there, for a second.
    fn way(&self, round: f32) -> Vec3 {
        let (long, wide, rate) = self.eight;
        Vec3::new(2.0 * wide * (2.0 * round).cos(), 0.0, -long * round.cos()) * rate
    }
}

/// Makes the figures of eight of ships that have just woken small enough
/// that none runs aground or into another.
pub(super) fn chart(
    terrain: Res<Terrain>,
    mut ships: Query<(&mut Course, &Woken, &GlobalTransform, &Transform), Added<Course>>,
) {
    let mut charted: Vec<(Mut<Course>, f32, bevy::math::Affine3A)> = (ships.iter_mut())
        .map(|(course, ship, global, local)| {
            let frame = global.affine() * local.compute_affine().inverse();
            (course, if ship.ship.big() { 27.0 } else { 14.0 }, frame)
        })
        .collect();
    if charted.is_empty() {
        return;
    }
    let clear = |ships: &[(Mut<Course>, f32, bevy::math::Affine3A)]| {
        (0..120).all(|step| {
            let time = step as f32 * 1.2;
            let mut spots: Vec<Vec3> = Vec::new();
            for (course, half, frame) in ships {
                let round = time * course.eight.2;
                let middle = frame.transform_point3(course.at(round));
                let way = frame
                    .transform_vector3(course.way(round))
                    .normalize_or_zero();
                let deep = [-half, 0.0, *half].into_iter().all(|along| {
                    let at = middle + way * along;
                    terrain.height.height(at.x, at.z) < WATER_LEVEL - DRAUGHT
                });
                if !deep || spots.iter().any(|spot| spot.distance(middle) < APART) {
                    return false;
                }
                spots.push(middle);
            }
            true
        })
    };
    let mut size = 1.0;
    while size > 0.15 && !clear(&charted) {
        size *= 0.8;
        for (course, ..) in &mut charted {
            course.eight.0 *= 0.8;
            course.eight.1 *= 0.8;
            // Not quite as much slower.
            course.eight.2 *= 1.1;
        }
    }
    info!("The wrecks sail {size:.2} of their course");
}

/// Raises the ships and takes them round.
pub(super) fn sail(
    time: Res<Time>,
    fight: Res<Fight>,
    mut ships: Query<(&Woken, &mut Course, &mut Transform, &GlobalTransform)>,
    mut shake: ResMut<CameraShake>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (ship, mut course, mut place, global) in &mut ships {
        if ship.sunk.is_some() || dt <= 0.0 {
            continue;
        }
        let big = ship.ship.big();
        let before = course.age;
        course.age += dt;
        let age = course.age;
        let (from, takes) = if big {
            (RISING.2, HEAVE.1)
        } else {
            (RISING.0 + RISING.1 * ship.turn as f32, HEAVE.0)
        };
        let long = if big { 25.0 } else { 13.0 };
        let sea = global.translation().with_y(WATER_LEVEL);
        let bow = global.forward().with_y(0.0).normalize_or_zero();
        let beam = bow.cross(Vec3::Y) * long * 0.2;
        if (before..age).contains(&from) {
            cues.write(SoundCue::at(Sfx::WreckWake, sea));
        }
        let up = ((age - from) / takes).clamp(0.0, 1.0);
        let up = up * up * (3.0 - 2.0 * up);

        if fight.stage == Stage::Fighting {
            course.sailed += dt;
        }
        let speed = (course.sailed / START).min(1.0);
        course.round = (course.round + course.eight.2 * speed * dt) % TAU;
        let way = course.way(course.round) * speed;
        if speed > 0.1 {
            let wanted = (-way.x).atan2(-way.z);
            let helm = HELM[usize::from(!big)] * speed * dt;
            let off = (wanted - course.heading + PI).rem_euclid(TAU) - PI;
            course.heading += off.clamp(-helm, helm);
        }

        // It founders, then the sea gives it up: slowly, the bow a touch
        // before the stern.
        let down = (age / from).min(1.0);
        let settle = SETTLE * down * down * (3.0 - 2.0 * down);
        let deep = course.rest.translation.y - settle;
        let sailing = course.at(course.round);
        place.translation = sailing.with_y(deep * (1.0 - up));
        let bow_first = 0.06 * (PI * up).sin();
        let level = Quat::from_rotation_y(course.heading) * Quat::from_rotation_x(bow_first);
        place.rotation = course.rest.rotation.slerp(level, up);
        if up > 0.0 && up < 1.0 {
            shake.add(dt * if big { 0.35 } else { 0.12 });
        }

        course.spray -= dt;
        if course.spray > 0.0 {
            continue;
        }
        course.spray = 0.14;
        let since = age - from - takes;
        if age > from * 0.4 && since < DRAIN {
            // Foam boils along the hull, and water runs off its sides.
            let along = (age * 5.3).sin();
            let force = if since > 0.0 {
                1.0 - since / DRAIN
            } else {
                0.4 + 0.6 * up.max(age / from).min(1.0)
            };
            let size = force * if big { 1.1 } else { 0.85 };
            for side in [-1.0, 1.0] {
                let at = sea + bow * long * along * side + beam * side;
                commands.burst(move |p| particles::splash(p, at, size));
            }
        }
        if way.length() > 0.8 {
            let world = global.rotation() * (place.rotation.inverse() * way);
            let (ahead, astern) = (sea + bow * long, sea - bow * long);
            commands.burst(move |p| particles::splash(p, ahead, 0.55));
            commands.burst(move |p| particles::wake(p, astern, world, 1.2));
        }
    }
}

/// Takes ships that are done for under, bow or stern first.
pub(super) fn sink(
    time: Res<Time>,
    mut ships: Query<(
        &mut Woken,
        &Course,
        &mut Transform,
        &GlobalTransform,
        &mut Visibility,
    )>,
    mut commands: Commands,
) {
    for (mut ship, course, mut place, global, mut shown) in &mut ships {
        let (bow, whole) = (if ship.ship.big() { 1.0 } else { -1.0 }, ship.whole);
        let Some(age) = &mut ship.sunk else {
            continue;
        };
        let before = *age;
        *age += time.delta_secs();
        let share = (*age / SINKING).min(1.0);
        place.translation.y = -DEPTH * share * share;
        place.rotation = Quat::from_rotation_y(course.heading)
            * Quat::from_rotation_x(-0.42 * bow * share)
            * Quat::from_rotation_z(0.3 * share * (whole / HEALTH.1).min(1.5));
        if share >= 1.0 {
            shown.set_if_neq(Visibility::Hidden);
        } else if (*age / 1.1) as u32 != (before / 1.1) as u32 {
            let at = global.translation().with_y(WATER_LEVEL);
            commands.burst(move |p| particles::splash(p, at, 3.5));
        }
    }
}

/// What lets a wreck's hull move.
pub(super) fn cast_off(rest: Transform, big: bool) -> impl Bundle {
    (RigidBody::Kinematic, Course::new(rest, big))
}
