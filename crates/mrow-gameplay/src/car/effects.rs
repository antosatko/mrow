//! Visual traction feedback: dark skid marks where tires slide, and dust
//! kicked up by sliding or fast wheels. Both are capped and recycle their
//! oldest entities.

use std::collections::VecDeque;

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};

use super::{AiWheel, Wheel};
use crate::terrain::WATER_LEVEL;
use mrow_core::state::AppState;

/// Tire slide speed (m/s) above which a wheel leaves a skid mark.
const SKID_SLIP: f32 = 2.5;
const SKID_WIDTH: f32 = 0.26;
/// Shortest segment drawn; shorter movements extend the same segment.
const SKID_STEP: f32 = 0.35;
const MAX_SKID_SEGMENTS: usize = 900;
/// Slide speed above which a wheel throws dust, and wheel speed that does.
const DUST_SLIP: f32 = 1.5;
const DUST_SPEED: f32 = 14.0;
const DUST_LIFETIME: f32 = 0.9;
const MAX_DUST: usize = 260;

#[derive(Resource)]
pub(super) struct EffectAssets {
    skid_mesh: Handle<Mesh>,
    skid_material: Handle<StandardMaterial>,
    dust_mesh: Handle<Mesh>,
    dust_material: Handle<StandardMaterial>,
    splash_material: Handle<StandardMaterial>,
}

/// Live skid segments (oldest first), each wheel's last mark point, and
/// live dust puffs.
#[derive(Resource, Default)]
pub(super) struct EffectState {
    segments: VecDeque<Entity>,
    last_mark: [Option<Vec3>; 4],
    puffs: VecDeque<Entity>,
    dust_timer: [f32; 4],
}

#[derive(Component)]
pub(super) struct DustPuff {
    age: f32,
    velocity: Vec3,
    size: f32,
}

