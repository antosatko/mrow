//! The utilities that fight (`utilities.rs`): mines and the shock pulse,
//! the ram plate, and the point defense that shoots down enemy shells.

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    effects::{self, WeaponAssets},
    hostile::Hostile,
    projectile::{Round, ShotRng, Targets},
};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{Car, CarTuning},
    enemies::{Enemy, EnemyDamage},
    particles::{self, Burst as _},
    utilities::{Utility, UtilitySlots, UtilityUsed},
};

/// A mine's blast, how near an enemy sets it off, how long until it is
/// live, and how long it lies there.
const MINE_DAMAGE: f32 = 150.0;
const MINE_RADIUS: f32 = 8.0;
const MINE_TRIGGER: f32 = 4.5;
const MINE_ARMING: f32 = 0.4;
const MINE_LIFE: f32 = 40.0;
/// The shock pulse: its reach, its damage, and the speed it throws enemies
/// away with.
const PULSE_RADIUS: f32 = 20.0;
const PULSE_DAMAGE: f32 = 35.0;
const PULSE_THROW: f32 = 18.0;
/// Ramming: the least closing speed that hurts, in m/s, damage per m/s of
/// it, and seconds between blows.
const RAM_SPEED: f32 = 4.0;
const RAM_DAMAGE: f32 = 8.0;
const RAM_PAUSE: f32 = 0.35;
/// Point defense: its reach, and seconds between shots.
const DEFENSE_REACH: f32 = 45.0;
const DEFENSE_PAUSE: f32 = 0.45;

/// A mine lying on the ground.
#[derive(Component, Debug)]
pub(super) struct Mine {
    age: f32,
}

/// Lays a mine or sets off the pulse when its utility is used.
#[allow(clippy::too_many_arguments)]
pub(super) fn use_gadgets(
    mut commands: Commands,
    mut used: MessageReader<UtilityUsed>,
    tuning: Res<CarTuning>,
    assets: Res<WeaponAssets>,
    mut shake: ResMut<CameraShake>,
    mut targets: Targets,
    cars: Query<&Transform, With<Car>>,
    mut enemies: Query<(&Transform, &mut LinearVelocity), With<Enemy>>,
) {
    let Ok(car) = cars.single() else {
        used.clear();
        return;
    };
    for UtilityUsed(utility) in used.read() {
        match utility {
            Utility::Mines => {
                let behind = car.translation + car.back() * (tuning.body_half_size.z + 0.8);
                let ground = targets.terrain.height.height(behind.x, behind.z);
                // On a bridge the mine lies on the deck, not the gorge.
                let filter = SpatialQueryFilter::from_mask(crate::layers::GameLayer::Ground);
                let y = targets
                    .spatial
                    .cast_ray(behind, Dir3::NEG_Y, 60.0, true, &filter)
                    .map_or(ground, |hit| behind.y - hit.distance);
                let (body, paint) = assets.mine.clone();
                let (lamp, glow) = assets.mine_lamp.clone();
                commands.spawn((
                    Name::new("Mine"),
                    Mine { age: 0.0 },
                    Transform::from_xyz(behind.x, y + 0.1, behind.z),
                    Mesh3d(body),
                    MeshMaterial3d(paint),
                    DespawnOnExit::<AppState>(AppState::InGame),
                    children![(Mesh3d(lamp), MeshMaterial3d(glow))],
                ));
            }
            Utility::Pulse => {
                let at = car.translation;
                targets.blast(&mut commands, at, PULSE_RADIUS, PULSE_DAMAGE, PULSE_THROW);
                for (transform, mut velocity) in &mut enemies {
                    let away = (transform.translation - at).with_y(0.0);
                    let near = 1.0 - away.length() / (PULSE_RADIUS + 4.0);
                    if near > 0.0 {
                        let push = away.normalize_or(Vec3::X) * PULSE_THROW + Vec3::Y * 7.0;
                        velocity.0 += push * (0.4 + 0.6 * near);
                    }
                }
                commands.burst(move |p| particles::ring(p, at, PULSE_RADIUS));
                shake.add(0.3);
            }
            _ => {}
        }
    }
}

