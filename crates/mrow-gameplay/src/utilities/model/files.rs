//! Utility models from `utilities/<key>.glb`: one mesh per moving or glowing
//! part, in the order `tools/blender_gadgets.py` writes them, and where each
//! goes on the car.

use std::f32::consts::PI;

use bevy::{gltf::GltfAssetLabel, prelude::*};

use super::{Builder, Motion, glow};
use crate::{assets::asset_exists, parts::Mounts, utilities::Utility};

/// How a mesh is painted.
#[derive(Clone, Copy, Debug)]
enum Finish {
    /// With the file's own material.
    Baked,
    Glow(f32, f32, f32),
}
use Finish::{Baked, Glow};

/// One mesh of a file, everywhere it stands.
struct Part {
    finish: Finish,
    motion: Option<Motion>,
    at: Vec<Transform>,
}

fn part(finish: Finish, at: impl IntoIterator<Item = Transform>) -> Part {
    Part {
        finish,
        motion: None,
        at: at.into_iter().collect(),
    }
}

fn moving(finish: Finish, motion: Motion, at: Transform) -> Part {
    Part {
        motion: Some(motion),
        ..part(finish, [at])
    }
}

/// On the car's right side and, turned about, on its left.
fn both(x: f32, y: f32, z: f32) -> [Transform; 2] {
    [
        Transform::from_xyz(x, y, z),
        Transform::from_xyz(-x, y, z).with_rotation(Quat::from_rotation_y(PI)),
    ]
}

/// The meshes of a utility's file, in order. The float ring, the suction
/// skirt and the ram plate are made for the hatchback's body and stretched
/// to others.
fn parts(utility: Utility, fit: Mounts) -> Vec<Part> {
    let Mounts {
        half,
        gun: roof,
        hood,
        back: tail,
        front,
    } = fit;
    let rear = half.z.max(tail.z);
    let hood = |x: f32, y: f32| Transform::from_translation(hood + Vec3::new(x, y, 0.0));
    let tail = |x: f32, y: f32, z: f32| Transform::from_translation(tail + Vec3::new(x, y, z));
    let at = Transform::from_xyz;
    match utility {
        Utility::FloatRing => {
            let stretch = Vec3::new((half.x + 0.2) / 1.05, 1.0, (front.max(rear) + 0.2) / 2.1);
            vec![part(Baked, [at(0.0, -0.1, 0.0).with_scale(stretch)])]
        }
        Utility::Suction => {
            let stretch = Vec3::new(half.x / 0.85, 1.0, half.z / 1.9);
            // Its fans draw air in at the flanks, leaving the hood free.
            let ducts = both(half.x, -0.2, 0.05).map(|flank| {
                flank
                    * Transform::from_rotation(Quat::from_rotation_z(-PI / 2.0))
                        .with_scale(Vec3::splat(0.5))
            });
            vec![
                part(Baked, [at(0.0, -half.y, 0.0).with_scale(stretch)]),
                part(Baked, ducts),
                Part {
                    motion: Some(Motion::Spin),
                    ..part(Baked, ducts)
                },
            ]
        }
        Utility::Shield => {
            let sides = both(half.x, 0.02, half.z * -0.5);
            vec![part(Baked, sides), part(Glow(0.25, 0.65, 1.0), sides)]
        }
        Utility::Battery => {
            let sides = both(half.x, -0.1, 0.0);
            vec![part(Baked, sides), part(Glow(0.35, 1.0, 0.35), sides)]
        }
        Utility::Gyro => vec![
            part(Baked, [hood(0.0, 0.0)]),
            moving(Baked, Motion::Spin, hood(0.0, 0.36)),
        ],
        Utility::PointDefense => {
            let x = half.x * 0.45;
            vec![
                part(Baked, [hood(x, 0.0)]),
                moving(Baked, Motion::Spin, hood(x, 0.1)),
                moving(Glow(1.0, 0.2, 0.15), Motion::WhileOn, hood(x, 0.5)),
            ]
        }
        Utility::Springs => {
            let corners = [-0.36, 0.36].map(|z| both(half.x + 0.11, -0.12, z * half.z));
            vec![part(Baked, corners.into_iter().flatten())]
        }
        Utility::RamPlate => {
            let stretch = Vec3::new(half.x / 0.85, 1.0, 1.0);
            vec![part(Baked, [at(0.0, -0.1, -front).with_scale(stretch)])]
        }
        Utility::Pulse => {
            let coils = [-0.5, 0.5].map(|x| hood(x * half.x, 0.0));
            vec![part(Baked, coils), part(Glow(0.8, 0.35, 1.0), coils)]
        }
        Utility::LuckyCat => vec![
            part(Baked, [hood(0.0, 0.0)]),
            moving(Baked, Motion::Wave, hood(0.175, 0.33)),
        ],
        Utility::Transmitter => {
            let place = [hood(0.0, 0.0)];
            vec![part(Baked, place), part(Glow(1.0, 0.25, 0.1), place)]
        }
        Utility::DrownedLamp => {
            let place = [hood(0.0, 0.0)];
            vec![part(Baked, place), part(Glow(0.3, 1.0, 0.6), place)]
        }
        Utility::Winch => vec![part(Baked, [hood(0.0, 0.0)])],
        Utility::Propeller => vec![
            part(Baked, [at(0.0, -0.15, rear)]),
            moving(Baked, Motion::Propeller, at(0.0, -0.15, rear + 0.36)),
        ],
        Utility::RocketBoost => vec![part(Baked, [-0.26, 0.26].map(|x| tail(x, 0.08, 0.05)))],
        Utility::RocketBurst => vec![part(
            Baked,
            [-1.5, -0.5, 0.5, 1.5].map(|x| tail(x * 0.27, 0.08, 0.08)),
        )],
        Utility::Mines => {
            let place = [tail(0.0, -0.1, 0.0)];
            vec![part(Baked, place), part(Glow(0.9, 0.3, 0.1), place)]
        }
        Utility::RepairKit => {
            let place = [tail(0.0, 0.0, 0.0)];
            vec![part(Baked, place), part(Glow(0.45, 0.75, 1.0), place)]
        }
        Utility::Glider => {
            // Each wing's root stands on struts at the roof's edge.
            let wing = |x: f32| at(x, roof.y + 0.6, 0.2);
            vec![
                part(Baked, [tail(0.0, -0.1, 0.0)]),
                moving(Baked, Motion::WhileOn, wing(-0.5)),
                moving(Baked, Motion::WhileOn, wing(0.5)),
            ]
        }
    }
}

