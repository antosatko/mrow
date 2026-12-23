//! What the Spires are made of on screen: rock in the ground's own textures
//! with moss, tide marks and snow by where it lies (`rock.wesl`), and falling
//! water and its spray (`fall.wesl`).

use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{terrain::TerrainMaterial, weather::Weather};

const ROCK: &str = "embedded://mrow_gameplay/spires/rock.wesl";
const FALL: &str = "embedded://mrow_gameplay/spires/fall.wesl";

pub(super) type RockMaterial = ExtendedMaterial<StandardMaterial, RockExtension>;
pub(super) type FallMaterial = ExtendedMaterial<StandardMaterial, FallExtension>;

/// The materials, once the ground's textures are there to share.
#[derive(Resource)]
pub(super) struct SpiresLook {
    pub rock: Handle<RockMaterial>,
    pub water: Handle<FallMaterial>,
    pub spray: Handle<FallMaterial>,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(super) struct RockExtension {
    /// How wet the rock is, 0 to 1, in `x`.
    #[uniform(100)]
    wet: Vec4,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    albedo: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    normal: Handle<Image>,
}

impl MaterialExtension for RockExtension {
    fn fragment_shader() -> ShaderRef {
        ROCK.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        ROCK.into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Spray)]
pub(super) struct FallExtension {
    /// Unused by the shader but for its place: `x` is 1 for spray.
    #[uniform(100)]
    kind: Vec4,
}

/// Whether it is spray: puffs that turn to the camera.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Spray(bool);

impl From<&FallExtension> for Spray {
    fn from(fall: &FallExtension) -> Self {
        Self(fall.kind.x > 0.5)
    }
}

impl MaterialExtension for FallExtension {
    fn vertex_shader() -> ShaderRef {
        FALL.into()
    }

    fn fragment_shader() -> ShaderRef {
        FALL.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if key.bind_group_data.0 {
            descriptor.vertex.shader_defs.push("SPRAY".into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push("SPRAY".into());
            }
        }
        Ok(())
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "rock.wesl");
    embedded_asset!(app, "fall.wesl");
    app.add_plugins((
        MaterialPlugin::<RockMaterial>::default(),
        MaterialPlugin::<FallMaterial>::default(),
    ))
    .add_systems(
        Update,
        mix_materials
            .run_if(not(resource_exists::<SpiresLook>))
            .run_if(|ground: Option<Res<TerrainMaterial>>| {
                ground.is_some_and(|ground| ground.textures_ready())
            }),
    );
}

fn mix_materials(
    ground: Res<TerrainMaterial>,
    grounds: Res<Assets<crate::terrain::GroundMaterial>>,
    mut rocks: ResMut<Assets<RockMaterial>>,
    mut falls: ResMut<Assets<FallMaterial>>,
    mut commands: Commands,
) {
    let Some([albedo, normal]) = ground.textures(&grounds) else {
        return;
    };
    let mut fall = |spray: f32| {
        falls.add(FallMaterial {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.75,
                reflectance: 0.2,
                double_sided: true,
                cull_mode: None,
                ..default()
            },
            extension: FallExtension {
                kind: Vec4::X * spray,
            },
        })
    };
    commands.insert_resource(SpiresLook {
        rock: rocks.add(RockMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.9,
                reflectance: 0.25,
                ..default()
            },
            extension: RockExtension {
                wet: Vec4::ZERO,
                albedo,
                normal,
            },
        }),
        water: fall(0.0),
        spray: fall(1.0),
    });
}

/// Keeps the rock as wet as the weather made it, in steps too small to see,
/// since every change uploads the material again.
pub(super) fn wet_the_rock(
    weather: Res<Weather>,
    look: Res<SpiresLook>,
    mut rocks: ResMut<Assets<RockMaterial>>,
    mut shown: Local<f32>,
) {
    let wet = (weather.wet() * 64.0).round() / 64.0;
    if *shown != wet
        && let Some(mut rock) = rocks.get_mut(&look.rock)
    {
        *shown = wet;
        rock.extension.wet.x = wet;
    }
}
