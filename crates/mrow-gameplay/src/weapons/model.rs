//! Turret models, one look per kind, from `weapons/<kind>.glb` or else from
//! primitives: a twin machine
//! gun on a ring mount, a small tank turret, a pump shotgun on a post, a
//! railgun of two rails wrapped in coils, and a mortar tube on a baseplate.
//! Moving parts (recoiling barrels, the pump, glowing barrels and coils)
//! follow the turret's state.

mod files;
mod kinds;

use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};

use super::{
    EnemyArmament, Loadout, MountedTurret, Turret, TurretGun, TurretKind, firing, hostile,
};
use crate::{
    car::{Car, CarMake},
    vehicle::VehicleBuild,
};
use kinds::{Kit, cannon, machine_gun, mortar, railgun, scattergun};
use mrow_core::state::AppState;

/// Seconds before a gun just put on the car can fire.
const SWAP: f32 = 0.9;

/// A part that slides back along +Z when the gun fires.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct RecoilPart {
    turret: Entity,
    rest: Vec3,
    travel: f32,
}

/// The shotgun's forend, which racks back and forward after each shot.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct PumpPart {
    turret: Entity,
    rest: Vec3,
    travel: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glow {
    /// Machine gun barrels glowing with heat.
    Heat,
    /// Railgun coils glowing with charge.
    Charge,
}

/// A turret's own material that glows with its state.
#[derive(Component, Clone, Debug)]
pub(super) struct GlowPart {
    turret: Entity,
    glow: Glow,
    material: Handle<StandardMaterial>,
    /// Last level written, so the material changes only when it must.
    level: f32,
}

/// A light at the turret's muzzle that flashes when it fires (and for the
/// railgun, glows as it charges).
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct MuzzleLight {
    turret: Entity,
    /// Intensity at a full flash, in lumens.
    peak: f32,
}

/// Muzzle light colour and peak intensity for each kind.
fn muzzle_light(kind: TurretKind) -> (Color, f32) {
    match kind {
        TurretKind::MachineGun => (Color::srgb(1.0, 0.75, 0.4), 4.0e6),
        TurretKind::Cannon => (Color::srgb(1.0, 0.65, 0.3), 3.0e7),
        TurretKind::Scattergun => (Color::srgb(1.0, 0.7, 0.35), 1.2e7),
        TurretKind::Railgun => (Color::srgb(0.45, 0.8, 1.0), 2.5e7),
        TurretKind::Mortar => (Color::srgb(1.0, 0.7, 0.4), 1.0e7),
    }
}

/// Where a kind's gun pitches, in the turret's frame, and its muzzles, in the
/// gun's. The model files are built to these (`tools/blender_guns.py`).
fn gun_frame(kind: TurretKind) -> (Vec3, Vec<Vec3>) {
    match kind {
        TurretKind::MachineGun => (
            Vec3::new(0.0, 0.32, 0.0),
            vec![Vec3::new(-0.13, 0.03, -1.25), Vec3::new(0.13, 0.03, -1.25)],
        ),
        TurretKind::Cannon => (
            Vec3::new(0.0, 0.22, -0.35),
            vec![Vec3::new(0.0, 0.0, -1.95)],
        ),
        TurretKind::Scattergun => (Vec3::new(0.0, 0.32, 0.0), vec![Vec3::new(0.0, 0.05, -0.98)]),
        TurretKind::Railgun => (Vec3::new(0.0, 0.3, -0.05), vec![Vec3::new(0.0, 0.0, -1.9)]),
        TurretKind::Mortar => (Vec3::new(0.0, 0.14, 0.15), vec![Vec3::new(0.0, 0.0, -0.98)]),
    }
}

