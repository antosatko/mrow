//! How woken wrecks move: they rise slowly through the sea floor, water
//! pouring off their sides; they steer where `crew.rs` orders them, turning
//! before they gather way; and they go down at last, or come up once more
//! (`home.rs`).

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::{math::Affine3A, prelude::*};

use super::{Fight, HEALTH, Role, Woken, waters::DRAUGHT};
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
/// Seconds water still pours off the decks once it is up.
const DRAIN: f32 = 4.0;
/// Seconds all of it takes.
pub(super) const EMERGENCE: f32 = RISING.2 + HEAVE.1 + 1.0;
/// How fast the big one and a gunboat answer the helm (radians a second) and
/// gather way (m/s²).
const HELM: [f32; 2] = [0.11, 0.26];
const GAIN: [f32; 2] = [0.5, 1.6];
/// How near its goal a ship slows, and has arrived (m).
const SLOWS: f32 = 26.0;
const THERE: f32 = 7.0;
/// Room kept between two hulls (m).
const APART: f32 = 9.0;
/// Seconds a ship takes to go under, and how deep.
pub(super) const SINKING: f32 = 12.0;
const DEPTH: f32 = 15.0;

/// Where a ship is and where it is going, in the world.
#[derive(Component, Clone, Copy)]
pub(super) struct Course {
    /// How it lay under the sea floor, and the frame its hull hangs in.
    rest: Transform,
    frame: Affine3A,
    pub at: Vec2,
    pub heading: f32,
    speed: f32,
    /// Where it is to go, and how fast (m/s).
    pub goal: Option<(Vec2, f32)>,
    /// Seconds since it woke.
    age: f32,
    spray: f32,
}

impl Course {
    pub(super) fn new(global: &GlobalTransform, local: &Transform) -> Self {
        let rest = global.compute_transform();
        let bow = rest.forward();
        Self {
            rest,
            frame: global.affine() * local.compute_affine().inverse(),
            at: rest.translation.xz(),
            heading: (-bow.x).atan2(-bow.z),
            speed: 0.0,
            goal: None,
            age: 0.0,
            spray: 0.0,
        }
    }

    fn bow(&self) -> Vec2 {
        -Vec2::new(self.heading.sin(), self.heading.cos())
    }

    /// The hull's own transform for a place in the world.
    fn local(&self, world: Transform) -> Transform {
        let within = self.frame.inverse() * world.compute_affine();
        Transform::from_matrix(Mat4::from(within))
    }

    /// How it floats, `deep` under the sea and tilted.
    pub(super) fn afloat(&self, deep: f32, tilt: Quat) -> Transform {
        let at = Vec3::new(self.at.x, WATER_LEVEL - deep, self.at.y);
        let turned = Quat::from_rotation_y(self.heading) * tilt;
        self.local(Transform::from_translation(at).with_rotation(turned))
    }
}

/// Half a ship's length.
pub(super) fn half(role: Role) -> f32 {
    if role == Role::Captain { 25.0 } else { 10.5 }
}

