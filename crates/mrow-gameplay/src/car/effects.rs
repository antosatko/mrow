//! What driving leaves behind: dark skid marks where tires slide, capped and
//! recycling the oldest, and the particles of tyres, landings, splashes and a
//! failing engine.

use std::collections::VecDeque;

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};

use super::{AiWheel, CarDamage, CarTelemetry, CarTuning, Wheel};
use crate::{
    particles::{self, Particles, Tyre},
    terrain::{Going, SNOW_LINE, WATER_LEVEL, smoothstep},
    weather::Weather,
};
use mrow_core::state::AppState;

/// Tire slide speed (m/s) above which a wheel leaves a skid mark.
const SKID_SLIP: f32 = 2.5;
const SKID_WIDTH: f32 = 0.26;
/// Shortest segment drawn; shorter movements extend the same segment.
const SKID_STEP: f32 = 0.35;
const MAX_SKID_SEGMENTS: usize = 900;
/// How far away tyres still raise dust, in metres.
const DUST_SEEN: f32 = 260.0;
/// Share of its durability below which the car smokes.
const SMOKES_BELOW: f32 = 0.35;

#[derive(Resource)]
pub(super) struct EffectAssets {
    skid_mesh: Handle<Mesh>,
    skid_material: Handle<StandardMaterial>,
}

/// Live skid segments (oldest first) and each wheel's last mark point.
#[derive(Resource, Default)]
pub(super) struct EffectState {
    segments: VecDeque<Entity>,
    last_mark: [Option<Vec3>; 4],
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
        let marking = wheel.grounded && wheel.slip > SKID_SLIP && !wheel.in_water;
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

/// What every car's tyres throw up, by the ground they are on.
pub(super) fn tyre_dust(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    weather: Res<Weather>,
    mut particles: ResMut<Particles>,
    wheels: Query<(&Wheel, &ChildOf)>,
    cars: Query<&LinearVelocity>,
) {
    if physics.is_paused() {
        return;
    }
    let wet = weather.wet();
    for (wheel, parent) in &wheels {
        if !wheel.grounded || !particles.seen_within(wheel.contact, DUST_SEEN) {
            continue;
        }
        let velocity = cars.get(parent.parent()).map_or(Vec3::ZERO, |car| car.0);
        if velocity.length_squared() < 1.0 && wheel.slip < 1.0 {
            continue;
        }
        particles::tyre(
            &mut particles,
            &Tyre {
                at: wheel.contact,
                normal: wheel.normal,
                velocity,
                slip: wheel.slip,
                going: Going::under(wheel.footing, 0.0, false),
                wet,
                in_water: wheel.in_water,
                snow: snow_at(wheel.contact.y),
                dt: time.delta_secs(),
            },
        );
    }
}

fn snow_at(height: f32) -> f32 {
    smoothstep(SNOW_LINE - 6.0, SNOW_LINE + 4.0, height)
}

/// Dust pressed out from under the car as it lands.
pub(super) fn landing_dust(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    telemetry: Res<CarTelemetry>,
    weather: Res<Weather>,
    mut particles: ResMut<Particles>,
    cars: Query<(&Transform, &LinearVelocity), With<super::Car>>,
    mut airtime: Local<f32>,
) {
    if physics.is_paused() {
        return;
    }
    if telemetry.grounded_wheels == 0 {
        *airtime += time.delta_secs();
        return;
    }
    let flown = std::mem::take(&mut *airtime);
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let at = car.translation - Vec3::Y * 0.5;
    if flown > 0.35 && at.y > WATER_LEVEL + 0.5 {
        let blow = ((flown - 0.35) / 1.2).min(1.0) * (1.0 - 0.7 * weather.wet());
        particles::landing(&mut particles, at, velocity.0, blow, snow_at(at.y));
    }
}

/// Water thrown up where the car skips off the sea or drives into water.
pub(super) fn splash(
    mut particles: ResMut<Particles>,
    mut skipped: MessageReader<super::CarSkipped>,
    wheels: Query<&Wheel, Without<AiWheel>>,
    cars: Query<&LinearVelocity, With<super::Car>>,
    mut was_in: Local<bool>,
) {
    for skip in skipped.read() {
        let size = (skip.speed / 26.0).clamp(0.6, 1.7);
        particles::splash(&mut particles, skip.at, size);
    }
    let touching = wheels.iter().find(|wheel| wheel.grounded && wheel.in_water);
    let speed = cars.single().map_or(0.0, |velocity| velocity.0.length());
    if let Some(wheel) = touching
        && !*was_in
        && speed > 5.0
    {
        let size = (speed / 24.0).clamp(0.4, 1.4);
        particles::splash(&mut particles, wheel.contact + Vec3::Y * 0.2, size);
    }
    if touching.is_some() || wheels.iter().any(|wheel| wheel.grounded) {
        *was_in = touching.is_some();
    }
}

/// Sparks where the car is struck or runs into something hard.
pub(super) fn knock_sparks(
    mut hits: MessageReader<super::CarHit>,
    tuning: Res<CarTuning>,
    mut particles: ResMut<Particles>,
    cars: Query<(&Transform, &LinearVelocity), With<super::Car>>,
) {
    let hardest = hits.read().map(|hit| hit.impact).fold(0.0, f32::max);
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    if hardest > 1.0 {
        let ahead = velocity.0.normalize_or(car.forward().into());
        let at = car.translation + ahead * tuning.body_half_size.z;
        let blow = (hardest / 12.0).min(1.0);
        particles::metal_sparks(&mut particles, at, velocity.0, blow);
    }
}

/// Smoke from under the bonnet once the car is badly hurt, and at last fire.
pub(super) fn engine_smoke(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    damage: Res<CarDamage>,
    tuning: Res<CarTuning>,
    mut particles: ResMut<Particles>,
    cars: Query<(&Transform, &LinearVelocity), With<super::Car>>,
) {
    let left = damage.current / damage.max.max(1.0);
    if physics.is_paused() || left > SMOKES_BELOW {
        return;
    }
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let half = tuning.body_half_size;
    let bonnet = car.transform_point(Vec3::new(0.0, half.y * 0.6, -half.z * 0.75));
    let hurt = 1.0 - left.max(0.0) / SMOKES_BELOW;
    particles::failing_engine(&mut particles, bonnet, velocity.0, hurt, time.delta_secs());
}