/// Builds `utility`'s model from its file. Returns false, spawning nothing,
/// when there is no file.
pub(super) fn spawn(b: &mut Builder, server: &AssetServer, utility: Utility, fit: Mounts) -> bool {
    let path = format!("utilities/{}.glb", utility.key());
    if !asset_exists(&path) {
        return false;
    }
    // The loader keeps each glTF material as a `StandardMaterial` under the
    // material's label plus `/std`.
    let label = GltfAssetLabel::Material {
        index: 0,
        is_scale_inverted: false,
    };
    let baked: Handle<StandardMaterial> = server.load(format!("{path}#{label}/std"));
    for (mesh, part) in parts(utility, fit).into_iter().enumerate() {
        let mesh: Handle<Mesh> =
            server.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.clone()));
        let material = match part.finish {
            Baked => baked.clone(),
            Glow(red, green, blue) => b.materials.add(glow(red, green, blue)),
        };
        for at in part.at {
            let entity = b
                .commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    at,
                    ChildOf(b.root),
                ))
                .id();
            if let Some(motion) = part.motion {
                b.moving(entity, motion);
            }
        }
    }
    match utility {
        Utility::Shield => b.bubble(fit.half),
        // A bell ends its rocket's half length and 0.17 m behind its middle.
        Utility::RocketBoost => {
            for x in [-0.26, 0.26] {
                b.flame(fit.back + Vec3::new(x, 0.08, 0.77), 0.2);
            }
        }
        Utility::RocketBurst => {
            for x in [-1.5, -0.5, 0.5, 1.5] {
                b.flame(fit.back + Vec3::new(x * 0.27, 0.08, 0.55), 0.11);
            }
        }
        _ => {}
    }
    true
}
