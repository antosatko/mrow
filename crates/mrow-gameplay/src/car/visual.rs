//! The car's meshes: the vehicle model's body (`vehicles/<model>.glb`, or
//! primitives when that file is missing) and four wheels that follow their
//! suspension, steering, and rolling. Computer-driven cars get the same
//! meshes in a darker paint.

use bevy::{gltf::GltfAssetLabel, prelude::*};

use super::{AiCar, Car, CarControls, CarTuning, Wheel};

/// Suspension length (m) of a car standing still, below which wheels tuck in.
pub(super) const REST: f32 = 0.37;

#[derive(Component)]
pub(super) struct WheelMesh;

pub(super) fn spawn_car_visuals(
    mut commands: Commands,
    cars: Query<(Entity, Has<AiCar>), Or<(Added<Car>, Added<AiCar>)>>,
    wheels: Query<(Entity, &Wheel), Added<Wheel>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tuning: Res<CarTuning>,
    build: Res<crate::vehicle::VehicleBuild>,
    asset_server: Res<AssetServer>,
) {
    if cars.is_empty() && wheels.is_empty() {
        return;
    }
    let path = format!("vehicles/{}.glb", build.model.key());
    if crate::assets::asset_exists(&path) {
        spawn_model(&mut commands, &asset_server, &path, &cars, &wheels, &tuning);
        return;
    }
    let mut paint_for = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            metallic: 0.3,
            perceptual_roughness: 0.35,
            ..default()
        })
    };
    let player_paint = paint_for(build.model.spec().paint);
    let enemy_paint = paint_for(Color::srgb(0.12, 0.11, 0.12));
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.16, 0.2),
        perceptual_roughness: 0.1,
        reflectance: 0.6,
        ..default()
    });
    let tire = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.08),
        perceptual_roughness: 0.9,
        ..default()
    });
    let rim = materials.add(StandardMaterial {
        base_color: Color::srgb(0.7, 0.7, 0.72),
        metallic: 0.8,
        perceptual_roughness: 0.3,
        ..default()
    });
    let light = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.95, 0.8),
        emissive: LinearRgba::rgb(4.0, 3.8, 3.0),
        ..default()
    });
    let half = tuning.body_half_size;

    for (car, ai) in &cars {
        let paint = if ai {
            enemy_paint.clone()
        } else {
            player_paint.clone()
        };
        let parts = [
            (
                meshes.add(Cuboid::new(half.x * 2.0, half.y * 2.0, half.z * 2.0)),
                paint.clone(),
                Transform::IDENTITY,
            ),
            (
                meshes.add(Cuboid::new(half.x * 1.7, 0.42, half.z * 0.95)),
                glass.clone(),
                Transform::from_xyz(0.0, half.y + 0.2, 0.25),
            ),
            (
                meshes.add(Cuboid::new(0.3, 0.12, 0.05)),
                light.clone(),
                Transform::from_xyz(-0.55, 0.08, -half.z - 0.01),
            ),
            (
                meshes.add(Cuboid::new(0.3, 0.12, 0.05)),
                light.clone(),
                Transform::from_xyz(0.55, 0.08, -half.z - 0.01),
            ),
        ];
        for (mesh, material, transform) in parts {
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                transform,
                ChildOf(car),
            ));
        }
    }

    let tire_mesh = meshes.add(Cylinder::new(tuning.wheel_radius, 0.28));
    let rim_mesh = meshes.add(Cylinder::new(tuning.wheel_radius * 0.6, 0.3));
    for (entity, _) in &wheels {
        let axle = Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
        commands.spawn((
            Mesh3d(tire_mesh.clone()),
            MeshMaterial3d(tire.clone()),
            axle,
            WheelMesh,
            ChildOf(entity),
        ));
        commands.spawn((
            Mesh3d(rim_mesh.clone()),
            MeshMaterial3d(rim.clone()),
            axle,
            ChildOf(entity),
        ));
    }
}

