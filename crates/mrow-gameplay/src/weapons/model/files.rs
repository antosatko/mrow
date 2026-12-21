//! Turret models from `weapons/<kind>.glb`: one mesh per moving part, in the
//! order `tools/blender_guns.py` writes them.

use bevy::{gltf::GltfAssetLabel, prelude::*};

use super::{Glow, GlowPart, PumpPart, RecoilPart, gun_pivot, kinds::Kit};
use crate::{assets::asset_exists, weapons::TurretKind};

/// How one mesh of a file is hung on the turret.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// Turns with the turret but does not pitch.
    Base,
    /// Pitches with the gun.
    Gun,
    /// Kicks back by this many metres when the gun fires.
    Recoil(f32),
    /// Racks back by this many metres after each shot.
    Pump(f32),
    /// Barrels that recoil, and glow with heat.
    HotBarrel(f32),
    /// Charging parts on the base and on the gun.
    ChargedBase,
    ChargedGun,
}

/// The meshes of a kind's file, in order.
fn parts(kind: TurretKind) -> &'static [Part] {
    match kind {
        TurretKind::MachineGun => &[
            Part::Base,
            Part::Gun,
            Part::Recoil(0.05),
            Part::HotBarrel(0.05),
        ],
        TurretKind::Cannon => &[Part::Base, Part::Gun, Part::Recoil(0.3)],
        TurretKind::Scattergun => &[Part::Base, Part::Gun, Part::Pump(0.14)],
        TurretKind::Railgun => &[Part::Base, Part::Gun, Part::ChargedBase, Part::ChargedGun],
        TurretKind::Mortar => &[Part::Base, Part::Gun, Part::Recoil(0.1)],
    }
}

/// The turret's own material for its glowing parts, if the kind has any.
fn glow(kind: TurretKind) -> Option<(Glow, StandardMaterial)> {
    match kind {
        TurretKind::MachineGun => Some((
            Glow::Heat,
            StandardMaterial {
                base_color: Color::srgb(0.16, 0.16, 0.17),
                metallic: 0.8,
                perceptual_roughness: 0.35,
                ..default()
            },
        )),
        TurretKind::Railgun => Some((
            Glow::Charge,
            StandardMaterial {
                base_color: Color::srgb(0.2, 0.45, 0.6),
                emissive: LinearRgba::rgb(0.1, 0.3, 0.45),
                metallic: 0.8,
                perceptual_roughness: 0.3,
                ..default()
            },
        )),
        TurretKind::Cannon | TurretKind::Scattergun | TurretKind::Mortar => None,
    }
}

/// Builds `kind`'s model on `turret` from its file. Returns false, spawning
/// nothing, when there is no file.
pub(super) fn spawn(
    commands: &mut Commands,
    kit: &mut Kit,
    server: &AssetServer,
    turret: Entity,
    kind: TurretKind,
) -> bool {
    let path = format!("weapons/{}.glb", kind.key());
    if !asset_exists(&path) {
        return false;
    }
    // The loader keeps each glTF material as a `StandardMaterial` under the
    // material's label plus `/std`.
    let paint_label = GltfAssetLabel::Material {
        index: 0,
        is_scale_inverted: false,
    };
    let paint: Handle<StandardMaterial> = server.load(format!("{path}#{paint_label}/std"));
    let glowing = glow(kind).map(|(glow, material)| (glow, kit.materials.add(material)));
    let gun = gun_pivot(commands, turret, kind);
    if let Some((glow, material)) = &glowing {
        commands.spawn((
            GlowPart {
                turret,
                glow: *glow,
                material: material.clone(),
                level: 0.0,
            },
            ChildOf(gun),
        ));
    }
    let glowing = glowing.map_or_else(|| paint.clone(), |(_, material)| material);
    for (mesh, part) in parts(kind).iter().enumerate() {
        let mesh: Handle<Mesh> =
            server.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone()));
        let (parent, material) = match part {
            Part::Base => (turret, &paint),
            Part::ChargedBase => (turret, &glowing),
            Part::Gun | Part::Recoil(_) | Part::Pump(_) => (gun, &paint),
            Part::HotBarrel(_) | Part::ChargedGun => (gun, &glowing),
        };
        let mut entity = commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            ChildOf(parent),
        ));
        let rest = Vec3::ZERO;
        match *part {
            Part::Recoil(travel) | Part::HotBarrel(travel) => {
                entity.insert(RecoilPart {
                    turret,
                    rest,
                    travel,
                });
            }
            Part::Pump(travel) => {
                entity.insert(PumpPart {
                    turret,
                    rest,
                    travel,
                });
            }
            Part::Base | Part::Gun | Part::ChargedBase | Part::ChargedGun => {}
        }
    }
    true
}