/// Blows up mines an enemy comes near, and old ones quietly.
#[allow(clippy::too_many_arguments)]
pub(super) fn trigger_mines(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut targets: Targets,
    mut mines: Query<(Entity, &mut Mine, &Transform)>,
    enemies: Query<&Transform, With<Enemy>>,
) {
    for (entity, mut mine, transform) in &mut mines {
        mine.age += time.delta_secs();
        let at = transform.translation;
        let near = enemies
            .iter()
            .any(|enemy| enemy.translation.distance(at) < MINE_TRIGGER);
        if mine.age > MINE_ARMING && near {
            commands.entity(entity).despawn();
            targets.blast(&mut commands, at, MINE_RADIUS, MINE_DAMAGE, 20.0);
            effects::explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, MINE_RADIUS);
            commands.write_message(SoundCue::at(Sfx::Explosion, at));
        } else if mine.age > MINE_LIFE {
            commands.entity(entity).despawn();
        }
    }
}

/// With the ram plate, an enemy the car's nose runs into is hurt and thrown
/// ahead.
pub(super) fn ram_enemies(
    time: Res<Time>,
    slots: Res<UtilitySlots>,
    tuning: Res<CarTuning>,
    mut shake: ResMut<CameraShake>,
    cars: Query<(&Transform, &LinearVelocity), (With<Car>, Without<Enemy>)>,
    mut enemies: Query<(Entity, &Transform, &mut LinearVelocity), With<Enemy>>,
    mut damage: MessageWriter<EnemyDamage>,
    mut pause: Local<f32>,
) {
    *pause -= time.delta_secs();
    if *pause > 0.0 || !slots.working(Utility::RamPlate) {
        return;
    }
    let Ok((car, speed)) = cars.single() else {
        return;
    };
    // Two cars of this size touch within this box ahead of the middle.
    let half = tuning.body_half_size;
    for (enemy, transform, mut velocity) in &mut enemies {
        let offset = transform.translation - car.translation;
        let local = car.rotation.inverse() * offset;
        let ahead = -local.z;
        let touching = ahead > 0.0
            && ahead < half.z * 2.0 + 0.9
            && local.x.abs() < half.x * 2.0 + 0.6
            && local.y.abs() < 1.8;
        let toward = offset.normalize_or(car.forward().as_vec3());
        let closing = (speed.0 - velocity.0).dot(toward);
        if !touching || closing < RAM_SPEED {
            continue;
        }
        let push = toward * closing + Vec3::Y * 3.0;
        velocity.0 += push;
        damage.write(EnemyDamage {
            enemy,
            amount: closing * RAM_DAMAGE,
            push,
        });
        shake.add((closing * 0.02).min(0.4));
        *pause = RAM_PAUSE;
    }
}

/// With the point defense on, shoots the nearest enemy round that would
/// burst out of the air, one at a time.
#[allow(clippy::too_many_arguments)]
pub(super) fn defend_car(
    mut commands: Commands,
    time: Res<Time>,
    slots: Res<UtilitySlots>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    rounds: Query<(Entity, &Round, &Transform), (With<Hostile>, Without<Car>)>,
    mut pause: Local<f32>,
) {
    *pause -= time.delta_secs();
    if *pause > 0.0 || !slots.working(Utility::PointDefense) {
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let from = car.translation + Vec3::Y * 0.8;
    let nearest = rounds
        .iter()
        .filter(|(_, round, transform)| {
            let offset = from - transform.translation;
            round.blast > 0.0 && offset.length() < DEFENSE_REACH && round.velocity.dot(offset) > 0.0
        })
        .min_by(|(_, _, a), (_, _, b)| {
            let distance = |t: &Transform| t.translation.distance_squared(from);
            distance(a).total_cmp(&distance(b))
        });
    if let Some((round, _, transform)) = nearest {
        let at = transform.translation;
        commands.entity(round).despawn();
        commands.burst(move |p| particles::beam(p, from, at, 0.1));
        effects::explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 2.0);
        commands.write_message(SoundCue::at(Sfx::MachineGun, from).gain(0.8));
        *pause = DEFENSE_PAUSE;
    }
}
