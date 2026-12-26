//! The car's meshes: one put together from parts (`look.rs`), or a vehicle
//! model's body (`vehicles/<model>.glb`, or
//! primitives when that file is missing) and four wheels that follow their
//! suspension, steering, and rolling. Computer-driven cars are
//! painted darker.

use bevy::{gltf::GltfAssetLabel, prelude::*};

use super::{AiCar, Car, CarControls, CarMake, CarTuning, Wheel, look::CarLook};

/// Suspension length (m) of a car standing still, below which wheels tuck in.
pub(super) const REST: f32 = 0.37;

#[derive(Component)]
pub(super) struct WheelMesh;

#[allow(clippy::type_complexity)]
pub(super) fn spawn_car_visuals(
    mut commands: Commands,
    cars: Query<(Entity, Option<&CarMake>), Or<(Added<Car>, Added<AiCar>)>>,
    wheels: Query<(Entity, &Wheel, &ChildOf), Added<Wheel>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tuning: Res<CarTuning>,
    build: Res<crate::vehicle::VehicleBuild>,
    asset_server: Res<AssetServer>,
) {
    for (car, make) in &cars {
        let ai = make.is_some();
        let make = make.copied().unwrap_or(CarMake {
            model: build.model,
            tuning: *tuning,
        });
        let wheels: Vec<(Entity, usize)> = (wheels.iter())
            .filter(|(.., of)| of.parent() == car)
            .map(|(entity, wheel, _)| (entity, wheel.index))
            .collect();
        if let Some(custom) = build.custom.filter(|_| !ai && stock_parts_exist()) {
            let mut places = [Entity::PLACEHOLDER; 4];
            for (wheel, index) in wheels {
                places[index] = wheel;
            }
            commands.entity(car).insert(CarLook::new(custom, places));
            continue;
        }
        let path = format!("vehicles/{}.glb", make.model.key());
        if crate::assets::asset_exists(&path) {
            let parts = ModelParts::load(&asset_server, &path);
            spawn_model(&mut commands, parts, (car, ai), &wheels, &make.tuning);
        } else {
            let kit = (&mut *meshes, &mut *materials);
            spawn_blocks(&mut commands, kit, (car, ai), &wheels, &make);
        }
    }
}

/// Whether the models of car parts are there; without them the whole model
/// stands in.
pub(super) fn stock_parts_exist() -> bool {
    crate::assets::asset_exists("parts/cabin-hatch.glb")
}

/// Stands blocks and cylinders in for a model whose file is missing.
fn spawn_blocks(
    commands: &mut Commands,
    (meshes, materials): (&mut Assets<Mesh>, &mut Assets<StandardMaterial>),
    (car, ai): (Entity, bool),
    wheels: &[(Entity, usize)],
    make: &CarMake,
) {
    let mut look = |base_color, metallic, perceptual_roughness| {
        materials.add(StandardMaterial {
            base_color,
            metallic,
            perceptual_roughness,
            ..default()
        })
    };
    let color = if ai {
        Color::srgb(0.12, 0.11, 0.12)
    } else {
        make.model.spec().paint
    };
    let paint = look(color, 0.3, 0.35);
    let glass = look(Color::srgb(0.12, 0.16, 0.2), 0.0, 0.1);
    let tire = look(Color::srgb(0.08, 0.08, 0.08), 0.0, 0.9);
    let rim = look(Color::srgb(0.7, 0.7, 0.72), 0.8, 0.3);
    let half = make.tuning.body_half_size;
    let parts = [
        (
            meshes.add(Cuboid::new(half.x * 2.0, half.y * 2.0, half.z * 2.0)),
            paint,
            Transform::IDENTITY,
        ),
        (
            meshes.add(Cuboid::new(half.x * 1.7, 0.42, half.z * 0.95)),
            glass,
            Transform::from_xyz(0.0, half.y + 0.2, 0.25),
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
    let radius = make.tuning.wheel_radius;
    let tire_mesh = meshes.add(Cylinder::new(radius, 0.28));
    let rim_mesh = meshes.add(Cylinder::new(radius * 0.6, 0.3));
    let axle = Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
    for &(wheel, _) in wheels {
        commands.spawn((
            Mesh3d(tire_mesh.clone()),
            MeshMaterial3d(tire.clone()),
            axle,
            WheelMesh,
            ChildOf(wheel),
        ));
        commands.spawn((
            Mesh3d(rim_mesh.clone()),
            MeshMaterial3d(rim.clone()),
            axle,
            ChildOf(wheel),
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

/// Hangs the authored model on a new car and its wheels.
fn spawn_model(
    commands: &mut Commands,
    parts: ModelParts,
    (car, ai): (Entity, bool),
    wheels: &[(Entity, usize)],
    tuning: &CarTuning,
) {
    let paint = if ai {
        parts.enemy_paint
    } else {
        parts.player_paint.clone()
    };
    commands.spawn((
        Mesh3d(parts.body),
        MeshMaterial3d(paint),
        Transform::IDENTITY,
        ChildOf(car),
    ));
    let mounts = tuning.wheel_mounts();
    for &(wheel, index) in wheels {
        // Only the body swatch differs between the two paints, so every
        // wheel can use the player's.
        commands.spawn((
            Mesh3d(parts.wheel.clone()),
            MeshMaterial3d(parts.player_paint.clone()),
            wheel_pose(mounts[index], tuning.wheel_radius),
            WheelMesh,
            ChildOf(wheel),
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
    makes: Query<&CarMake>,
    players: Query<(), With<Car>>,
    mut wheels: Query<(&Wheel, &ChildOf, &mut Transform)>,
) {
    let part = time.overstep_fraction();
    let own = CarMake {
        model: build.model,
        tuning: *tuning,
    };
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
        let make = makes.get(parent.parent()).unwrap_or(&own);
        let tuck = make.model.spec().wheel_tuck;
        let mount = make.tuning.wheel_mounts()[wheel.index];
        let inward = -mount.x.signum() * tuck * (REST - length).max(0.0);
        let next = Transform::from_translation(mount + Vec3::new(inward, -length, 0.0))
            .with_rotation(Quat::from_rotation_y(steer) * Quat::from_rotation_x(-spin));
        transform.set_if_neq(next);
    }
}
