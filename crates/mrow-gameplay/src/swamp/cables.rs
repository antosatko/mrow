//! The cables of the hook turrets: how a hook flies, bites into the car and
//! holds it. A cable gives a little and then pulls as hard as the car can, so
//! that it can strain but not leave; it is slowly reeled in until the car is
//! by the wreck.

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{Act, Event, Staged, turrets::HookTurret};
use crate::{
    assets::{model_mesh, model_paint},
    audio::{Drone, Sfx, SoundCue},
    camera::CameraShake,
    car::{Car, CarTuning},
    particles::{self, Burst as _},
    ships::hanging_line,
};

const HOOK: &str = "weapons/grapnel.glb";
/// Seconds a hook flies, and takes to come back.
const FLIGHT: f32 = 0.32;
const BACK: f32 = 0.7;
/// Slack a cable has when it bites and when it is reeled in, in metres, and
/// how fast that goes.
const SLACK: f32 = 2.0;
const ROOM: f32 = 2.5;
const REEL: f32 = 1.6;
/// How hard one pulls per metre it is stretched and per m/s the car tears at
/// it, and at most, in m/s². Stretched further than `GIVES` it pays out.
const STIFF: f32 = 11.0;
const DAMPED: f32 = 3.5;
const MOST: f32 = 26.0;
const GIVES: f32 = 3.0;
/// The pull at which the car strains as hard as it shows.
const HARD: f32 = 11.0;
/// Their cold light.
pub(super) const COLD: LinearRgba = LinearRgba::rgb(0.15, 0.69, 1.0);

/// What a turret's hook is doing.
#[derive(Clone, Copy, Debug)]
pub(super) enum Cable {
    Loaded,
    /// On its way to the car, for so long.
    Flying(f32),
    /// In the car's body, at this point of it, with so much cable out.
    Held(Vec3, f32),
    /// Let go, coming back from here for so long.
    Loose(Vec3, f32),
    Spent,
}

/// The cable and the hook of a turret, once it has fired.
#[derive(Component)]
pub(super) struct Rope(Entity);
#[derive(Component)]
pub(super) struct Hook(Entity);
/// What is heard of the cables.
#[derive(Component)]
pub(super) struct Creak;

/// Where on a body of half size `half` a hook from `from`, in the car's
/// frame, bites.
fn bite(from: Vec3, half: Vec3) -> Vec3 {
    let share = (half.x / from.x.abs().max(1e-3)).min(half.z / from.z.abs().max(1e-3));
    Vec3::new(from.x * share, 0.05, from.z * share)
}

