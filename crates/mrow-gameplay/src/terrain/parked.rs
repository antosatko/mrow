//! Parked cars: fixed and solid until something is about to run into one,
//! then loose bodies that the physics shoves, spins and rolls like any car.
//! Also what a crash between two cars sounds like and does to the player's.

use avian3d::prelude::*;
use bevy::{ecs::entity::EntityHashMap, prelude::*};

use super::{
    debris::{Debris, PropWear},
    imposters::drop_imposter,
};
use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{AiCar, Car, CarHit},
    enemies::{EnemyWreck, knock_props},
    layers::GameLayer,
    utilities::{Utility, UtilitySlots},
};
use mrow_core::state::AppState;

/// Mass per cubic metre of the box around a car: a hatchback weighs about
/// what the player's car does, a van half as much again.
const DENSITY: f32 = 84.0;
/// Height of a car's floor pan and engine, where its weight sits.
const LOW: f32 = 0.5;
/// Its wheels are locked: it slides at about half a g.
const FRICTION: f32 = 0.55;
const BOUNCE: f32 = 0.25;
/// Physics steps ahead in which a car is let loose before it is met.
const AHEAD: i32 = 3;
/// Slower than this, in m/s, nothing is met.
const STILL: f32 = 0.2;
/// Metres from the player past which a loose car is taken away: out of
/// sight, so its place can be filled afresh.
const FORGOTTEN: f32 = 400.0;
/// The change of speed (m/s) from which a crash is heard, from which it
/// hurts, and the share of the rest that does.
const HEARD: f32 = 1.2;
const HURTS: f32 = 3.0;
const BLOW: f32 = 0.5;
/// Share of the blow left with a ram plate.
const RAMMED: f32 = 0.3;
/// Seconds between the sounds of two crashes.
const PAUSE: f32 = 0.15;

/// A car parked in the world, whether it still stands where it was put.
#[derive(Component)]
pub(crate) struct ParkedCar;

/// A parked car that has been let loose.
#[derive(Component)]
pub(crate) struct Loose;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(FixedUpdate, let_loose.run_if(in_state(AppState::InGame)))
        .add_systems(FixedLast, crash.run_if(in_state(AppState::InGame)))
        .add_systems(
            Update,
            (knock_props::<With<Loose>>, forget)
                .in_set(GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame)),
        );
}

/// A car's collider from the box around its model: the body, rounded so it
/// rides up kerbs, and a narrower cabin.
pub(super) fn shape(low: Vec3, high: Vec3) -> Collider {
    const ROUND: f32 = 0.12;
    let size = high - low;
    let middle = low.midpoint(high);
    let waist = size.y * 0.55;
    let body = Vec3::new(size.x, waist, size.z) - ROUND * 2.0;
    let cabin = Vec3::new(size.x * 0.8, size.y - waist, size.z * 0.55);
    Collider::compound(vec![
        (
            Vec3::new(middle.x, low.y + waist / 2.0, middle.z),
            Quat::IDENTITY,
            Collider::round_cuboid(body.x, body.y, body.z, ROUND),
        ),
        (
            Vec3::new(middle.x, low.y + (waist + size.y) / 2.0, middle.z),
            Quat::IDENTITY,
            Collider::cuboid(cabin.x, cabin.y, cabin.z),
        ),
    ])
}

/// The body of a car whose collider is `shape`, standing still.
pub(super) fn body(shape: &Collider) -> impl Bundle {
    let size = shape.shape().compute_local_aabb().extents();
    (
        ParkedCar,
        RigidBody::Static,
        Mass(DENSITY * size.element_product()),
        CenterOfMass::new(0.0, LOW, 0.0),
        NoAutoCenterOfMass,
        Friction::new(FRICTION),
        Restitution::new(BOUNCE),
        AngularDamping(0.6),
        CollisionLayers::new(
            GameLayer::Prop,
            [
                GameLayer::Ground,
                GameLayer::Car,
                GameLayer::Prop,
                GameLayer::Debris,
            ],
        ),
    )
}