pub(super) fn setup_effects(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(EffectAssets {
        skid_mesh: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
        skid_material: materials.add(StandardMaterial {
            base_color: Color::srgba(0.05, 0.05, 0.05, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            // Draw over the ground it lies on.
            depth_bias: 50.0,
            ..default()
        }),
        dust_mesh: meshes.add(
            Sphere::new(0.5)
                .mesh()
                .ico(1)
                .expect("one subdivision is within the icosphere limit"),
        ),
        dust_material: materials.add(StandardMaterial {
            base_color: Color::srgba(0.72, 0.66, 0.55, 0.32),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        splash_material: materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.96, 1.0, 0.55),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    });
    commands.insert_resource(EffectState::default());
}

pub(super) fn clear_effects(mut state: ResMut<EffectState>) {
    // The entities despawn with `AppState::InGame`.
    *state = EffectState::default();
}

pub(super) fn skid_marks(
    mut commands: Commands,
    physics: Res<Time<Physics>>,
    assets: Res<EffectAssets>,
    mut state: ResMut<EffectState>,
    wheels: Query<&Wheel, Without<AiWheel>>,
) {
    if physics.is_paused() {
        return;
    }
    for wheel in &wheels {
        let index = wheel.index;
        let marking = wheel.grounded && wheel.slip > SKID_SLIP && wheel.contact.y > WATER_LEVEL;
        if !marking {
            state.last_mark[index] = None;
            continue;
        }
        let point = wheel.contact + wheel.normal * 0.03;
        let Some(last) = state.last_mark[index] else {
            state.last_mark[index] = Some(point);
            continue;
        };
        let along = point - last;
        let length = along.length();
        if length < SKID_STEP {
            continue;
        }
        state.last_mark[index] = Some(point);
        if length > 3.0 {
            // A jump or reset: start a new mark.
            continue;
        }
        // Lay the unit plane along the segment, flat on the ground.
        let forward = along / length;
        let rotation = Transform::IDENTITY
            .looking_to(forward, wheel.normal)
            .rotation;
        let entity = commands
            .spawn((
                Mesh3d(assets.skid_mesh.clone()),
                MeshMaterial3d(assets.skid_material.clone()),
                Transform::from_translation((point + last) * 0.5)
                    .with_rotation(rotation)
                    .with_scale(Vec3::new(SKID_WIDTH, 1.0, length + 0.05)),
                NotShadowCaster,
                DespawnOnExit::<AppState>(AppState::InGame),
            ))
            .id();
        state.segments.push_back(entity);
        while state.segments.len() > MAX_SKID_SEGMENTS {
            if let Some(old) = state.segments.pop_front() {
                commands.entity(old).try_despawn();
            }
        }
    }
}

pub(super) fn dust(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    assets: Res<EffectAssets>,
    mut state: ResMut<EffectState>,
    wheels: Query<&Wheel, Without<AiWheel>>,
    cars: Query<&LinearVelocity, With<super::Car>>,
) {
    if physics.is_paused() {
        return;
    }
    let speed = cars.single().map_or(0.0, |velocity| velocity.0.length());
    for wheel in &wheels {
        let index = wheel.index;
        let intensity = if wheel.grounded && wheel.contact.y > WATER_LEVEL + 0.2 {
            ((wheel.slip - DUST_SLIP) / 6.0).max(0.0) + ((speed - DUST_SPEED) / 30.0).max(0.0)
        } else {
            0.0
        };
        if intensity <= 0.0 {
            state.dust_timer[index] = 0.0;
            continue;
        }
        // More intense dust spawns puffs more often.
        state.dust_timer[index] += time.delta_secs() * (6.0 + 40.0 * intensity.min(1.0));
        while state.dust_timer[index] >= 1.0 {
            state.dust_timer[index] -= 1.0;
            let seed = time.elapsed_secs() * 97.0 + index as f32 * 13.0 + state.puffs.len() as f32;
            let scatter = Vec3::new(seed.sin(), 0.0, (seed * 1.7).cos()) * 0.25;
            let entity = commands
                .spawn((
                    Mesh3d(assets.dust_mesh.clone()),
                    MeshMaterial3d(assets.dust_material.clone()),
                    Transform::from_translation(wheel.contact + Vec3::Y * 0.15 + scatter)
                        .with_scale(Vec3::splat(0.2)),
                    DustPuff {
                        age: 0.0,
                        velocity: wheel.normal * 0.8 + scatter * 2.0,
                        size: 0.8 + intensity.min(1.5),
                    },
                    NotShadowCaster,
                    DespawnOnExit::<AppState>(AppState::InGame),
                ))
                .id();
            state.puffs.push_back(entity);
            while state.puffs.len() > MAX_DUST {
                if let Some(old) = state.puffs.pop_front() {
                    commands.entity(old).try_despawn();
                }
            }
        }
    }
}

/// A ring of spray where the car skips off the sea.
pub(super) fn splash(
    mut commands: Commands,
    assets: Res<EffectAssets>,
    mut state: ResMut<EffectState>,
    mut skipped: MessageReader<super::CarSkipped>,
) {
    const DROPS: usize = 18;
    for skip in skipped.read() {
        let strength = (skip.speed / 30.0).clamp(0.6, 1.6);
        for drop in 0..DROPS {
            let angle = drop as f32 / DROPS as f32 * std::f32::consts::TAU;
            let out = Vec3::new(angle.cos(), 0.0, angle.sin());
            let entity = commands
                .spawn((
                    Mesh3d(assets.dust_mesh.clone()),
                    MeshMaterial3d(assets.splash_material.clone()),
                    Transform::from_translation(skip.at + out * 1.2 + Vec3::Y * 0.2)
                        .with_scale(Vec3::splat(0.3)),
                    DustPuff {
                        age: 0.0,
                        velocity: (out * 3.5 + Vec3::Y * 2.5) * strength,
                        size: 1.2 * strength,
                    },
                    NotShadowCaster,
                    DespawnOnExit::<AppState>(AppState::InGame),
                ))
                .id();
            state.puffs.push_back(entity);
        }
        while state.puffs.len() > MAX_DUST {
            if let Some(old) = state.puffs.pop_front() {
                commands.entity(old).try_despawn();
            }
        }
    }
}

/// Puffs rise, grow, then shrink away.
pub(super) fn age_dust(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut state: ResMut<EffectState>,
    mut puffs: Query<(Entity, &mut DustPuff, &mut Transform)>,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    let mut expired = false;
    for (entity, mut puff, mut transform) in &mut puffs {
        puff.age += dt;
        let life = puff.age / DUST_LIFETIME;
        if life >= 1.0 {
            commands.entity(entity).despawn();
            expired = true;
            continue;
        }
        transform.translation += puff.velocity * dt;
        puff.velocity *= 1.0 - 2.0 * dt;
        let grow = (life * 3.0).min(1.0);
        let fade = 1.0 - ((life - 0.6) / 0.4).max(0.0);
        transform.scale = Vec3::splat(0.2 + puff.size * grow * fade);
    }
    if expired {
        let live: Vec<Entity> = state
            .puffs
            .iter()
            .copied()
            .filter(|e| puffs.contains(*e))
            .collect();
        state.puffs = live.into();
    }
}