/// Fires the hooks, lets them bite, and brings them back once the ghost lets
/// go of the car.
#[allow(clippy::too_many_arguments)]
pub(super) fn fly(
    mut commands: Commands,
    time: Res<Time>,
    server: Res<AssetServer>,
    tuning: Res<CarTuning>,
    mut event: ResMut<Event>,
    mut shake: ResMut<CameraShake>,
    cars: Query<&Transform, With<Car>>,
    mut turrets: Query<(Entity, &mut HookTurret, &Transform), Without<Car>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut creaks: Query<
        (Entity, &mut Drone, &mut Transform),
        (With<Creak>, Without<HookTurret>, Without<Car>),
    >,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    let holds = matches!(event.act, Act::Hooked | Act::Talking | Act::Fighting { .. });
    let mut held = 0;
    for (entity, mut turret, place) in &mut turrets {
        let mouth = turret.mouth(place.translation);
        match turret.cable {
            Cable::Loaded if event.act == Act::Hooked && event.clock >= turret.delay => {
                turret.cable = Cable::Flying(0.0);
                commands.write_message(SoundCue::at(Sfx::Springs, mouth));
                commands.burst(move |p| particles::arc_spark(p, mouth, 0.8));
                let look = StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: COLD * 9.0,
                    ..default()
                };
                commands.spawn((
                    Name::new("Hook cable"),
                    Staged,
                    Rope(entity),
                    Mesh3d(meshes.add(hanging_line(mouth, mouth - Vec3::Z * 0.1, 0.0))),
                    MeshMaterial3d(materials.add(look)),
                    NotShadowCaster,
                    // Its mesh is remade as it moves, which leaves its
                    // bounds behind.
                    bevy::camera::visibility::NoFrustumCulling,
                    DespawnOnExit::<AppState>(AppState::InGame),
                ));
                let hook = commands
                    .spawn((
                        Name::new("Hook"),
                        Staged,
                        Hook(entity),
                        Mesh3d(model_mesh(&server, HOOK, 0)),
                        MeshMaterial3d(model_paint(&server, HOOK, 0)),
                        Transform::from_translation(mouth),
                        DespawnOnExit::<AppState>(AppState::InGame),
                    ))
                    .id();
                commands.spawn((
                    Mesh3d(model_mesh(&server, HOOK, 1)),
                    MeshMaterial3d(model_paint(&server, HOOK, 1)),
                    Transform::default(),
                    ChildOf(hook),
                ));
            }
            Cable::Flying(age) if age < FLIGHT => turret.cable = Cable::Flying(age + dt),
            Cable::Flying(_) => {
                let at = bite(
                    car.rotation.inverse() * (mouth - car.translation),
                    tuning.body_half_size,
                );
                let point = car.transform_point(at);
                turret.cable = Cable::Held(at, point.distance(mouth) + SLACK);
                shake.add(0.35);
                commands.write_message(SoundCue::flat(Sfx::HitMetal));
                commands.write_message(SoundCue::at(Sfx::ClockBreak, point).gain(0.8));
                commands.burst(move |p| {
                    particles::metal_sparks(p, point, Vec3::ZERO, 1.0);
                    p.flare(point, Vec3::new(0.3, 0.75, 1.0), 9.0, 0.35);
                });
                held += 1;
            }
            Cable::Held(at, _) if !holds => {
                turret.cable = Cable::Loose(car.transform_point(at), 0.0);
                commands.write_message(SoundCue::at(Sfx::Rack, car.translation));
            }
            Cable::Held(..) => held += 1,
            Cable::Loose(from, age) if age < BACK => turret.cable = Cable::Loose(from, age + dt),
            Cable::Loose(..) => turret.cable = Cable::Spent,
            Cable::Loaded | Cable::Spent => {}
        }
    }
    event.cables = held;
    if held == 0 {
        event.strain = 0.0;
        for (creak, ..) in &creaks {
            commands.entity(creak).despawn();
        }
        return;
    }
    let strain = event.strain;
    shake.add(0.9 * strain * strain * dt);
    let Ok((_, mut drone, mut place)) = creaks.single_mut() else {
        commands.spawn((
            Name::new("Creaking cables"),
            Creak,
            Staged,
            Drone {
                sfx: Sfx::Hull,
                reach: 14.0,
                speed: 1.0,
                level: 0.5,
            },
            Transform::from_translation(car.translation),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
        return;
    };
    place.translation = car.translation;
    drone.speed = 1.05 + 0.5 * strain;
    drone.level = 0.55 + 1.1 * strain;
}

/// Pulls the car back where a cable is taut.
pub(super) fn pull(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut event: ResMut<Event>,
    mut turrets: Query<(&mut HookTurret, &Transform)>,
    mut cars: Query<Forces, With<Car>>,
) {
    if physics.is_paused() || event.cables == 0 {
        return;
    }
    let Ok(mut car) = cars.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    let (position, rotation) = (car.position(), car.rotation());
    let velocity = car.linear_velocity();
    let mut hardest: f32 = 0.0;
    for (mut turret, place) in &mut turrets {
        let mouth = turret.mouth(place.translation);
        let Cable::Held(at, length) = &mut turret.cable else {
            continue;
        };
        let to = mouth - (position + rotation * *at);
        let distance = to.length();
        // Reeled in until the car has the wreck within reach.
        let wanted = place.translation.distance(event.spot) + ROOM;
        *length += (wanted - *length).clamp(-REEL * dt, REEL * dt);
        // One torn too far pays out rather than breaks.
        *length = length.max(distance - GIVES);
        let stretched = distance - *length;
        if stretched <= 0.0 {
            continue;
        }
        // Along the ground, so that it holds the car without tipping it.
        let way = to.with_y(to.y.min(0.0) * 0.5).normalize_or_zero();
        let torn = -velocity.dot(way);
        let pull = (STIFF * stretched + DAMPED * torn.max(0.0)).min(MOST);
        car.apply_linear_acceleration(way * pull);
        hardest = hardest.max(pull);
    }
    let strain = (hardest / HARD).min(1.0);
    event.strain += (strain - event.strain) * (6.0 * dt).min(1.0);
}

/// Runs every cable from its turret to its hook.
#[allow(clippy::type_complexity)]
pub(super) fn draw(
    mut commands: Commands,
    cars: Query<&Transform, With<Car>>,
    turrets: Query<(&HookTurret, &Transform), Without<Car>>,
    ropes: Query<(Entity, &Rope, &Mesh3d)>,
    mut hooks: Query<(Entity, &Hook, &mut Transform), (Without<Car>, Without<HookTurret>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    // Where the hook of a turret is, and how much its cable sags.
    let end = |turret: Entity| {
        let (turret, place) = turrets.get(turret).ok()?;
        let mouth = turret.mouth(place.translation);
        let (at, sag) = match turret.cable {
            Cable::Flying(age) => (mouth.lerp(car.translation, (age / FLIGHT).min(1.0)), 0.0),
            Cable::Held(at, length) => {
                let at = car.transform_point(at);
                let slack = (length - at.distance(mouth)).max(0.0);
                (at, (0.02 * slack).min(0.08))
            }
            Cable::Loose(from, age) => {
                let share = 1.0 - (age / BACK).min(1.0);
                (mouth.lerp(from, share * share), 0.05 * share)
            }
            Cable::Loaded | Cable::Spent => return None,
        };
        Some((mouth, at, sag))
    };
    for (entity, rope, mesh) in &ropes {
        let Some((mouth, at, sag)) = end(rope.0) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            *mesh = hanging_line(mouth, at + Vec3::Y * 1e-3, sag);
        }
    }
    for (entity, hook, mut place) in &mut hooks {
        let Some((mouth, at, _)) = end(hook.0) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        let way = (at - mouth).normalize_or(Vec3::NEG_Z);
        // The eye is at its origin and the flukes ahead of it.
        *place = Transform::from_translation(at - way * 0.42).looking_to(way, Vec3::Y);
    }
}
