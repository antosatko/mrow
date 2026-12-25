//! The ghost's hook turrets: a few around its wreck, each dark under a bush
//! or reeds until it fires, and each easily shot. How they stand, turn and
//! break; their cables are in `swamp/cables.rs`.

use std::f32::consts::TAU;

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*};
use mrow_core::state::AppState;

use super::{Act, Event, Staged, cables::Cable};
use crate::{
    assets::{model_mesh, model_paint},
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage, Truce},
    car::Car,
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::{SplitMix, TerrainHeight},
};

const MODEL: &str = "weapons/hook-turret.glb";
const HOOK: &str = "weapons/grapnel.glb";
const BUSH: &str = "props/hook-cover.glb";
const REEDS: &str = "props/hook-cover-1.glb";
/// How many there are, and how far from the wreck they stand, in metres.
const COUNT: usize = 4;
const RING: (f32, f32) = (13.5, 18.0);
/// Deepest water one stands in, and tries to find each a place.
const WADES: f32 = 0.35;
const TRIES: usize = 14;
const HEALTH: f32 = 90.0;
/// Height of the axis it turns and tilts about; how far it tilts, and how
/// fast it moves, in radians and per second.
pub(super) const AXIS: f32 = 0.7;
const TILT: f32 = 0.65;
const TRAVERSE: f32 = 6.0;
/// Seconds between one firing and the next, and the first.
const APART: f32 = 0.28;

#[derive(Component)]
pub(crate) struct HookTurret {
    pub(super) cable: Cable,
    /// Seconds into the hooking until it fires.
    pub(super) delay: f32,
    mount: Entity,
    gun: Entity,
    /// The cable on the drum, whose glow would give it away.
    drum: Entity,
    /// The hook in the gun.
    pub(super) loaded: Entity,
    turn: f32,
    tilt: f32,
}

impl HookTurret {
    /// Where the cable leaves the gun of one that stands at `foot`.
    pub(super) fn mouth(&self, foot: Vec3) -> Vec3 {
        let aim = Quat::from_rotation_y(self.turn) * Quat::from_rotation_x(self.tilt);
        foot + Vec3::Y * AXIS + aim * Vec3::new(0.0, 0.066, -0.45)
    }
}

/// Hides them around `spot`.
pub(super) fn lay(
    commands: &mut Commands,
    server: &AssetServer,
    height: &TerrainHeight,
    spot: Vec3,
) {
    let mut rng = SplitMix::new(0x700C, spot.xz().as_ivec2());
    let first = rng.unit() * TAU;
    for index in 0..COUNT {
        let mut place = |_| {
            let turn = first + (index as f32 + 0.5 * (rng.unit() - 0.5)) / COUNT as f32 * TAU;
            let out = RING.0 + (RING.1 - RING.0) * rng.unit();
            let at = spot.xz() + Vec2::from_angle(turn) * out;
            let ground = height.height(at.x, at.y);
            (at.extend(ground).xzy(), height.water_surface(at) - ground)
        };
        let places: Vec<(Vec3, f32)> = (0..TRIES).map(&mut place).collect();
        // Any that fits, or else the driest.
        let found = (places.iter()).find(|(at, deep)| {
            *deep < WADES && !height.on_road(at.xz()) && !height.on_site(at.xz(), 2.0)
        });
        let driest = places.iter().min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((at, deep)) = found.or(driest).copied() else {
            continue;
        };
        let at = at + Vec3::Y * (deep - WADES).max(0.0);
        spawn(commands, server, (at, deep > 0.05), spot, index);
    }
}

fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    (at, wet): (Vec3, bool),
    spot: Vec3,
    index: usize,
) {
    let paint = model_paint(server, MODEL, 0);
    let part = |mesh: usize| {
        (
            Mesh3d(model_mesh(server, MODEL, mesh)),
            MeshMaterial3d(paint.clone()),
        )
    };
    let body = commands
        .spawn((
            Name::new("Hook turret"),
            Staged,
            Transform::from_translation(at),
            Visibility::default(),
            RigidBody::Static,
            Collider::compound(vec![(
                Vec3::Y * 0.5,
                Quat::IDENTITY,
                Collider::cuboid(1.0, 1.0, 1.0),
            )]),
            CollisionLayers::new(GameLayer::Prop, [GameLayer::Car, GameLayer::Debris]),
            Plated { health: HEALTH },
            Truce,
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    commands.spawn((part(0), Transform::default(), ChildOf(body)));
    let axis = Transform::from_xyz(0.0, AXIS, 0.0);
    let mount = commands.spawn((part(1), axis, ChildOf(body))).id();
    let gun = (commands.spawn((part(2), Transform::default(), ChildOf(mount)))).id();
    let drum = commands
        .spawn((
            Mesh3d(model_mesh(server, MODEL, 3)),
            MeshMaterial3d(model_paint(server, MODEL, 1)),
            Transform::default(),
            Visibility::Hidden,
            ChildOf(gun),
        ))
        .id();
    let loaded = commands
        .spawn((
            Mesh3d(model_mesh(server, HOOK, 0)),
            MeshMaterial3d(model_paint(server, HOOK, 0)),
            Transform::from_xyz(0.0, 0.062, -0.10),
            ChildOf(gun),
        ))
        .id();
    // The bush is thin towards its -Z, where the gun looks out at the wreck.
    let way = spot - at;
    let turn = (-way.x).atan2(-way.z);
    let cover = commands
        .spawn((
            Transform::from_rotation(Quat::from_rotation_y(turn)),
            Visibility::default(),
            ChildOf(body),
        ))
        .id();
    let (path, layers) = if wet { (REEDS, 1) } else { (BUSH, 2) };
    for primitive in 0..layers {
        let mesh = GltfAssetLabel::Primitive { mesh: 0, primitive };
        commands.spawn((
            Mesh3d(server.load(mesh.from_asset(path))),
            MeshMaterial3d(model_paint(server, path, primitive)),
            Transform::default(),
            ChildOf(cover),
        ));
    }
    commands.entity(body).insert(HookTurret {
        cable: Cable::Loaded,
        delay: APART * index as f32,
        mount,
        gun,
        drum,
        loaded,
        turn,
        tilt: 0.0,
    });
}

/// Turns those that are awake toward the car, or along their cable.
pub(super) fn aim(
    time: Res<Time>,
    event: Res<Event>,
    cars: Query<&Transform, With<Car>>,
    mut turrets: Query<(&mut HookTurret, &Transform), Without<Car>>,
    mut parts: Query<
        (&mut Transform, &mut Visibility),
        (Without<HookTurret>, Without<Car>, With<Mesh3d>),
    >,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let awake = matches!(event.act, Act::Hooked | Act::Talking | Act::Fighting { .. });
    for (mut turret, place) in &mut turrets {
        let shows = !matches!(turret.cable, Cable::Loaded | Cable::Spent);
        if !awake && !shows {
            continue;
        }
        let way = car.translation - (place.translation + Vec3::Y * AXIS);
        let turn = crate::hunters::short((-way.x).atan2(-way.z) - turret.turn);
        let tilt = way.y.atan2(way.xz().length()).clamp(-TILT, TILT) - turret.tilt;
        let step = TRAVERSE * time.delta_secs();
        turret.turn += turn.clamp(-step, step);
        turret.tilt += tilt.clamp(-step, step);
        for (part, rotation) in [
            (turret.mount, Quat::from_rotation_y(turret.turn)),
            (turret.gun, Quat::from_rotation_x(turret.tilt)),
        ] {
            if let Ok((mut place, _)) = parts.get_mut(part) {
                place.rotation = rotation;
            }
        }
        let shown = |on: bool| {
            if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        };
        if let Ok((_, mut drum)) = parts.get_mut(turret.drum) {
            drum.set_if_neq(shown(shows));
        }
        if let Ok((_, mut hook)) = parts.get_mut(turret.loaded) {
            hook.set_if_neq(shown(matches!(turret.cable, Cable::Loaded | Cable::Spent)));
        }
    }
}

/// Breaks those that have been shot enough, which frees their cable.
pub(super) fn hurt(
    mut commands: Commands,
    mut damage: MessageReader<PlatedDamage>,
    mut turrets: Query<(&mut Plated, &Transform), With<HookTurret>>,
) {
    for hit in damage.read() {
        let Ok((mut hull, place)) = turrets.get_mut(hit.body) else {
            continue;
        };
        if hull.health <= 0.0 {
            continue;
        }
        hull.health -= hit.amount;
        let at = place.translation + Vec3::Y * AXIS;
        commands.write_message(SoundCue::at(Sfx::HitMetal, at).gain(0.6));
        if hull.health <= 0.0 {
            commands.write_message(SoundCue::at(Sfx::ClockBreak, at));
            commands.write_message(SoundCue::flat(Sfx::Kill));
            commands.burst(move |p| particles::explosion(p, at, Vec3::Y, 1.6));
            commands.entity(hit.body).try_despawn();
        }
    }
}