/// Raises the ships and takes them where they are ordered.
pub(super) fn sail(
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut ships: Query<(Entity, &Woken, &mut Course, &mut Transform, &mut Visibility)>,
    mut shake: ResMut<CameraShake>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let others: Vec<(Entity, Vec2, f32, Role)> = (ships.iter())
        .filter(|(_, ship, ..)| ship.sunk.is_none())
        .map(|(entity, ship, course, ..)| (entity, course.at, half(ship.role), ship.role))
        .collect();
    for (entity, ship, mut course, mut place, mut shown) in &mut ships {
        if ship.sunk.is_some() {
            continue;
        }
        let big = ship.role == Role::Captain;
        let before = course.age;
        course.age += dt;
        let age = course.age;
        let (from, takes) = if big {
            (RISING.2, HEAVE.1)
        } else {
            (RISING.0 + RISING.1 * ship.turn as f32, HEAVE.0)
        };
        let long = half(ship.role);
        let sea = Vec3::new(course.at.x, WATER_LEVEL, course.at.y);
        if (before..age).contains(&from) {
            cues.write(SoundCue::at(Sfx::WreckWake, sea));
        }
        let up = ((age - from) / takes).clamp(0.0, 1.0);
        let up = up * up * (3.0 - 2.0 * up);

        // The helm first: they turn nearly on the spot.
        let mut wanted = 0.0;
        if up >= 1.0
            && let Some((goal, pace)) = course.goal
        {
            let to = goal - course.at;
            let off = ((-to.x).atan2(-to.y) - course.heading + PI).rem_euclid(TAU) - PI;
            let helm = HELM[usize::from(!big)] * dt;
            if to.length() < THERE {
                course.goal = None;
            } else {
                course.heading += off.clamp(-helm, helm);
                wanted = pace * (to.length() / SLOWS).min(1.0) * off.cos().max(0.0).powi(2);
            }
            let bow = course.bow();
            // The smaller give way to the bigger, and to those before them.
            let blocked = others.iter().any(|(other, at, room, role)| {
                let to = *at - course.at;
                *other != entity
                    && (*role, *other) < (ship.role, entity)
                    && to.length() < long + room + APART
                    && to.dot(bow) > 0.0
            });
            let ahead = course.at + bow * (long + 4.0);
            if blocked {
                wanted = 0.0;
            } else if terrain.height.height(ahead.x, ahead.y) > WATER_LEVEL - DRAUGHT * 0.6 {
                wanted = 0.0;
                if off.abs() < 0.3 {
                    course.goal = None;
                }
            }
        }
        let gain = GAIN[usize::from(!big)] * dt;
        course.speed += (wanted - course.speed).clamp(-gain * 2.0, gain);
        let way = course.bow() * course.speed;
        course.at += way * dt;

        // The sea floor gives it up slowly, the bow a touch before the stern.
        if up > 0.0 {
            shown.set_if_neq(Visibility::Inherited);
        }
        if up < 1.0 {
            let deep = course.rest.translation.y;
            let bow_first = Quat::from_rotation_x(0.06 * (PI * up).sin());
            let level = Quat::from_rotation_y(course.heading) * bow_first;
            let world = Transform::from_translation(sea.with_y(deep + (WATER_LEVEL - deep) * up))
                .with_rotation(course.rest.rotation.slerp(level, up));
            *place = course.local(world);
            if up > 0.0 {
                shake.add(dt * if big { 0.35 } else { 0.12 });
            }
        } else {
            *place = course.afloat(0.0, Quat::IDENTITY);
        }

        course.spray -= dt;
        if course.spray > 0.0 {
            continue;
        }
        course.spray = 0.14;
        let bow = Vec3::new(course.bow().x, 0.0, course.bow().y);
        let beam = bow.cross(Vec3::Y) * long * 0.2;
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
        if course.speed > 0.8 {
            let world = Vec3::new(way.x, 0.0, way.y);
            let size = 0.35 + 0.05 * course.speed;
            let (ahead, astern) = (sea + bow * long, sea - bow * long);
            commands.burst(move |p| particles::splash(p, ahead, size));
            commands.burst(move |p| particles::wake(p, astern, world, 1.2));
        }
    }
}

/// How a ship lies `age` seconds after it began to go down, bow or stern
/// first.
pub(super) fn going_down(course: &Course, role: Role, whole: f32, age: f32) -> Transform {
    let bow = if role == Role::Captain { 1.0 } else { -1.0 };
    let share = (age / SINKING).clamp(0.0, 1.0);
    let tilt = Quat::from_rotation_x(-0.42 * bow * share)
        * Quat::from_rotation_z(0.3 * share * (whole / HEALTH.1).min(1.5));
    course.afloat(DEPTH * share * share, tilt)
}

/// Takes ships that are done for under.
pub(super) fn sink(
    time: Res<Time>,
    fight: Res<Fight>,
    mut ships: Query<(&mut Woken, &Course, &mut Transform, &mut Visibility)>,
    mut commands: Commands,
) {
    if fight.stage == super::Stage::Home {
        return;
    }
    for (mut ship, course, mut place, mut shown) in &mut ships {
        let (role, whole) = (ship.role, ship.whole);
        let Some(age) = &mut ship.sunk else {
            continue;
        };
        let before = *age;
        *age = (*age + time.delta_secs()).min(SINKING);
        *place = going_down(course, role, whole, *age);
        if *age >= SINKING {
            shown.set_if_neq(Visibility::Hidden);
        } else if (*age / 1.1) as u32 != (before / 1.1) as u32 {
            let at = Vec3::new(course.at.x, WATER_LEVEL, course.at.y);
            commands.burst(move |p| particles::splash(p, at, 3.5));
        }
    }
}

/// What lets a wreck's hull move.
pub(super) fn cast_off(global: &GlobalTransform, local: &Transform) -> impl Bundle {
    (RigidBody::Kinematic, Course::new(global, local))
}
