//! A car for show: the chosen vehicle with its gun and utilities, standing
//! on a stage of its own and drawn into an image menus can show. Menus set
//! `CarPreview`; nothing is drawn while its car is `None`.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    light::{CascadeShadowConfigBuilder, EnvironmentMapLight},
    prelude::*,
    render::render_resource::TextureFormat,
    transform::TransformSystems,
};

use super::{
    look::{CarLook, Dressing},
    visual::{ModelParts, REST, stock_parts_exist, wheel_pose},
};
use crate::{
    parts::{CustomCar, Mounts},
    utilities::{self, Utility, UtilitySlot},
    vehicle::{VehicleBuild, VehicleModel},
    weapons::{TurretKind, spawn_display_gun},
};

/// Size of the image, in pixels. Show it at the same shape.
pub const PREVIEW_SIZE: UVec2 = UVec2::new(1120, 700);
/// The heading it opens at: three quarters from the front.
const START_YAW: f32 = 2.45;
/// Far under the land, on a layer the world's cameras do not see: the last
/// one grass supports.
const STAGE: Vec3 = Vec3::new(0.0, -4000.0, 0.0);
const LAYER: usize = 31;
const BACKDROP: Color = Color::srgb(0.114, 0.145, 0.180);

/// What the previewed car is and carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewCar {
    pub model: VehicleModel,
    /// What it is put together from, if it is.
    pub custom: Option<CustomCar>,
    pub gun: Option<TurretKind>,
    /// By `UtilitySlot`.
    pub utilities: [Option<Utility>; UtilitySlot::COUNT],
}

#[derive(Resource, Debug)]
pub struct CarPreview {
    pub car: Option<PreviewCar>,
    /// Heading of the car on its stage, in radians.
    pub yaw: f32,
    image: Handle<Image>,
}

impl CarPreview {
    pub fn image(&self) -> Handle<Image> {
        self.image.clone()
    }
}

/// The turning car, and what it was built from.
#[derive(Component)]
struct Display(PreviewCar);

impl PreviewCar {
    fn mounts(&self) -> Mounts {
        self.custom
            .as_ref()
            .map_or_else(|| self.model.mounts(), CustomCar::mounts)
    }

    /// Whether `other` differs only in parts and paint its `CarLook` can
    /// change in place.
    fn redressed(&self, other: &Self) -> bool {
        self.custom.is_some()
            && other.custom.is_some()
            && self.mounts() == other.mounts()
            && Self {
                custom: other.custom,
                ..*self
            } == *other
    }
}

/// The camera, lights and floor, there only while a car is shown.
#[derive(Component)]
struct Stage;

#[derive(Component)]
pub(crate) struct PreviewCamera;

pub(super) fn plugin(app: &mut App) {
    let image = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            PREVIEW_SIZE.x,
            PREVIEW_SIZE.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    app.insert_resource(CarPreview {
        car: None,
        yaw: START_YAW,
        image,
    })
    .add_systems(
        PostUpdate,
        (
            (set_stage, build_display, turn_display)
                .chain()
                .before(Dressing),
            put_on_layer.after(Dressing),
        )
            .before(TransformSystems::Propagate),
    );
}

fn set_stage(
    mut commands: Commands,
    mut preview: ResMut<CarPreview>,
    stage: Query<Entity, With<Stage>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !preview.is_changed() || preview.car.is_some() != stage.is_empty() {
        return;
    }
    if preview.car.is_none() {
        for entity in &stage {
            commands.entity(entity).despawn();
        }
        return;
    }
    preview.yaw = START_YAW;
    // Something for paint and steel to mirror.
    let sky = EnvironmentMapLight {
        intensity: 900.0,
        ..EnvironmentMapLight::hemispherical_gradient(
            &mut images,
            Color::srgb(0.75, 0.85, 1.0),
            Color::srgb(0.35, 0.4, 0.48),
            Color::srgb(0.06, 0.07, 0.09),
        )
    };
    commands.spawn((
        Name::new("Car preview camera"),
        PreviewCamera,
        Stage,
        Camera3d::default(),
        Camera {
            order: -10,
            clear_color: ClearColorConfig::Custom(BACKDROP),
            ..default()
        },
        RenderTarget::Image(preview.image().into()),
        Projection::Perspective(PerspectiveProjection {
            fov: 0.5,
            ..default()
        }),
        sky,
        RenderLayers::layer(LAYER),
        Transform::from_translation(STAGE + Vec3::new(0.0, 2.6, 9.6))
            .looking_at(STAGE + Vec3::new(0.0, 0.72, 0.0), Vec3::Y),
    ));
    for (illuminance, from, shadows) in [
        (5_500.0, Vec3::new(-3.0, 6.0, 5.0), true),
        (2_500.0, Vec3::new(5.0, 3.0, -4.0), false),
    ] {
        commands.spawn((
            Name::new("Car preview light"),
            Stage,
            DirectionalLight {
                illuminance,
                shadow_maps_enabled: shadows,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 1,
                maximum_distance: 16.0,
                ..default()
            }
            .build(),
            RenderLayers::layer(LAYER),
            Transform::from_translation(STAGE + from).looking_at(STAGE, Vec3::Y),
        ));
    }
    commands.spawn((
        Name::new("Car preview floor"),
        Stage,
        Mesh3d(meshes.add(Cylinder::new(3.1, 0.06))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.12, 0.15),
            perceptual_roughness: 0.55,
            ..default()
        })),
        RenderLayers::layer(LAYER),
        Transform::from_translation(STAGE - Vec3::Y * 0.03),
    ));
}

