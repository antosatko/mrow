//! The sea: a disc that follows the car and fades out toward the edge of
//! the loaded world, so the sky shows past it as it does past the land.
//! `sea.wesl` gives it waves, Fresnel reflection, depth colour, and foam.
//! Rivers and lakes above the sea use the same material (`RiverWater`), and
//! their meshes tell the shader so.

use std::f32::consts::TAU;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use crate::{
    assets::asset_exists,
    draw_order,
    settings::PlayerSettings,
    terrain::{TerrainFocus, WATER_LEVEL, visible_range},
    textures::Unfinished,
    weather::Weather,
};

const SHADER: &str = "embedded://mrow_gameplay/environment/sea.wesl";

pub(crate) type SeaMaterial = ExtendedMaterial<StandardMaterial, SeaExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct SeaExtension {
    /// Distances from the camera where the water starts to fade out and
    /// where it is gone, in `xy`; zero for no fade. How hard it rains in `z`.
    #[uniform(100)]
    fade: Vec4,
    /// The sea the Reefs draw themselves, which the disc leaves out: its
    /// middle, and the way out to sea.
    #[uniform(100)]
    reef: Vec4,
    /// Half its size along the shore and out in `xy`, 0 for none; how much
    /// higher than usual its waves run in `z`.
    #[uniform(100)]
    surf: Vec4,
    /// A repeating tile of waves (`tools/pack_surfaces.py`).
    #[texture(101)]
    #[sampler(102)]
    waves: Handle<Image>,
}

impl SeaExtension {
    fn new(waves: Handle<Image>) -> Self {
        Self {
            fade: Vec4::ZERO,
            reef: Vec4::ZERO,
            surf: Vec4::ZERO,
            waves,
        }
    }

    /// Leaves out the sea about `middle`, `half` its size along the shore
    /// and `out` to sea; a size of 0 leaves out nothing.
    pub(crate) fn leave_out(&mut self, middle: Vec2, out: Vec2, half: Vec2) {
        self.reef = middle.extend(out.x).extend(out.y);
        self.surf = half.extend(1.0).extend(0.0);
    }

    pub(crate) fn leaves_out(&self) -> bool {
        self.surf.x > 0.0
    }

    /// Water over the Reefs, whose waves run `gain` times as high as usual,
    /// faded out between `range.x` and `range.y`.
    pub(crate) fn set_surf(&mut self, gain: f32, range: Vec2) {
        self.fade = range.extend(self.fade.z).extend(0.0);
        self.surf.z = gain;
    }

    pub(crate) fn surf(&self) -> (f32, Vec2) {
        (self.surf.z, self.fade.xy())
    }
}

/// The sea's material for a mesh of its own, over the Reefs.
pub(crate) fn surf_material(waves: &Waves) -> SeaMaterial {
    SeaMaterial {
        base: water_base(draw_order::SEA),
        extension: SeaExtension::new(waves.0.clone()),
    }
}

impl MaterialExtension for SeaExtension {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// The water's depth bias is only for sorting (`water_base`), so it must
    /// not also move the surface in the depth test.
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

/// The material water extends, drawn at `order` among transparent meshes.
fn water_base(order: f32) -> StandardMaterial {
    StandardMaterial {
        alpha_mode: AlphaMode::Premultiplied,
        perceptual_roughness: 0.06,
        // Water's F0 of 0.02.
        reflectance: 0.35,
        depth_bias: order,
        // Only so that it is drawn with a copy of the picture without water
        // at hand, to mirror (`sea.wesl`), where the camera makes one.
        specular_transmission: 0.01,
        ..default()
    }
}

pub(crate) fn plugin(app: &mut App) {
    embedded_asset!(app, "sea.wesl");
    app.add_plugins(MaterialPlugin::<SeaMaterial>::default())
        .add_systems(Startup, setup_river_water);
}

/// The water material of rivers and lakes above the sea: the sea's, on the
/// surfaces each terrain chunk builds.
#[derive(Resource)]
pub(crate) struct RiverWater(pub(crate) Handle<SeaMaterial>);

impl RiverWater {
    /// Fades river water out between `range.x` and `range.y` metres from
    /// the camera, as the land around it does.
    pub(crate) fn set_fade(&self, materials: &mut Assets<SeaMaterial>, range: Vec2) {
        if let Some(mut material) = materials.get_mut(&self.0) {
            let rain = material.extension.fade.z;
            let raytraced = material.extension.fade.w;
            material.extension.fade = range.extend(rain).extend(raytraced);
        }
    }
}

/// Tells all water whether rays light what is under it.
#[cfg(feature = "raytracing")]
pub(crate) fn tell_water(raytraced: bool, materials: &mut Assets<SeaMaterial>) {
    let told = f32::from(u8::from(raytraced));
    let stale: Vec<_> = (materials.iter())
        .filter(|(_, material)| material.extension.fade.w != told)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut material) = materials.get_mut(id) {
            material.extension.fade.w = told;
        }
    }
}