/// Spawns the pitching part of a turret, which the gun's meshes hang on.
fn gun_pivot(commands: &mut Commands, turret: Entity, kind: TurretKind) -> Entity {
    let (pivot, muzzles) = gun_frame(kind);
    commands
        .spawn((
            TurretGun { muzzles },
            Transform::from_translation(pivot),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id()
}

/// The look of the machine gun beside a cannon, on its pitching part.
#[derive(Component)]
pub(super) struct CoaxLook;

/// Puts it on the player's cannon while the upgrade is fitted.
pub(super) fn mount_coax(
    turrets: Query<(&Turret, &Children)>,
    guns: Query<(Entity, Option<&Children>), With<TurretGun>>,
    looks: Query<Entity, With<CoaxLook>>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    for (turret, children) in &turrets {
        let Some((gun, parts)) = children.iter().find_map(|child| guns.get(child).ok()) else {
            continue;
        };
        let look = parts.and_then(|parts| parts.iter().find_map(|part| looks.get(part).ok()));
        match look {
            Some(look) if turret.coax.is_none() => commands.entity(look).despawn(),
            None if turret.coax.is_some() => {
                let scene = GltfAssetLabel::Scene(0).from_asset("weapons/coax.glb");
                commands.spawn((
                    Name::new("Coaxial machine gun"),
                    CoaxLook,
                    WorldAssetRoot(server.load(scene)),
                    Transform::default(),
                    ChildOf(gun),
                ));
            }
            _ => {}
        }
    }
}

/// The ring where the mortar's shell will land, placed by
/// `mortar::place_mortar_marker`.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct MortarMarker;

/// Builds the player's gun on a newly spawned car, and again when another
/// gun replaces it.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_turrets(
    mut commands: Commands,
    cars: Query<Entity, With<Car>>,
    mut turrets: Query<(Entity, &Turret, &mut Transform)>,
    markers: Query<Entity, With<MortarMarker>>,
    loadout: Res<Loadout>,
    build: Res<VehicleBuild>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let mounted = &loadout.gun;
    let place = build.mounts().gun;
    let current = turrets.iter_mut().find(|(_, turret, _)| !turret.hostile);
    let mut turret = Turret::new(mounted);
    if let Some((old, fitted, mut at)) = current {
        if fitted.kind == mounted.kind {
            // Another cabin may carry it higher.
            if at.translation != place {
                at.translation = place;
            }
            return;
        }
        commands.entity(old).despawn();
        turret.cooldown = SWAP;
    }
    for marker in &markers {
        commands.entity(marker).despawn();
    }
    let mut kit = Kit {
        meshes: &mut meshes,
        materials: &mut materials,
    };
    build_turret(
        &mut commands,
        &mut kit,
        &server,
        car,
        place,
        mounted,
        turret,
    );
    if mounted.kind == TurretKind::Mortar {
        let red = kit.materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.25, 0.15),
            emissive: LinearRgba::rgb(3.0, 0.6, 0.3),
            unlit: true,
            ..default()
        });
        commands.spawn((
            Name::new("Mortar marker"),
            MortarMarker,
            Mesh3d(kit.meshes.add(Torus::new(1.3, 1.5))),
            MeshMaterial3d(red),
            Transform::default(),
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

/// Builds the hostile turret on each newly armed enemy car, on its roof.
pub(super) fn spawn_enemy_turrets(
    mut commands: Commands,
    cars: Query<(Entity, &EnemyArmament, &CarMake), Added<EnemyArmament>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    if cars.is_empty() {
        return;
    }
    let mut kit = Kit {
        meshes: &mut meshes,
        materials: &mut materials,
    };
    for (car, EnemyArmament(mounted), make) in &cars {
        let mount = make.model.mounts().gun;
        let turret = hostile::turret(mounted);
        build_turret(
            &mut commands,
            &mut kit,
            &server,
            car,
            mount,
            mounted,
            turret,
        );
    }
}

/// Spawns `turret` and its model on `car` at `position`.
fn build_turret(
    commands: &mut Commands,
    kit: &mut Kit,
    server: &AssetServer,
    car: Entity,
    position: Vec3,
    mounted: &MountedTurret,
    turret: Turret,
) {
    let name = if turret.hostile {
        "Enemy turret"
    } else {
        "Gun"
    };
    let turret = commands
        .spawn((
            Name::new(name),
            turret,
            Transform::from_translation(position),
            Visibility::default(),
            ChildOf(car),
        ))
        .id();
    let (color, peak) = muzzle_light(mounted.kind);
    commands.spawn((
        MuzzleLight { turret, peak },
        PointLight {
            color,
            intensity: 0.0,
            range: 25.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 0.5, -1.4),
        ChildOf(turret),
    ));
    spawn_look(commands, kit, server, turret, mounted.kind);
}

/// Hangs `kind`'s meshes on `turret`, which may be only for show.
fn spawn_look(
    commands: &mut Commands,
    kit: &mut Kit,
    server: &AssetServer,
    turret: Entity,
    kind: TurretKind,
) {
    if files::spawn(commands, kit, server, turret, kind) {
        return;
    }
    match kind {
        TurretKind::MachineGun => machine_gun(commands, kit, turret),
        TurretKind::Cannon => cannon(commands, kit, turret),
        TurretKind::Scattergun => scattergun(commands, kit, turret),
        TurretKind::Railgun => railgun(commands, kit, turret),
        TurretKind::Mortar => mortar(commands, kit, turret),
    }
}

/// A gun that never fires, at `position` on `car`, for the car preview.
pub(crate) fn spawn_display_gun(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
    car: Entity,
    position: Vec3,
    kind: TurretKind,
) {
    let turret = commands
        .spawn((
            Transform::from_translation(position),
            Visibility::default(),
            ChildOf(car),
        ))
        .id();
    let mut kit = Kit { meshes, materials };
    spawn_look(commands, &mut kit, server, turret, kind);
}

/// Moves recoiling parts and the pump, and sets glowing materials.
pub(super) fn animate_parts(
    turrets: Query<&Turret>,
    mut recoils: Query<(&RecoilPart, &mut Transform), Without<PumpPart>>,
    mut pumps: Query<(&PumpPart, &mut Transform), Without<RecoilPart>>,
    mut glows: Query<&mut GlowPart>,
    mut lights: Query<(&MuzzleLight, &mut PointLight)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (light, mut point) in &mut lights {
        if let Ok(turret) = turrets.get(light.turret) {
            let state = firing::part_state(turret);
            let level = state.flash.max(state.charge * 0.3);
            let intensity = light.peak * level * level;
            if point.intensity != intensity {
                point.intensity = intensity;
            }
        }
    }
    for (part, mut transform) in &mut recoils {
        if let Ok(turret) = turrets.get(part.turret) {
            let recoil = firing::part_state(turret).recoil;
            let translation = part.rest + Vec3::Z * part.travel * recoil;
            if transform.translation != translation {
                transform.translation = translation;
            }
        }
    }
    for (part, mut transform) in &mut pumps {
        if let Ok(turret) = turrets.get(part.turret) {
            let pump = firing::part_state(turret).pump;
            let translation = part.rest + Vec3::Z * part.travel * pump;
            if transform.translation != translation {
                transform.translation = translation;
            }
        }
    }
    for mut part in &mut glows {
        let Ok(turret) = turrets.get(part.turret) else {
            continue;
        };
        let state = firing::part_state(turret);
        let level = match part.glow {
            // Barrels start to glow at a quarter heat.
            Glow::Heat => ((state.heat - 0.25) / 0.75).max(0.0).powf(1.5),
            Glow::Charge => state.charge,
        };
        if (level - part.level).abs() < 0.01 {
            continue;
        }
        part.level = level;
        if let Some(mut material) = materials.get_mut(&part.material) {
            material.emissive = match part.glow {
                Glow::Heat => LinearRgba::rgb(10.0, 2.2, 0.3) * level,
                Glow::Charge => {
                    LinearRgba::rgb(0.1, 0.3, 0.45) + LinearRgba::rgb(3.0, 12.0, 20.0) * level
                }
            };
        }
    }
}
