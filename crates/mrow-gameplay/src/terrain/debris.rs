//! Running over props: when the car touches a standing prop, it is knocked
//! along the car's path, and the car loses some speed. What is rooted falls
//! over about its base (`falling.rs`), what is loose turns into a dynamic
//! body and tumbles on the ground, and some things fly into pieces
//! (`breakables.rs`, `shatter.rs`). Railings break by their own rule (`railings.rs`), and
//! parked cars are real bodies (`parked.rs`).
//! Knocked props never touch the car again. Pieces fade out after a few
//! seconds; whole props stay lying (`wreckage.rs`).

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    PropKind,
    breakables::crumble,
    falling::Falling,
    fixtures::{DownedPole, Fixture},
    parked,
    shatter::shatter,
    wreckage::Wreckage,
};
use crate::{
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
pub(super) const DEBRIS_LIFETIME: f32 = 10.0;
const DEBRIS_FADE: f32 = 4.0;

/// Share of the speed a prop costs that is left with a ram plate.
const RAMMED: f32 = 0.3;

/// A prop still standing where it was placed.
#[derive(Component, Clone, Copy, Debug)]
pub struct StandingProp {
    pub kind: PropKind,
    pub scale: f32,
}

/// A knocked-over prop and how long it has left.
#[derive(Component, Debug)]
pub(crate) struct Debris {
    remaining: f32,
    /// Whether it comes to rest for good instead of fading out.
    stays: bool,
    /// The prop's own copies of its materials, made when fading starts so
    /// other props keep theirs.
    fading: Vec<Handle<StandardMaterial>>,
}

impl Debris {
    pub(super) fn lasting(seconds: f32) -> Self {
        Self {
            remaining: seconds,
            stays: false,
            fading: Vec::new(),
        }
    }

    /// One that is only drawn from when it would start to fade.
    pub(super) fn staying(seconds: f32) -> Self {
        Self {
            stays: true,
            ..Self::lasting(seconds)
        }
    }
}

/// Mass of a prop, and the share of the car's speed hitting it costs.
fn impact(prop: StandingProp) -> (f32, f32) {
    let volume = prop.scale * prop.scale * prop.scale;
    match prop.kind {
        PropKind::Tree => (220.0 * volume, 0.08 * volume),
        PropKind::Rock => (450.0 * volume, 0.18 * volume),
        PropKind::Rail => (70.0, 0.0),
        PropKind::Fence => (30.0, 0.012),
        PropKind::Bale => (180.0 * volume, 0.035),
        PropKind::Haystack => (200.0, 0.06),
        PropKind::Potatoes => (200.0, 0.05),
        PropKind::Table => (60.0, 0.025),
        PropKind::Reeds => (15.0, 0.006),
        PropKind::Bush => (40.0 * volume, 0.015 * volume),
        PropKind::Fixture(fixture) => fixture.impact(),
        // Those shatter.
        PropKind::Structure(_) => (1000.0, 0.0),
    }
}

pub(crate) fn knock_props(
    mut events: MessageReader<CollisionStart>,
    mut commands: Commands,
    mut cars: Query<(Entity, &mut LinearVelocity), With<Car>>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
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
        // Those collide for real.
        if sturdy(prop.kind)
            || matches!(
                prop.kind,
                PropKind::Rail | PropKind::Fixture(Fixture::ParkedCar)
            )
        {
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
        let lost = speed * slowdown.min(0.5);
        car_velocity.0 *= 1.0 - slowdown.min(0.5);
        // Saplings and all that people put up brush past; big trees and
        // rocks hurt.
        let hard = matches!(
            prop.kind,
            PropKind::Tree | PropKind::Rock | PropKind::Fixture(Fixture::MossRock | Fixture::Pole)
        );
        if hard {
            hits.write(CarHit::world((lost - 1.0).max(0.0)));
        }
        let jolt = if hard { 0.01 } else { 0.003 };
        shake.add((slowdown * 2.0 + speed * jolt).min(0.6));
    }
}

/// Whether it stands solid until something breaks it (`shatter.rs`).
pub(crate) fn sturdy(kind: PropKind) -> bool {
    kind.sturdiness().is_some()
}

/// A prop has just been knocked over or broken, by anyone.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Knocked {
    pub kind: PropKind,
    /// Where it stood.
    pub at: Vec3,
}

