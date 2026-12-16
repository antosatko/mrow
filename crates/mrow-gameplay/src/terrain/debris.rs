//! Running over props: when the car touches a standing tree or rock, it
//! turns into a dynamic body knocked along the car's path, and the car loses
//! some speed. Railings break by their own rule (`railings.rs`). Knocked props tumble on the ground but never touch the car
//! again, and fade out after a few seconds.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::PropKind;
use crate::{
    GameMode,
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::{Car, CarHit},
    layers::GameLayer,
    railings::{Broken, Railing},
    utilities::{Utility, UtilitySlots},
};
use mrow_core::state::AppState;

/// Seconds a knocked prop stays in the world, the last `DEBRIS_FADE` of
/// them fading out.
const DEBRIS_LIFETIME: f32 = 10.0;
const DEBRIS_FADE: f32 = 4.0;

/// Share of the speed a prop costs that is left with a ram plate.
const RAMMED: f32 = 0.3;

/// A tree or rock still standing where it was scattered.
#[derive(Component, Clone, Copy, Debug)]
pub struct StandingProp {
    pub kind: PropKind,
    pub scale: f32,
}

/// A knocked-over prop and how long it has left.
#[derive(Component, Debug)]
pub(crate) struct Debris {
    remaining: f32,
    /// The prop's own copies of its materials, made when fading starts so
    /// other props keep theirs.
    fading: Vec<Handle<StandardMaterial>>,
}

/// Mass of a prop, and the share of the car's speed hitting it costs.
fn impact(prop: StandingProp) -> (f32, f32) {
    let volume = prop.scale * prop.scale * prop.scale;
    match prop.kind {
        PropKind::Tree => (220.0 * volume, 0.08 * volume),
        PropKind::Rock => (450.0 * volume, 0.18 * volume),
        PropKind::Rail => (70.0, 0.0),
    }
}

pub(crate) fn knock_props(
    mut events: MessageReader<CollisionStart>,
    mut commands: Commands,
    mut cars: Query<(Entity, &mut LinearVelocity), With<Car>>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
    mode: Res<GameMode>,
    slots: Res<UtilitySlots>,
) {
    let Ok((car, mut car_velocity)) = cars.single_mut() else {
        events.clear();
        return;
    };
    for event in events.read() {
        let (prop_collider, prop_body) = if event.body1 == Some(car) {
            (event.collider2, event.body2)
        } else if event.body2 == Some(car) {
            (event.collider1, event.body1)
        } else {
            continue;
        };
        let Some(root) = prop_body else {
            continue;
        };
        let Ok((prop, global)) = props.get(root) else {
            continue;
        };
        if prop.kind == PropKind::Rail {
            continue;
        }
        let (_, mut slowdown) = impact(*prop);
        if slots.working(Utility::RamPlate) {
            slowdown *= RAMMED;
        }
        let velocity = car_velocity.0;
        let speed = velocity.length();
        topple(
            &mut commands,
            root,
            prop_collider,
            global,
            *prop,
            velocity * 0.6 + Vec3::Y * 0.5,
        );
        // Zen's car knocks props flying without feeling them.
        if mode.is_zen() {
            continue;
        }
        let lost = speed * slowdown.min(0.5);
        car_velocity.0 *= 1.0 - slowdown.min(0.5);
        // Saplings brush past; big trees and rocks hurt.
        hits.write(CarHit {
            impact: (lost - 1.0).max(0.0),
        });
        shake.add((slowdown * 2.0 + speed * 0.01).min(0.6));
    }
}

/// Turns a standing prop into debris moving at `velocity`, tipping over
/// along it.
pub(crate) fn topple(
    commands: &mut Commands,
    root: Entity,
    collider: Entity,
    global: &GlobalTransform,
    prop: StandingProp,
    velocity: Vec3,
) {
    let (mass, _) = impact(prop);
    let sfx = match prop.kind {
        PropKind::Tree => Sfx::HitWood,
        PropKind::Rock => Sfx::HitRock,
        PropKind::Rail => Sfx::HitMetal,
    };
    commands.write_message(
        SoundCue::at(sfx, global.translation()).gain(0.5 + 0.4 * prop.scale.min(1.2)),
    );
    let direction = Vec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
    let speed = velocity.length() / 0.6;
    let tip_axis = Vec3::Y.cross(direction);
    let spin = match prop.kind {
        PropKind::Tree => 0.25 * speed.min(25.0),
        PropKind::Rock => 0.1 * speed.min(25.0),
        PropKind::Rail => 0.2 * speed.min(25.0),
    };
    commands
        .entity(root)
        .remove::<(StandingProp, PropWear, ChildOf)>()
        .insert((
            global.compute_transform(),
            RigidBody::Dynamic,
            Mass(mass),
            LinearVelocity(velocity),
            AngularVelocity(tip_axis * spin),
            Debris {
                remaining: DEBRIS_LIFETIME,
                fading: Vec::new(),
            },
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    commands
        .entity(collider)
        .remove::<(Sensor, CollisionEventsEnabled, Railing, Broken)>()
        .insert(CollisionLayers::new(
            GameLayer::Debris,
            [GameLayer::Ground, GameLayer::Debris],
        ));
}

/// Damage a standing prop has taken from weapons.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct PropWear(pub f32);

/// Weapon damage a prop takes before it falls.
pub(crate) fn prop_toughness(prop: StandingProp) -> f32 {
    let volume = prop.scale * prop.scale * prop.scale;
    match prop.kind {
        PropKind::Tree => 18.0 * volume,
        PropKind::Rock => 60.0 * volume,
        PropKind::Rail => 30.0,
    }
}

pub(crate) fn expire_debris(
    time: Res<Time>,
    mut commands: Commands,
    mut debris: Query<(Entity, &mut Debris)>,
    children: Query<&Children>,
    mut meshes: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, mut debris) in &mut debris {
        debris.remaining -= time.delta_secs();
        if debris.remaining <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if debris.remaining > DEBRIS_FADE {
            continue;
        }
        if debris.fading.is_empty() {
            // Give every mesh under the prop its own blended material.
            for part in std::iter::once(entity).chain(children.iter_descendants(entity)) {
                let Ok(mut material) = meshes.get_mut(part) else {
                    continue;
                };
                let Some(mut copy) = materials.get(&material.0).cloned() else {
                    continue;
                };
                copy.alpha_mode = AlphaMode::Blend;
                let handle = materials.add(copy);
                material.0 = handle.clone();
                debris.fading.push(handle);
            }
        }
        let alpha = debris.remaining / DEBRIS_FADE;
        for handle in &debris.fading {
            if let Some(mut material) = materials.get_mut(handle) {
                material.base_color.set_alpha(alpha);
            }
        }
    }
}
