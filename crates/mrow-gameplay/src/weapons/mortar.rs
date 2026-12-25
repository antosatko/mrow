//! The mortar's auto aim: locks onto the enemy nearest the crosshair, steers
//! shells fired at it so they come down on it, and marks with a ring where
//! the next shell will land.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{WeaponControls, autoaim::AutoAim, model::MortarMarker, projectile::Round};
use crate::{camera::GameplayCamera, enemies::Enemy};

/// How far an enemy can be locked, in metres.
const LOCK_RANGE: f32 = 250.0;
/// How far off the crosshair an enemy can be to get locked, and to stay
/// locked, in degrees.
const LOCK_ANGLE: f32 = 10.0;
const KEEP_ANGLE: f32 = 16.0;
/// Multiplier on the locked enemy's angle, so the lock does not flicker
/// between two enemies side by side.
const KEEP_BIAS: f32 = 0.6;
/// Half the size of an enemy car: pointing anywhere on it counts as dead on.
const ENEMY_RADIUS: f32 = 2.5;
/// Fastest a tracking shell moves sideways, in m/s.
const TRACK_SPEED: f32 = 250.0;
/// Share of its scatter a Seeker shell keeps while it tracks an enemy.
const SEEKER_SCATTER: f32 = 0.25;
/// The marker's scale around a locked enemy.
const LOCKED_SCALE: f32 = 2.2;

/// The enemy the mortar fires at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lock {
    pub enemy: Entity,
    pub point: Vec3,
}

/// The mortar's current lock; without one it fires at the crosshair point.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct MortarLock(pub Option<Lock>);

/// The enemy a shell comes down on, and how far beside it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Track {
    pub enemy: Entity,
    pub offset: Vec3,
}

pub(super) fn lock_mortar(
    controls: Res<WeaponControls>,
    auto: Res<AutoAim>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    enemies: Query<(Entity, &Transform), With<Enemy>>,
    mut lock: ResMut<MortarLock>,
) {
    // With auto aim on, its enemy wherever the camera looks.
    if let Some((enemy, transform)) = auto.target.and_then(|target| enemies.get(target).ok()) {
        lock.0 = Some(Lock {
            enemy,
            point: transform.translation,
        });
        return;
    }
    let held = lock.0.map(|lock| lock.enemy);
    // No aim means a window is open.
    let camera = cameras.single().ok().filter(|_| controls.aim.is_some());
    lock.0 = camera.and_then(|camera| {
        let forward = camera.forward().as_vec3();
        enemies
            .iter()
            .filter_map(|(enemy, transform)| {
                let point = transform.translation;
                let offset = point - camera.translation();
                let distance = offset.length();
                if distance > LOCK_RANGE {
                    return None;
                }
                let size = ENEMY_RADIUS.atan2(distance);
                let angle = (forward.angle_between(offset) - size).max(0.0).to_degrees();
                let (limit, bias) = if held == Some(enemy) {
                    (KEEP_ANGLE, KEEP_BIAS)
                } else {
                    (LOCK_ANGLE, 1.0)
                };
                (angle <= limit).then_some((angle * bias, Lock { enemy, point }))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, lock)| lock)
    });
}

/// Sets a tracking shell's sideways speed so it meets its enemy when it has
/// fallen to its height. Its climb and fall stay ballistic. A shell whose
/// enemy is gone flies on as it was.
pub(super) fn track(
    round: &mut Round,
    position: Vec3,
    enemies: &Query<(&Transform, &LinearVelocity), (With<Enemy>, Without<Round>)>,
    gravity: f32,
    dt: f32,
) {
    let Some(track) = round.track else {
        return;
    };
    let Ok((enemy, velocity)) = enemies.get(track.enemy) else {
        round.track = None;
        return;
    };
    let offset = if round.effects.seeker {
        track.offset * SEEKER_SCATTER
    } else {
        track.offset
    };
    let target = enemy.translation + offset;
    let g = gravity * round.gravity;
    let climb = round.velocity.y;
    let reach = climb * climb + 2.0 * g * (position.y - target.y);
    if g <= 0.0 || reach < 0.0 {
        return;
    }
    let time = ((climb + reach.sqrt()) / g).max(dt).max(1e-3);
    let sideways =
        ((target + velocity.0 * time - position).xz() / time).clamp_length_max(TRACK_SPEED);
    round.velocity.x = sideways.x;
    round.velocity.z = sideways.y;
}

/// Puts the marker around the locked enemy, else on the ground under the
/// crosshair.
pub(super) fn place_mortar_marker(
    controls: Res<WeaponControls>,
    lock: Res<MortarLock>,
    mut markers: Query<(&mut Transform, &mut Visibility), With<MortarMarker>>,
) {
    for (mut transform, mut visibility) in &mut markers {
        let (point, scale) = match (lock.0, controls.aim) {
            (Some(lock), _) => (lock.point, LOCKED_SCALE),
            (None, Some(aim)) => (aim + Vec3::Y * 0.15, 1.0),
            (None, None) => {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            }
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.set_if_neq(Transform::from_translation(point).with_scale(Vec3::splat(scale)));
    }
}