/// Knocks a standing prop at `velocity`: over about its base, away as loose
/// debris, or into pieces.
pub(crate) fn topple(
    commands: &mut Commands,
    root: Entity,
    collider: Entity,
    global: &GlobalTransform,
    prop: StandingProp,
    velocity: Vec3,
) {
    let stood = global.translation();
    commands.queue(move |world: &mut World| {
        world.resource_mut::<Wreckage>().note(prop.kind, stood);
    });
    commands.write_message(Knocked {
        kind: prop.kind,
        at: stood,
    });
    let (mass, _) = impact(prop);
    let full = 0.5 + 0.4 * prop.scale.min(1.2);
    let (sfx, gain) = match prop.kind {
        PropKind::Tree => (Sfx::HitWood, full),
        PropKind::Rock => (Sfx::HitRock, full),
        PropKind::Rail => (Sfx::HitMetal, full),
        PropKind::Fence | PropKind::Table => (Sfx::HitWood, 0.55),
        PropKind::Bale | PropKind::Haystack | PropKind::Potatoes => (Sfx::HitDirt, 0.8),
        PropKind::Reeds | PropKind::Bush => (Sfx::Foliage, 0.8),
        PropKind::Fixture(fixture) => fixture.sound(),
        PropKind::Structure(structure) => structure.sound(),
    };
    commands.write_message(SoundCue::at(sfx, global.translation()).gain(gain));
    if prop.kind == PropKind::Fixture(Fixture::ParkedCar) {
        commands.queue(move |world: &mut World| parked::shove(world, root, velocity));
        return;
    }
    if prop.kind.shatters() {
        commands.queue(move |world: &mut World| shatter(world, root, velocity));
        return;
    }
    if prop.kind.crumbles() {
        commands.queue(move |world: &mut World| crumble(world, root, velocity));
        return;
    }
    commands.queue(move |world: &mut World| super::imposters::drop_imposter(world, root));
    let place = global.compute_transform();
    if let Some(falling) = Falling::new(prop, &place, velocity) {
        // From here it is only drawn: `falling.rs` moves it.
        commands
            .entity(collider)
            .remove::<(Collider, Sensor, CollisionEventsEnabled, CollisionLayers)>();
        commands
            .entity(root)
            .remove::<(StandingProp, PropWear, ChildOf, Railing, Broken)>()
            .remove::<(RigidBody, Position, Rotation)>()
            .insert((
                place,
                falling,
                Debris::staying(DEBRIS_LIFETIME),
                DespawnOnExit::<AppState>(AppState::InGame),
            ));
        if prop.kind == PropKind::Fixture(Fixture::Pole) {
            commands
                .entity(root)
                .insert(DownedPole(place.translation.xz()));
        }
        return;
    }
    let direction = Vec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
    let speed = velocity.length() / 0.6;
    let tip_axis = Vec3::Y.cross(direction);
    let spin = match prop.kind {
        PropKind::Rock => 0.1 * speed.min(25.0),
        // Rolling along.
        _ => speed.min(25.0),
    };
    commands
        .entity(root)
        .remove::<(StandingProp, PropWear, ChildOf)>()
        .insert((
            place,
            RigidBody::Dynamic,
            Mass(mass),
            LinearVelocity(velocity),
            AngularVelocity(tip_axis * spin),
            Debris::staying(DEBRIS_LIFETIME),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    commands
        .entity(collider)
        .remove::<(Sensor, CollisionEventsEnabled)>()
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
        PropKind::Fence | PropKind::Table => 8.0,
        PropKind::Bale | PropKind::Haystack | PropKind::Potatoes => 14.0,
        PropKind::Reeds => 4.0,
        PropKind::Bush => 5.0 * volume,
        PropKind::Fixture(fixture) => fixture.toughness(),
        PropKind::Structure(structure) => structure.sturdiness().0,
    }
}

pub(crate) fn expire_debris(
    time: Res<Time>,
    mut commands: Commands,
    mut wreckage: ResMut<Wreckage>,
    mut debris: Query<(Entity, &mut Debris)>,
    children: Query<&Children>,
    mut meshes: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut let_go = Vec::new();
    for (entity, mut debris) in &mut debris {
        if debris.stays && debris.remaining <= DEBRIS_FADE {
            continue;
        }
        debris.remaining -= time.delta_secs();
        if debris.stays && debris.remaining <= DEBRIS_FADE {
            for part in std::iter::once(entity).chain(children.iter_descendants(entity)) {
                commands
                    .entity(part)
                    .remove::<(RigidBody, Collider, ColliderOf)>();
            }
            let_go.extend(wreckage.keep(entity));
            continue;
        }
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
        // In steps too small to see, since every change uploads the
        // material again.
        let alpha = (debris.remaining / DEBRIS_FADE * 64.0).ceil() / 64.0;
        for handle in &debris.fading {
            let shown = materials.get(handle).map(|m| m.base_color.alpha());
            if shown.is_some_and(|shown| shown != alpha)
                && let Some(mut material) = materials.get_mut(handle)
            {
                material.base_color.set_alpha(alpha);
            }
        }
    }
    for entity in let_go {
        if let Ok((_, mut debris)) = debris.get_mut(entity) {
            *debris = Debris::lasting(DEBRIS_FADE);
        }
    }
}