/// An authored model's parts: the body in car space, a whole wheel of radius
/// 1 with its hub facing +X, and the player's and the enemies' paint. See
/// `tools/blender_vehicles.py`.
pub(super) struct ModelParts {
    pub body: Handle<Mesh>,
    pub wheel: Handle<Mesh>,
    pub player_paint: Handle<StandardMaterial>,
    pub enemy_paint: Handle<StandardMaterial>,
}

impl ModelParts {
    pub fn load(asset_server: &AssetServer, path: &str) -> Self {
        let mesh = |mesh| {
            asset_server.load::<Mesh>(
                GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(path.to_owned()),
            )
        };
        // The loader keeps each glTF material as a `StandardMaterial` under
        // the material's label plus `/std`.
        let paint = |index| {
            let label = GltfAssetLabel::Material {
                index,
                is_scale_inverted: false,
            };
            asset_server.load::<StandardMaterial>(format!("{path}#{label}/std"))
        };
        Self {
            body: mesh(0),
            wheel: mesh(1),
            player_paint: paint(0),
            enemy_paint: paint(1),
        }
    }
}

/// How a wheel's mesh stands at a mount: its hub outward, at its size.
pub(super) fn wheel_pose(mount: Vec3, radius: f32) -> Transform {
    let outward = if mount.x < 0.0 {
        Quat::from_rotation_y(std::f32::consts::PI)
    } else {
        Quat::IDENTITY
    };
    Transform::from_rotation(outward).with_scale(Vec3::splat(radius))
}

/// Spawns the authored model on new cars.
fn spawn_model(
    commands: &mut Commands,
    asset_server: &AssetServer,
    path: &str,
    cars: &Query<(Entity, Has<AiCar>), Or<(Added<Car>, Added<AiCar>)>>,
    wheels: &Query<(Entity, &Wheel), Added<Wheel>>,
    tuning: &CarTuning,
) {
    let ModelParts {
        body,
        wheel,
        player_paint,
        enemy_paint,
    } = ModelParts::load(asset_server, path);
    for (car, ai) in cars {
        let paint = if ai { &enemy_paint } else { &player_paint };
        commands.spawn((
            Mesh3d(body.clone()),
            MeshMaterial3d(paint.clone()),
            Transform::IDENTITY,
            ChildOf(car),
        ));
    }
    let mounts = tuning.wheel_mounts();
    for (entity, data) in wheels {
        // Only the body swatch differs between the two paints, so every
        // wheel can use the player's.
        commands.spawn((
            Mesh3d(wheel.clone()),
            MeshMaterial3d(player_paint.clone()),
            wheel_pose(mounts[data.index], tuning.wheel_radius),
            WheelMesh,
            ChildOf(entity),
        ));
    }
}

/// Moves each wheel to the end of its suspension and turns it for steering
/// and rolling, between the last two physics steps as the body is.
pub(super) fn place_wheels(
    time: Res<Time<Fixed>>,
    build: Res<crate::vehicle::VehicleBuild>,
    controls: Res<CarControls>,
    tuning: Res<CarTuning>,
    ai_cars: Query<&AiCar>,
    players: Query<(), With<Car>>,
    mut wheels: Query<(&Wheel, &ChildOf, &mut Transform)>,
) {
    let mounts = tuning.wheel_mounts();
    let part = time.overstep_fraction();
    let tuck = build.model.spec().wheel_tuck;
    for (wheel, parent, mut transform) in &mut wheels {
        let steer_angle = if let Ok(ai) = ai_cars.get(parent.parent()) {
            ai.controls.steer_angle
        } else if players.contains(parent.parent()) {
            controls.steer_angle
        } else {
            0.0
        };
        let steer = if wheel.front { steer_angle } else { 0.0 };
        let length = wheel.before.0.lerp(wheel.length, part);
        let spin = wheel.before.1.lerp(wheel.spin, part);
        let mount = mounts[wheel.index];
        let inward = -mount.x.signum() * tuck * (REST - length).max(0.0);
        let next = Transform::from_translation(mount + Vec3::new(inward, -length, 0.0))
            .with_rotation(Quat::from_rotation_y(steer) * Quat::from_rotation_x(-spin));
        transform.set_if_neq(next);
    }
}
