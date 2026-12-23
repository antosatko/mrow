//! The mist that lies on the water of the Spires and hangs in belts around
//! their shoulders, whatever the weather: a sheet over the whole view whose
//! shader (`mist.wesl`) walks each pixel's line of sight through it. That needs the
//! depth of what is behind, which the camera only keeps for some graphics
//! settings; without it there is just the even haze of `air.rs`.

use bevy::{
    asset::embedded_asset,
    camera::visibility::NoFrustumCulling,
    core_pipeline::prepass::DepthPrepass,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use mrow_core::state::AppState;

use super::{Sun, air::mist_light, lightning::Lightning};
use crate::{camera::GameplayCamera, terrain::Terrain, weather::Weather};

const SHADER: &str = "embedded://mrow_gameplay/environment/mist.wesl";
/// How far from a crossing's middle its mist can be seen.
const SEEN: f32 = 2400.0;

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "mist.wesl");
    app.add_plugins(MaterialPlugin::<MistMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(crate) struct MistMaterial {
    #[uniform(0)]
    mist: MistUniform,
}

#[derive(Clone, Copy, Default, PartialEq, ShaderType)]
struct MistUniform {
    /// The middle of the Spires, and the way their road runs.
    place: Vec4,
    /// The mist's colour, and how much of it there is, 0 to 1.
    color: Vec4,
    /// The way to the sun, and how strongly it glows through.
    sun: Vec4,
}

impl Material for MistMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub(super) struct Mist;

pub(super) fn spawn_mist(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MistMaterial>>,
) {
    // One triangle over the whole screen.
    let corners = vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
    commands.spawn((
        Name::new("Mist"),
        Mist,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(MistMaterial { mist: default() })),
        // Drawn through loading, so its shader is compiled before it is
        // needed.
        Visibility::Visible,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

pub(super) fn lay_mist(
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    lightning: Res<Lightning>,
    cameras: Query<(&GlobalTransform, Has<DepthPrepass>), With<GameplayCamera>>,
    suns: Query<&GlobalTransform, With<Sun>>,
    mut sheets: Query<
        (
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<MistMaterial>,
        ),
        With<Mist>,
    >,
    mut materials: ResMut<Assets<MistMaterial>>,
) {
    let (Ok((camera, depth)), Ok((mut sheet, mut visibility, material))) =
        (cameras.single(), sheets.single_mut())
    else {
        return;
    };
    let eye = camera.translation();
    let near = (terrain.height.biomes.crossings(eye.xz(), eye.xz(), SEEN))
        .into_iter()
        .map(|(_, crossing)| crossing)
        .filter(|_| depth)
        .min_by(|a, b| {
            let away = |at: Vec2| at.distance(eye.xz());
            away(a.center()).total_cmp(&away(b.center()))
        });
    let Some(crossing) = near else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Visible);
    // Sorted as if behind the camera, so it is drawn over water and falls.
    sheet.translation = eye - camera.forward() * 60.0;
    let look = weather.look();
    let color = mist_light(&look, lightning.flash());
    let sun = suns.iter().next().map_or(Vec3::Y, |sun| *sun.back());
    let mist = MistUniform {
        place: crossing
            .center()
            .extend(crossing.ahead().x)
            .extend(crossing.ahead().y),
        color: color.extend(1.0),
        sun: sun.extend((1.0 - look.gloom).max(0.0)),
    };
    if materials.get(material).is_some_and(|now| now.mist != mist)
        && let Some(mut material) = materials.get_mut(material)
    {
        material.mist = mist;
    }
}
