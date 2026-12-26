//! The cloud layer: a sheet of drifting clouds high above the car, and their
//! shadows sweeping over the land. Both read one tileable noise texture
//! through the sun's light-texture projection, so each shadow falls where
//! its cloud blocks the sun. Without the texture there are no clouds.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    ecs::system::SystemParam,
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    light::{DirectionalLightTexture, NotShadowCaster},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use super::{Sun, air::haze_color, lightning::Lightning};
use crate::{
    assets::asset_exists, camera::GameplayCamera, draw_order, terrain::smoothstep, weather::Weather,
};

const NOISE_PATH: &str = "textures/clouds.png";
const SHADER: &str = "embedded://mrow_gameplay/environment/clouds.wesl";
/// Height of the cloud sheet, in world metres.
const CLOUD_HEIGHT: f32 = 900.0;
/// Width of the land one tile of the noise covers, in metres.
const CLOUD_TILE: f32 = 3000.0;
/// Radius of the cloud sheet; it follows the camera.
const SHEET_RADIUS: f32 = 15_000.0;
/// How far down its rim hangs, to a floor below any land.
const SKIRT: f32 = 2_500.0;
/// Distance from the camera over which the sheet fades into the horizon.
const HORIZON_FADE: Vec2 = Vec2::new(4_000.0, 13_000.0);
/// Wind, in metres per second over the ground.
const WIND: Vec2 = Vec2::new(7.0, 3.0);
/// Noise values where clouds begin and where they are solid. Shared by the
/// sheet's shader and the shadow texture.
const COVERAGE: Vec2 = Vec2::new(0.52, 0.72);
/// The same under a sky the weather has closed.
const OVERCAST: Vec2 = Vec2::new(0.0, 0.2);
/// How much of the sunlight a solid cloud takes away.
const SHADOW_STRENGTH: f32 = 0.6;

pub(crate) type CloudMaterial = ExtendedMaterial<StandardMaterial, CloudExtension>;

pub(crate) struct CloudPlugin;

impl Plugin for CloudPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "clouds.wesl");
        app.add_plugins(MaterialPlugin::<CloudMaterial>::default())
            .init_resource::<CloudDrift>()
            .add_systems(
                Update,
                cast_cloud_shadows.run_if(|state: Res<State<AppState>>| {
                    matches!(state.get(), AppState::Loading | AppState::InGame)
                }),
            );
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct CloudExtension {
    #[uniform(100)]
    clouds: CloudUniform,
    #[texture(101)]
    #[sampler(102)]
    noise: Handle<Image>,
}

#[derive(Clone, Copy, Default, ShaderType)]
struct CloudUniform {
    /// The sun's local space from world space: the light-texture projection.
    light_from_world: Mat4,
    /// Coverage start and full, horizon fade start and end.
    shape: Vec4,
    /// Colour of the haze at the horizon, and how much there is.
    haze: Vec4,
    /// How dark the clouds are, in `x`.
    shade: Vec4,
    /// What the hour leaves of their colour, and how bright the stars are.
    light: Vec4,
}

impl MaterialExtension for CloudExtension {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// The depth bias is only for sorting, as in `sea.rs`.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.bias.constant = 0;
        }
        Ok(())
    }
}

/// How far the wind has carried the clouds and their shadows, in the light
/// space of each, wrapped to one tile so it never loses precision.
#[derive(Resource, Default)]
pub(crate) struct CloudDrift {
    clouds: Vec2,
    shadows: Vec2,
}

/// The light space the sheet is seen through: that of the sun in the
/// afternoon (height and bearing), when the shadows lie right under their
/// clouds. It keeps still, as a low sun would draw the clouds out.
const CAST: (f32, f32) = (0.7, 0.7);

/// Moves what lies in a light space turned by `rotation` with the wind, and
/// gives its place in the world.
fn blow(drift: &mut Vec2, rotation: Quat, seconds: f32) -> Transform {
    let scale = CLOUD_TILE * 0.5;
    // The texture tiles every 2 units.
    let wind = rotation.inverse() * Vec3::new(WIND.x, 0.0, WIND.y) / scale;
    *drift = (*drift + wind.truncate() * seconds).rem_euclid(Vec2::splat(2.0));
    Transform {
        translation: rotation * drift.extend(0.0) * scale,
        rotation,
        scale: Vec3::splat(scale),
    }
}

#[derive(Component)]
pub(crate) struct CloudSheet {
    noise: Handle<Image>,
}

