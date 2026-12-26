//! Utilities built from simple shapes, for those without a model file.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::{Builder, Motion, glow};
use crate::{parts::Mounts, utilities::Utility};

fn metal(shade: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(shade, shade, shade * 1.05),
        metallic: 0.8,
        perceptual_roughness: 0.4,
        ..default()
    }
}

fn plain(r: f32, g: f32, b: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: 0.6,
        ..default()
    }
}

/// The parts of `utility` on the body `fit`.
pub(super) fn spawn(b: &mut Builder, utility: Utility, fit: Mounts) {
    let Mounts {
        half,
        hood,
        back: tail,
        front,
        ..
    } = fit;
    let at = Transform::from_xyz;
    let lying = Quat::from_rotation_x(FRAC_PI_2);
    let nose = -front;
    match utility {
        Utility::FloatRing => {
            // A round tube stretched into the car's outline.
            let ring = Torus::new(0.84, 1.16);
            let reach = Vec3::new(half.x + 0.1, 1.5, half.z + 0.1);
            b.part(
                ring,
                plain(1.0, 0.35, 0.08),
                at(0.0, -0.1, 0.0).with_scale(reach),
            );
            for (x, z) in [(0.0_f32, -1.0_f32), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                let size = Vec3::new(0.34, 0.36, 0.34) + Vec3::new(z.abs(), 0.0, x.abs()) * 0.2;
                b.part(
                    Cuboid::from_size(size),
                    plain(0.95, 0.95, 0.92),
                    at(x * reach.x, -0.1, z * reach.z),
                );
            }
        }
        Utility::Suction => {
            b.part(
                Cuboid::new(half.x * 1.7, 0.1, half.z * 1.3),
                plain(0.06, 0.06, 0.07),
                at(0.0, -half.y - 0.03, 0.0),
            );
            for x in [-1.0, 1.0] {
                let fan = b.part(
                    Cylinder::new(0.2, 0.08),
                    metal(0.5),
                    at(x * half.x, -0.2, 0.05)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                );
                b.part_on(
                    fan,
                    Cuboid::new(0.35, 0.1, 0.04),
                    plain(0.1, 0.1, 0.1),
                    Transform::default(),
                );
                b.moving(fan, Motion::Spin);
            }
        }
        Utility::Shield => {
            for x in [-1.0, 1.0] {
                b.part(
                    Sphere::new(0.14),
                    glow(0.25, 0.65, 1.0),
                    at(x * (half.x + 0.02), 0.1, nose * 0.55),
                );
            }
            b.bubble(half);
        }
        Utility::Battery => {
            for x in [-1.0, 1.0] {
                let side = x * (half.x + 0.08);
                b.part(
                    Cuboid::new(0.2, 0.3, 1.1),
                    plain(0.12, 0.13, 0.15),
                    at(side, -0.05, 0.1),
                );
                for z in [-0.25, 0.1, 0.45] {
                    b.part(
                        Cuboid::new(0.22, 0.18, 0.1),
                        glow(0.35, 1.0, 0.35),
                        at(side, -0.05, z),
                    );
                }
            }
        }
        Utility::Gyro => {
            let centre = at(0.0, hood.y + 0.3, hood.z);
            b.part(
                Torus::new(0.27, 0.33),
                metal(0.75),
                centre.with_rotation(lying),
            );
            let wheel = b.pivot(centre, Motion::Spin);
            b.part_on(
                wheel,
                Torus::new(0.16, 0.24),
                plain(0.9, 0.7, 0.2),
                Transform::from_rotation(Quat::from_rotation_z(0.5)),
            );
        }
        Utility::PointDefense => {
            let base = at(half.x * 0.45, hood.y + 0.12, hood.z);
            b.part(Cylinder::new(0.17, 0.24), metal(0.45), base);
            let head = b.pivot(
                base.with_translation(base.translation + Vec3::Y * 0.24),
                Motion::Spin,
            );
            b.part_on(
                head,
                Cuboid::new(0.4, 0.22, 0.12),
                plain(0.75, 0.78, 0.7),
                Transform::default(),
            );
            let lamp = b.part(
                Sphere::new(0.07),
                glow(1.0, 0.2, 0.15),
                base.with_translation(base.translation + Vec3::Y * 0.42),
            );
            b.moving(lamp, Motion::WhileOn);
        }
        Utility::Springs => {
            for (x, z) in [(-1.0, -0.45), (1.0, -0.45), (-1.0, 0.45), (1.0, 0.45)] {
                for ring in 0..4 {
                    b.part(
                        Torus::new(0.07, 0.12),
                        plain(0.95, 0.75, 0.1),
                        at(x * (half.x + 0.08), -0.28 + ring as f32 * 0.11, z * half.z),
                    );
                }
            }
        }
        Utility::RamPlate => {
            for side in [-1.0, 1.0] {
                // Two plates meeting in a wedge.
                let turn = Quat::from_rotation_y(side * -0.45);
                b.part(
                    Cuboid::new(half.x * 1.2, 0.5, 0.1),
                    metal(0.35),
                    at(side * half.x * 0.52, -0.1, nose - 0.2).with_rotation(turn),
                );
            }
            b.part(
                Cuboid::new(0.14, 0.62, 0.2),
                plain(0.85, 0.6, 0.1),
                at(0.0, -0.1, nose - 0.48),
            );
        }
        Utility::Pulse => {
            for x in [-0.5, 0.5] {
                b.part(
                    Cylinder::new(0.12, 0.35),
                    metal(0.4),
                    at(x * half.x, hood.y + 0.15, hood.z),
                );
                b.part(
                    Sphere::new(0.15),
                    glow(0.8, 0.35, 1.0),
                    at(x * half.x, hood.y + 0.4, hood.z),
                );
            }
        }
        Utility::LuckyCat => {
            let white = || plain(0.97, 0.95, 0.9);
            let red = || plain(0.85, 0.1, 0.1);
            let seat = hood;
            let on =
                |x: f32, y: f32, z: f32| Transform::from_translation(seat + Vec3::new(x, y, z));
            b.part(
                Sphere::new(0.2),
                white(),
                on(0.0, 0.2, 0.0).with_scale(Vec3::new(1.0, 1.15, 0.9)),
            );
            b.part(Torus::new(0.12, 0.17), red(), on(0.0, 0.39, 0.0));
            b.part(Sphere::new(0.17), white(), on(0.0, 0.52, 0.0));
            b.part(
                Sphere::new(0.045),
                glow(1.0, 0.75, 0.2),
                on(0.0, 0.36, 0.16),
            );
            for x in [-1.0, 1.0] {
                b.part(Cone::new(0.06, 0.12), red(), on(x * 0.1, 0.7, 0.0));
                b.part(
                    Sphere::new(0.025),
                    plain(0.05, 0.05, 0.05),
                    on(x * 0.06, 0.55, 0.16),
                );
            }
            // The coin, and the paw that calls the money in.
            b.part(
                Cylinder::new(0.09, 0.03),
                glow(1.0, 0.7, 0.15),
                on(-0.06, 0.17, 0.2).with_rotation(lying),
            );
            let shoulder = b.pivot(on(0.19, 0.36, 0.0), Motion::Wave);
            b.part_on(
                shoulder,
                Capsule3d::new(0.055, 0.24),
                white(),
                Transform::from_xyz(0.0, 0.16, 0.0),
            );
        }
        Utility::Transmitter => {
            let on =
                |x: f32, y: f32, z: f32| Transform::from_translation(hood + Vec3::new(x, y, z));
            b.part(
                Cuboid::new(0.4, 0.3, 0.24),
                plain(0.33, 0.35, 0.22),
                on(0.0, 0.15, 0.0),
            );
            b.part(Cylinder::new(0.008, 1.0), metal(0.3), on(0.13, 0.8, 0.0));
            b.part(
                Sphere::new(0.03),
                glow(1.0, 0.25, 0.1),
                on(0.03, 0.33, 0.03),
            );
        }
        Utility::DrownedLamp => {
            let base = at(0.0, hood.y + 0.22, hood.z);
            b.part(Cylinder::new(0.2, 0.4), metal(0.4), base);
            b.part(
                Sphere::new(0.13),
                glow(0.3, 1.0, 0.6),
                at(0.0, hood.y + 0.22, hood.z - 0.14),
            );
        }
        Utility::Winch => {
            // A drum of glowing cable between two cheeks at the nose.
            let place = Vec3::new(0.0, -0.02, -half.z - 0.1);
            let lying = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            b.part(
                Cylinder::new(0.1, 0.44),
                glow(0.15, 0.7, 1.0),
                Transform::from_translation(place).with_rotation(lying),
            );
            for x in [-0.25, 0.25] {
                b.part(
                    Cylinder::new(0.16, 0.05),
                    metal(0.25),
                    Transform::from_translation(place + Vec3::X * x).with_rotation(lying),
                );
            }
            b.part(
                Cuboid::new(0.7, 0.07, 0.2),
                metal(0.18),
                Transform::from_translation(place + Vec3::new(0.0, -0.19, 0.03)),
            );
        }
        Utility::Propeller => {
            let hub = tail.with_z(half.z + 0.25).with_y(-0.15);
            b.part(
                Cuboid::new(0.24, 0.3, 0.3),
                plain(0.15, 0.25, 0.4),
                Transform::from_translation(hub - Vec3::Z * 0.1),
            );
            let blades = b.pivot(
                Transform::from_translation(hub + Vec3::Z * 0.15),
                Motion::Propeller,
            );
            for blade in 0..3 {
                let turn = Quat::from_rotation_z(blade as f32 * TAU / 3.0);
                let twist = Quat::from_rotation_y(0.5);
                b.part_on(
                    blades,
                    Cuboid::new(0.16, 0.42, 0.03),
                    plain(0.85, 0.65, 0.25),
                    Transform::from_translation(turn * Vec3::Y * 0.22).with_rotation(turn * twist),
                );
            }
        }
        Utility::RocketBoost | Utility::RocketBurst => {
            let burst = utility == Utility::RocketBurst;
            let (count, radius, length) = if burst { (4, 0.11, 0.6) } else { (2, 0.2, 1.1) };
            for index in 0..count {
                let x = (index as f32 - (count - 1) as f32 / 2.0) * (radius * 2.4 + 0.1);
                let body = Vec3::new(x, tail.y + radius + 0.05, half.z - length * 0.3);
                let place = Transform::from_translation(body).with_rotation(lying);
                b.part(Cylinder::new(radius, length), metal(0.6), place);
                let nozzle = body + Vec3::Z * (length / 2.0 + 0.08);
                b.part(
                    ConicalFrustum {
                        radius_top: radius * 1.15,
                        radius_bottom: radius * 0.7,
                        height: 0.18,
                    },
                    plain(0.1, 0.1, 0.1),
                    Transform::from_translation(nozzle).with_rotation(lying),
                );
                b.flame(nozzle + Vec3::Z * 0.1, radius);
            }
        }
        Utility::RepairKit => {
            let on =
                |x: f32, y: f32, z: f32| Transform::from_translation(tail + Vec3::new(x, y, z));
            b.part(
                Cuboid::new(0.52, 0.28, 0.28),
                plain(0.33, 0.35, 0.22),
                on(0.0, 0.08, 0.18),
            );
            b.part(
                Cylinder::new(0.062, 0.4),
                plain(0.1, 0.22, 0.36),
                on(-0.33, 0.1, 0.17),
            );
            b.part(
                Sphere::new(0.03),
                glow(0.45, 0.75, 1.0),
                on(0.15, 0.26, 0.2),
            );
        }
        Utility::Mines => {
            b.part(
                Cuboid::new(half.x * 1.2, 0.3, 0.5),
                plain(0.25, 0.28, 0.2),
                at(0.0, tail.y + 0.17, half.z - 0.2),
            );
            for x in [-0.35, 0.0, 0.35] {
                b.part(
                    Cylinder::new(0.14, 0.1),
                    glow(0.9, 0.3, 0.1),
                    at(x * half.x * 1.1, tail.y + 0.17, half.z + 0.08).with_rotation(lying),
                );
            }
        }
        Utility::Glider => {
            b.part(
                Cuboid::new(0.5, 0.2, 0.7),
                metal(0.5),
                at(0.0, tail.y + 0.12, half.z - 0.35),
            );
            for side in [-1.0, 1.0] {
                let tilt = Quat::from_rotation_z(side * 0.14) * Quat::from_rotation_y(side * -0.18);
                let wing = b.part(
                    Cuboid::new(2.7, 0.06, 1.1),
                    plain(0.9, 0.3, 0.15),
                    at(side * 1.5, half.y + 0.75, 0.35).with_rotation(tilt),
                );
                b.moving(wing, Motion::WhileOn);
            }
        }
    }
}