/// Has raindrops ring on all water while it rains.
pub(super) fn rain_on_water(weather: Res<Weather>, mut materials: ResMut<Assets<SeaMaterial>>) {
    // In steps, so that the materials rarely change.
    let rain = (weather.look().rain * 20.0).round() / 20.0;
    let stale: Vec<_> = (materials.iter())
        .filter(|(_, material)| material.extension.fade.z != rain)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut material) = materials.get_mut(id) {
            material.extension.fade.z = rain;
        }
    }
}

const WAVES: &str = "textures/water.png";

/// The tile of waves every water surface shares.
#[derive(Resource)]
pub(crate) struct Waves(Handle<Image>);

fn setup_river_water(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut textures: ResMut<Unfinished>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
) {
    let waves = if asset_exists(WAVES) {
        textures.load(&server, WAVES, false)
    } else {
        // Level, and no foam: the swells are still there.
        images.add(Image::new(
            Extent3d::default(),
            TextureDimension::D2,
            vec![128, 128, 128, 0],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        ))
    };
    commands.insert_resource(Waves(waves.clone()));
    commands.insert_resource(RiverWater(materials.add(SeaMaterial {
        base: water_base(draw_order::RIVERS),
        extension: SeaExtension::new(waves),
    })));
}

/// Segments around the disc.
const SEGMENTS: u32 = 96;

#[derive(Component)]
pub(crate) struct Sea;

pub(crate) fn spawn_sea(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    settings: Res<PlayerSettings>,
    waves: Res<Waves>,
) {
    let range = visible_range(settings.graphics.view_chunks());
    commands.spawn((
        Name::new("Sea"),
        Sea,
        Mesh3d(meshes.add(disc(range.x / range.y))),
        MeshMaterial3d(materials.add(SeaMaterial {
            base: water_base(draw_order::SEA),
            extension: SeaExtension::new(waves.0.clone()),
        })),
        Transform::from_xyz(0.0, WATER_LEVEL, 0.0).with_scale(Vec3::new(range.y, 1.0, range.y)),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// A unit disc in the XZ plane, opaque out to `fade_start` and fading to
/// clear at the rim, through vertex alpha.
fn disc(fade_start: f32) -> Mesh {
    let rings = [
        0.0,
        fade_start * 0.5,
        fade_start,
        (fade_start + 1.0) * 0.5,
        1.0,
    ];
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for &radius in &rings {
        let alpha = 1.0 - crate::terrain::smoothstep(fade_start, 1.0, radius);
        for i in 0..SEGMENTS {
            let angle = i as f32 / SEGMENTS as f32 * TAU;
            positions.push([angle.cos() * radius, 0.0, angle.sin() * radius]);
            // Neither inland, murky nor white water (`sea.wesl`).
            colors.push([0.0, 0.0, 0.0, alpha]);
        }
    }
    let mut indices = Vec::new();
    for ring in 0..rings.len() as u32 - 1 {
        for i in 0..SEGMENTS {
            let a = ring * SEGMENTS + i;
            let b = ring * SEGMENTS + (i + 1) % SEGMENTS;
            let (c, d) = (a + SEGMENTS, b + SEGMENTS);
            // Counter-clockwise seen from above, so the top face is drawn.
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// Keeps the sea under the car and sized to the view distance.
pub(crate) fn follow_sea(
    focus: Res<TerrainFocus>,
    mut seas: Query<&mut Transform, With<Sea>>,
    settings: Res<PlayerSettings>,
) {
    let radius = visible_range(settings.graphics.view_chunks()).y;
    for mut sea in &mut seas {
        // Snap to whole metres so the surface does not visibly swim.
        let next = Transform::from_xyz(focus.0.x.round(), WATER_LEVEL, focus.0.z.round())
            .with_scale(Vec3::new(radius, 1.0, radius));
        if *sea != next {
            *sea = next;
        }
    }
}