pub(crate) fn spawn_clouds(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
    mut suns: Query<&mut Transform, With<Sun>>,
    mut drift: ResMut<CloudDrift>,
) {
    *drift = default();
    if !asset_exists(NOISE_PATH) {
        return;
    }
    // The light texture tiles across the sun's local XY, two units a tile.
    for mut sun in &mut suns {
        sun.scale = Vec3::splat(CLOUD_TILE * 0.5);
    }
    let noise = assets
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.is_srgb = false;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(NOISE_PATH);
    commands.spawn((
        Name::new("Clouds"),
        CloudSheet {
            noise: noise.clone(),
        },
        Mesh3d(meshes.add(sheet())),
        MeshMaterial3d(materials.add(CloudMaterial {
            base: StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                fog_enabled: false,
                depth_bias: draw_order::CLOUDS,
                // Only so that it is drawn in the same pass as the water,
                // which comes before all other see-through things.
                specular_transmission: 0.01,
                ..default()
            },
            extension: CloudExtension {
                clouds: CloudUniform::default(),
                noise,
            },
        })),
        Transform::from_xyz(0.0, CLOUD_HEIGHT, 0.0),
        NotShadowCaster,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// A disc, with a skirt hanging from its rim and a floor under that: haze
/// on them hides the gap between the clouds and the farthest land.
fn sheet() -> Mesh {
    let disc = Circle::new(SHEET_RADIUS)
        .mesh()
        .resolution(96)
        .build()
        .rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let skirt = Cylinder::new(SHEET_RADIUS, SKIRT)
        .mesh()
        .resolution(96)
        .without_caps()
        .build()
        .translated_by(Vec3::NEG_Y * SKIRT / 2.0);
    let floor = disc.clone().translated_by(Vec3::NEG_Y * SKIRT);
    let mut sheet = disc;
    for part in [skirt, floor] {
        if let Err(error) = sheet.merge(&part) {
            warn!("The cloud sheet is missing a part: {error}");
        }
    }
    sheet
}

/// Whether the clouds are ready to draw: none at all, or the sheet with
/// its shadow texture on the sun.
#[derive(SystemParam)]
pub(crate) struct CloudsReady<'w, 's> {
    sheets: Query<'w, 's, (), With<CloudSheet>>,
    shadows: Query<'w, 's, (), (With<Sun>, With<DirectionalLightTexture>)>,
}

impl CloudsReady<'_, '_> {
    pub(crate) fn ready(&self) -> bool {
        self.sheets.is_empty() || !self.shadows.is_empty()
    }
}

/// Gives the sun its cloud-shadow texture once the noise has loaded: each
/// texel lets through the light its cloud does not block.
fn cast_cloud_shadows(
    mut commands: Commands,
    sheets: Query<&CloudSheet>,
    suns: Query<Entity, (With<Sun>, Without<DirectionalLightTexture>)>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Ok(sheet), Ok(sun)) = (sheets.single(), suns.single()) else {
        return;
    };
    let Some(noise) = images.get(&sheet.noise) else {
        return;
    };
    let Some(data) = noise.data.as_ref() else {
        return;
    };
    let size = noise.size();
    let texel = data.len() / (size.x * size.y) as usize;
    let light: Vec<u8> = data
        .chunks_exact(texel)
        .map(|value| {
            let cover = smoothstep(COVERAGE.x, COVERAGE.y, f32::from(value[0]) / 255.0);
            ((1.0 - SHADOW_STRENGTH * cover) * 255.0).round() as u8
        })
        .collect();
    let mut shadow = Image::new(
        noise.texture_descriptor.size,
        noise.texture_descriptor.dimension,
        light,
        bevy::render::render_resource::TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    shadow.sampler = ImageSampler::linear();
    commands.entity(sun).insert(DirectionalLightTexture {
        image: images.add(shadow),
        tiled: true,
    });
}

/// Moves the clouds and their shadows with the wind, and keeps the sheet
/// over the camera.
pub(crate) fn drift_clouds(
    time: Res<Time>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    mut drift: ResMut<CloudDrift>,
    mut suns: Query<&mut Transform, With<Sun>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut sheets: Query<
        (&mut Transform, &MeshMaterial3d<CloudMaterial>),
        (With<CloudSheet>, Without<Sun>),
    >,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let (Ok(mut sun), Ok((mut sheet, material))) = (suns.single_mut(), sheets.single_mut()) else {
        return;
    };
    let dt = time.delta_secs();
    *sun = blow(&mut drift.shadows, sun.rotation, dt);
    let cast = Quat::from_euler(EulerRot::YXZ, CAST.1, -CAST.0, 0.0);
    let clouds = blow(&mut drift.clouds, cast, dt);

    if let Ok(camera) = cameras.single() {
        let at = camera.translation().round();
        sheet.translation = Vec3::new(at.x, CLOUD_HEIGHT, at.z);
    }
    if let Some(mut material) = materials.get_mut(&material.0) {
        let look = weather.look();
        let day = weather.day();
        let coverage = COVERAGE.lerp(OVERCAST, look.cloud);
        let haze = haze_color(&look, &day, lightning.flash());
        material.extension.clouds = CloudUniform {
            light_from_world: clouds.to_matrix().inverse(),
            shape: Vec4::new(coverage.x, coverage.y, HORIZON_FADE.x, HORIZON_FADE.y),
            haze: haze.extend((look.haze * 3.0).max(look.cloud).min(1.0)),
            shade: Vec4::new(look.gloom, look.haze, 0.0, 0.0),
            light: day.tint.extend(day.night * day.night),
        };
    }
}
