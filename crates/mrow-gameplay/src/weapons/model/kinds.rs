//! The five turret models, each built from primitives under its turret
//! entity: the yawing base, a pitching `TurretGun`, and the moving and
//! glowing parts `model.rs` animates.

use bevy::prelude::*;

use super::{Glow, GlowPart, PumpPart, RecoilPart};
use crate::weapons::TurretGun;

pub(super) struct Kit<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<StandardMaterial>,
}

impl Kit<'_> {
    fn paint(&mut self, color: Color, metallic: f32, roughness: f32) -> Handle<StandardMaterial> {
        self.materials.add(StandardMaterial {
            base_color: color,
            metallic,
            perceptual_roughness: roughness,
            ..default()
        })
    }
}

fn part(
    commands: &mut Commands,
    parent: Entity,
    mesh: Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    transform: Transform,
) -> Entity {
    commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            transform,
            ChildOf(parent),
        ))
        .id()
}

/// An empty pivot under `parent`.
fn pivot(commands: &mut Commands, parent: Entity, transform: Transform) -> Entity {
    commands
        .spawn((transform, Visibility::default(), ChildOf(parent)))
        .id()
}

/// A cylinder lying along Z, centred at `z`.
fn along_z(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
}

/// Twin heavy machine guns on a ring mount: two receivers, long barrels in
/// cooling jackets, and an ammo can on each side.
pub(super) fn machine_gun(commands: &mut Commands, kit: &mut Kit, turret: Entity) {
    let dark = kit.paint(Color::srgb(0.1, 0.1, 0.11), 0.7, 0.45);
    let olive = kit.paint(Color::srgb(0.3, 0.33, 0.2), 0.2, 0.7);
    let ammo = kit.paint(Color::srgb(0.24, 0.3, 0.16), 0.1, 0.8);
    let hot = kit.paint(Color::srgb(0.16, 0.16, 0.17), 0.8, 0.35);
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.3, 0.06)),
        &dark,
        Transform::from_xyz(0.0, 0.03, 0.0),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.07, 0.22)),
        &olive,
        Transform::from_xyz(0.0, 0.15, 0.0),
    );
    let gun = commands
        .spawn((
            TurretGun {
                muzzles: vec![Vec3::new(-0.13, 0.03, -1.25), Vec3::new(0.13, 0.03, -1.25)],
            },
            Transform::from_xyz(0.0, 0.32, 0.0),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id();
    part(
        commands,
        gun,
        kit.meshes.add(Cuboid::new(0.5, 0.08, 0.3)),
        &olive,
        Transform::from_xyz(0.0, -0.06, 0.05),
    );
    let receiver = kit.meshes.add(Cuboid::new(0.12, 0.15, 0.55));
    let ammo_can = kit.meshes.add(Cuboid::new(0.11, 0.15, 0.24));
    let jacket = kit.meshes.add(Cylinder::new(0.036, 0.5));
    let barrel = kit.meshes.add(Cylinder::new(0.022, 0.55));
    let hider = kit.meshes.add(Cylinder::new(0.03, 0.07));
    let grip = kit.meshes.add(Cylinder::new(0.018, 0.12));
    let barrels = pivot(commands, gun, Transform::default());
    commands.entity(barrels).insert(RecoilPart {
        turret,
        rest: Vec3::ZERO,
        travel: 0.05,
    });
    for side in [-1.0_f32, 1.0] {
        let x = 0.13 * side;
        part(
            commands,
            gun,
            receiver.clone(),
            &dark,
            Transform::from_xyz(x, 0.03, 0.05),
        );
        part(
            commands,
            gun,
            ammo_can.clone(),
            &ammo,
            Transform::from_xyz(0.29 * side, 0.0, 0.05),
        );
        part(
            commands,
            gun,
            grip.clone(),
            &dark,
            Transform::from_xyz(x, -0.04, 0.38),
        );
        part(
            commands,
            barrels,
            jacket.clone(),
            &dark,
            along_z(x, 0.03, -0.45),
        );
        part(
            commands,
            barrels,
            barrel.clone(),
            &hot,
            along_z(x, 0.03, -0.95),
        );
        part(
            commands,
            barrels,
            hider.clone(),
            &dark,
            along_z(x, 0.03, -1.22),
        );
    }
    commands.spawn((
        GlowPart {
            turret,
            glow: Glow::Heat,
            material: hot,
            level: 0.0,
        },
        ChildOf(gun),
    ));
}

/// A small tank turret: a sloped armoured body with a cupola, a mantlet,
/// and a long gun with a bore evacuator and muzzle brake that recoils.
pub(super) fn cannon(commands: &mut Commands, kit: &mut Kit, turret: Entity) {
    let armour = kit.paint(Color::srgb(0.33, 0.37, 0.24), 0.25, 0.75);
    let dark = kit.paint(Color::srgb(0.12, 0.13, 0.12), 0.6, 0.5);
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.46, 0.06)),
        &dark,
        Transform::from_xyz(0.0, 0.03, 0.0),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cuboid::new(0.85, 0.28, 0.75)),
        &armour,
        Transform::from_xyz(0.0, 0.2, 0.08),
    );
    // Sloped glacis at the front and a bustle at the back.
    part(
        commands,
        turret,
        kit.meshes.add(Cuboid::new(0.85, 0.2, 0.32)),
        &armour,
        Transform::from_xyz(0.0, 0.19, -0.37).with_rotation(Quat::from_rotation_x(0.55)),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cuboid::new(0.7, 0.22, 0.25)),
        &armour,
        Transform::from_xyz(0.0, 0.2, 0.55),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.13, 0.12)),
        &armour,
        Transform::from_xyz(0.2, 0.4, 0.2),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.012, 0.5)),
        &dark,
        Transform::from_xyz(-0.3, 0.55, 0.4),
    );
    let gun = commands
        .spawn((
            TurretGun {
                muzzles: vec![Vec3::new(0.0, 0.0, -1.95)],
            },
            Transform::from_xyz(0.0, 0.22, -0.35),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id();
    part(
        commands,
        gun,
        kit.meshes.add(Cuboid::new(0.34, 0.22, 0.18)),
        &armour,
        Transform::from_xyz(0.0, 0.0, -0.08),
    );
    let barrel = pivot(commands, gun, Transform::default());
    commands.entity(barrel).insert(RecoilPart {
        turret,
        rest: Vec3::ZERO,
        travel: 0.3,
    });
    part(
        commands,
        barrel,
        kit.meshes.add(Cylinder::new(0.055, 1.7)),
        &dark,
        along_z(0.0, 0.0, -1.0),
    );
    part(
        commands,
        barrel,
        kit.meshes.add(Cylinder::new(0.085, 0.28)),
        &dark,
        along_z(0.0, 0.0, -1.1),
    );
    part(
        commands,
        barrel,
        kit.meshes.add(Cuboid::new(0.2, 0.11, 0.2)),
        &dark,
        Transform::from_xyz(0.0, 0.0, -1.85),
    );
}

/// A pump-action shotgun on a post: receiver, wooden stock, barrel over a
/// magazine tube, a forend that racks after each shot, and spare shells.
pub(super) fn scattergun(commands: &mut Commands, kit: &mut Kit, turret: Entity) {
    let dark = kit.paint(Color::srgb(0.11, 0.11, 0.12), 0.75, 0.4);
    let wood = kit.paint(Color::srgb(0.42, 0.24, 0.12), 0.0, 0.65);
    let red = kit.paint(Color::srgb(0.7, 0.1, 0.08), 0.0, 0.6);
    let brass = kit.paint(Color::srgb(0.85, 0.65, 0.25), 0.9, 0.3);
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.22, 0.06)),
        &dark,
        Transform::from_xyz(0.0, 0.03, 0.0),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.055, 0.24)),
        &dark,
        Transform::from_xyz(0.0, 0.16, 0.0),
    );
    let gun = commands
        .spawn((
            TurretGun {
                muzzles: vec![Vec3::new(0.0, 0.05, -0.98)],
            },
            Transform::from_xyz(0.0, 0.32, 0.0),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id();
    part(
        commands,
        gun,
        kit.meshes.add(Cuboid::new(0.13, 0.17, 0.42)),
        &dark,
        Transform::from_xyz(0.0, 0.01, 0.05),
    );
    part(
        commands,
        gun,
        kit.meshes.add(Cuboid::new(0.1, 0.15, 0.38)),
        &wood,
        Transform::from_xyz(0.0, -0.04, 0.42).with_rotation(Quat::from_rotation_x(-0.18)),
    );
    part(
        commands,
        gun,
        kit.meshes.add(Cylinder::new(0.042, 0.78)),
        &dark,
        along_z(0.0, 0.05, -0.57),
    );
    part(
        commands,
        gun,
        kit.meshes.add(Cylinder::new(0.032, 0.62)),
        &dark,
        along_z(0.0, -0.04, -0.49),
    );
    commands.spawn((
        Mesh3d(kit.meshes.add(Cylinder::new(0.055, 0.26))),
        MeshMaterial3d(wood),
        along_z(0.0, -0.04, -0.5),
        PumpPart {
            turret,
            rest: Vec3::new(0.0, -0.04, -0.5),
            travel: 0.16,
        },
        ChildOf(gun),
    ));
    let shell = kit.meshes.add(Cylinder::new(0.02, 0.07));
    let cap = kit.meshes.add(Cylinder::new(0.021, 0.015));
    for slot in 0..4 {
        let z = -0.08 + slot as f32 * 0.05;
        let upright = Transform::from_xyz(-0.075, 0.0, z)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
        part(commands, gun, shell.clone(), &red, upright);
        part(
            commands,
            gun,
            cap.clone(),
            &brass,
            upright.with_translation(Vec3::new(-0.11, 0.0, z)),
        );
    }
}

/// A railgun: a capacitor bank on the turntable, two long rails held by
/// coils that glow as it charges.
pub(super) fn railgun(commands: &mut Commands, kit: &mut Kit, turret: Entity) {
    let steel = kit.paint(Color::srgb(0.55, 0.58, 0.62), 0.9, 0.25);
    let dark = kit.paint(Color::srgb(0.13, 0.15, 0.19), 0.6, 0.45);
    let coil = kit.materials.add(StandardMaterial {
        base_color: Color::srgb(0.2, 0.45, 0.6),
        emissive: LinearRgba::rgb(0.1, 0.3, 0.45),
        metallic: 0.8,
        perceptual_roughness: 0.3,
        ..default()
    });
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.36, 0.07)),
        &dark,
        Transform::from_xyz(0.0, 0.035, 0.0),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cuboid::new(0.5, 0.2, 0.32)),
        &dark,
        Transform::from_xyz(0.0, 0.17, 0.3),
    );
    let capacitor = kit.meshes.add(Cylinder::new(0.06, 0.22));
    for x in [-0.15, 0.0, 0.15] {
        part(
            commands,
            turret,
            capacitor.clone(),
            &coil,
            Transform::from_xyz(x, 0.36, 0.3),
        );
    }
    let gun = commands
        .spawn((
            TurretGun {
                muzzles: vec![Vec3::new(0.0, 0.0, -1.9)],
            },
            Transform::from_xyz(0.0, 0.3, -0.05),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id();
    part(
        commands,
        gun,
        kit.meshes.add(Cuboid::new(0.3, 0.26, 0.4)),
        &dark,
        Transform::from_xyz(0.0, 0.0, 0.12),
    );
    let rail = kit.meshes.add(Cuboid::new(0.05, 0.16, 1.85));
    for side in [-1.0_f32, 1.0] {
        part(
            commands,
            gun,
            rail.clone(),
            &steel,
            Transform::from_xyz(0.075 * side, 0.0, -0.95),
        );
    }
    let ring = kit.meshes.add(Torus::new(0.13, 0.18));
    for index in 0..5 {
        part(
            commands,
            gun,
            ring.clone(),
            &coil,
            along_z(0.0, 0.0, -0.3 - index as f32 * 0.33),
        );
    }
    commands.spawn((
        GlowPart {
            turret,
            glow: Glow::Charge,
            material: coil,
            level: 0.0,
        },
        ChildOf(gun),
    ));
}

/// A mortar: a baseplate, a short wide tube with a muzzle ring that kicks
/// down when it fires, and a bipod under the tube.
pub(super) fn mortar(commands: &mut Commands, kit: &mut Kit, turret: Entity) {
    let olive = kit.paint(Color::srgb(0.26, 0.3, 0.2), 0.3, 0.7);
    let dark = kit.paint(Color::srgb(0.12, 0.12, 0.12), 0.6, 0.5);
    part(
        commands,
        turret,
        kit.meshes.add(Cylinder::new(0.34, 0.05)),
        &dark,
        Transform::from_xyz(0.0, 0.025, 0.0),
    );
    part(
        commands,
        turret,
        kit.meshes.add(Cuboid::new(0.5, 0.04, 0.5)),
        &olive,
        Transform::from_xyz(0.0, 0.07, 0.0),
    );
    let gun = commands
        .spawn((
            TurretGun {
                muzzles: vec![Vec3::new(0.0, 0.0, -0.98)],
            },
            Transform::from_xyz(0.0, 0.14, 0.15),
            Visibility::default(),
            ChildOf(turret),
        ))
        .id();
    let tube = pivot(commands, gun, Transform::default());
    commands.entity(tube).insert(RecoilPart {
        turret,
        rest: Vec3::ZERO,
        travel: 0.1,
    });
    part(
        commands,
        tube,
        kit.meshes.add(Cylinder::new(0.075, 0.95)),
        &olive,
        along_z(0.0, 0.0, -0.48),
    );
    part(
        commands,
        tube,
        kit.meshes.add(Cylinder::new(0.092, 0.06)),
        &dark,
        along_z(0.0, 0.0, -0.95),
    );
    part(
        commands,
        tube,
        kit.meshes.add(Sphere::new(0.09)),
        &dark,
        Transform::default(),
    );
    // Bipod legs from the middle of the tube down to the plate.
    let leg = kit.meshes.add(Cylinder::new(0.015, 0.5));
    for side in [-1.0_f32, 1.0] {
        part(
            commands,
            gun,
            leg.clone(),
            &dark,
            Transform::from_xyz(0.12 * side, -0.2, -0.5)
                .with_rotation(Quat::from_rotation_z(0.35 * side) * Quat::from_rotation_x(-0.3)),
        );
    }
}