/// Makes the parked car `root` a loose body, moving at `velocity` more than
/// it did.
pub(super) fn shove(world: &mut World, root: Entity, velocity: Vec3) {
    if world.get::<ParkedCar>(root).is_none() {
        return;
    }
    if world.get::<Loose>(root).is_none() {
        let Some(place) = world.get::<GlobalTransform>(root) else {
            return;
        };
        let place = place.compute_transform();
        drop_imposter(world, root);
        world.entity_mut(root).remove::<ChildOf>().insert((
            Loose,
            place,
            RigidBody::Dynamic,
            TransformInterpolation,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
    if velocity == Vec3::ZERO {
        return;
    }
    let mut root = world.entity_mut(root);
    root.remove::<PropWear>();
    if let Some(mut linear) = root.get_mut::<LinearVelocity>() {
        linear.0 += velocity;
    }
    if let Some(mut angular) = root.get_mut::<AngularVelocity>() {
        angular.0 += Vec3::Y.cross(velocity) * 0.12;
    }
}

/// Lets go of the parked cars that a moving body is about to meet, so that
/// even the first blow is between two free bodies.
fn let_loose(
    time: Res<Time>,
    spatial: SpatialQuery,
    movers: Query<
        (
            Entity,
            &RigidBody,
            &Collider,
            &Position,
            &Rotation,
            &LinearVelocity,
        ),
        Without<Debris>,
    >,
    parked: Query<(), (With<ParkedCar>, Without<Loose>)>,
    colliders: Query<&ColliderOf>,
    mut commands: Commands,
) {
    if parked.is_empty() {
        return;
    }
    for (mover, body, collider, position, rotation, velocity) in &movers {
        if !body.is_dynamic() || velocity.length() < STILL {
            continue;
        }
        let filter = SpatialQueryFilter::from_mask(GameLayer::Prop).with_excluded_entities([mover]);
        for step in 0..=AHEAD {
            let at = position.0 + velocity.0 * time.delta_secs() * step as f32;
            for hit in spatial.shape_intersections(collider, at, rotation.0, &filter) {
                let root = colliders.get(hit).map_or(hit, |of| of.body);
                if parked.contains(root) {
                    commands.queue(move |world: &mut World| shove(world, root, Vec3::ZERO));
                }
            }
        }
    }
}

type Cars = Or<(With<Car>, With<AiCar>, With<EnemyWreck>, With<ParkedCar>)>;

/// Sounds a crash between two cars by how much the physics changed their
/// speed, and passes the blow on to the player.
fn crash(
    time: Res<Time>,
    collisions: Collisions,
    cars: Query<(Entity, &Position, &LinearVelocity, Has<Car>, Has<ParkedCar>), Cars>,
    slots: Res<UtilitySlots>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
    mut cues: MessageWriter<SoundCue>,
    mut pause: Local<f32>,
    mut before: Local<EntityHashMap<Vec3>>,
) {
    *pause -= time.delta_secs();
    for pair in collisions.iter() {
        let (Some(a), Some(b)) = (pair.body1, pair.body2) else {
            continue;
        };
        let Ok([a, b]) = cars.get_many([a, b]) else {
            continue;
        };
        // The speed the step gave or took from the one it moved more.
        let [jolt, other] = [a, b].map(|(car, _, velocity, ..)| {
            let before = before.get(&car).copied().unwrap_or_default();
            velocity.distance(before)
        });
        let jolt = jolt.max(other);
        if !pair.is_touching() {
            continue;
        }
        if jolt < HEARD {
            continue;
        }
        if *pause <= 0.0 {
            *pause = PAUSE;
            let at = a.1.0.midpoint(b.1.0);
            cues.write(SoundCue::at(Sfx::HitMetal, at).gain((0.3 + jolt * 0.08).min(1.0)));
        }
        if a.3 || b.3 {
            shake.add((jolt * 0.04).min(0.5));
            // Fights and races have hurts of their own.
            if a.4 || b.4 {
                let share = if slots.working(Utility::RamPlate) {
                    BLOW * RAMMED
                } else {
                    BLOW
                };
                hits.write(CarHit {
                    impact: (jolt - HURTS).max(0.0) * share,
                });
            }
        }
    }
    before.clear();
    let moving = cars.iter().filter(|car| car.2.0 != Vec3::ZERO);
    before.extend(moving.map(|car| (car.0, car.2.0)));
}

fn forget(
    mut commands: Commands,
    player: Query<&Position, With<Car>>,
    loose: Query<(Entity, &Position), With<Loose>>,
) {
    let Ok(player) = player.single() else {
        return;
    };
    for (car, position) in &loose {
        if position.distance(player.0) > FORGOTTEN {
            commands.entity(car).despawn();
        }
    }
}