fn build_display(
    mut commands: Commands,
    preview: Res<CarPreview>,
    mut shown: Query<(Entity, &mut Display, Option<&mut CarLook>)>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let current = shown.iter_mut().next();
    if current.as_ref().map(|(_, display, _)| display.0) == preview.car {
        return;
    }
    let mut old = None;
    if let Some((entity, mut display, look)) = current {
        if let (Some(car), Some(mut look)) = (preview.car, look)
            && let Some(custom) = car.custom
            && display.0.redressed(&car)
        {
            display.0 = car;
            look.car = custom;
            return;
        }
        old = Some(entity);
    }
    // The new car is spawned first, so what both share stays loaded.
    if let Some(car) = preview.car {
        let spec = car.model.spec();
        let tuning = VehicleBuild::stock(car.model).tuning();
        let mounts = tuning.wheel_mounts();
        // Standing on its wheels.
        let height = REST - mounts[0].y + spec.wheel_radius;
        let root = commands
            .spawn((
                Name::new("Car preview"),
                Display(car),
                Transform::from_translation(STAGE + Vec3::Y * height),
                Visibility::default(),
            ))
            .id();
        let path = format!("vehicles/{}.glb", car.model.key());
        if let Some(custom) = car.custom.filter(|_| stock_parts_exist()) {
            let wheels = mounts.map(|mount| {
                commands
                    .spawn((
                        Transform::from_translation(mount - Vec3::Y * REST),
                        Visibility::default(),
                        ChildOf(root),
                    ))
                    .id()
            });
            commands.entity(root).insert(CarLook::new(custom, wheels));
        } else if crate::assets::asset_exists(&path) {
            let parts = ModelParts::load(&server, &path);
            commands.spawn((
                Mesh3d(parts.body),
                MeshMaterial3d(parts.player_paint.clone()),
                ChildOf(root),
            ));
            for mount in mounts {
                commands.spawn((
                    Mesh3d(parts.wheel.clone()),
                    MeshMaterial3d(parts.player_paint.clone()),
                    wheel_pose(mount, spec.wheel_radius).with_translation(mount - Vec3::Y * REST),
                    ChildOf(root),
                ));
            }
        } else {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(spec.body_half_size * 2.0))),
                MeshMaterial3d(materials.add(spec.paint)),
                ChildOf(root),
            ));
        }
        if let Some(gun) = car.gun {
            spawn_display_gun(
                &mut commands,
                &mut meshes,
                &mut materials,
                &server,
                root,
                car.mounts().gun,
                gun,
            );
        }
        for utility in car.utilities.into_iter().flatten() {
            utilities::spawn_look(
                &mut commands,
                &mut meshes,
                &mut materials,
                &server,
                root,
                car.mounts(),
                utility,
            );
        }
    }
    if let Some(old) = old {
        commands.entity(old).despawn();
    }
}

fn turn_display(preview: Res<CarPreview>, mut shown: Query<&mut Transform, With<Display>>) {
    for mut transform in &mut shown {
        let rotation = Quat::from_rotation_y(preview.yaw);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

/// Layers are not inherited: every new mesh under the car gets its own.
fn put_on_layer(
    mut commands: Commands,
    meshes: Query<Entity, (Added<Mesh3d>, Without<RenderLayers>)>,
    parents: Query<&ChildOf>,
    shown: Query<(), With<Display>>,
) {
    if shown.is_empty() {
        return;
    }
    for mesh in &meshes {
        if parents
            .iter_ancestors(mesh)
            .any(|ancestor| shown.contains(ancestor))
        {
            commands.entity(mesh).insert(RenderLayers::layer(LAYER));
        }
    }
}
