//! The material of the ghost (`spectre.wesl`), drawn after the swamps' fog so
//! that no graphics setting hides it.

use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::draw_order;

const SHADER: &str = "embedded://mrow_gameplay/swamp/ghost/spectre.wesl";

pub(in crate::swamp) fn plugin(app: &mut App) {
    embedded_asset!(app, "spectre.wesl");
    app.add_plugins(MaterialPlugin::<SpectreMaterial>::default());
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(in crate::swamp) struct SpectreMaterial {
    #[uniform(0)]
    pub glow: Glow,
    /// The model's colours, whose light and dark show through.
    #[texture(1)]
    #[sampler(2)]
    pub paint: Option<Handle<Image>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub(in crate::swamp) struct Glow {
    /// Its colour, and how far it has appeared, 0 to 1.
    pub light: Vec4,
    /// How bright it is, 1 for its lamps, how strong its outline is, and the
    /// share it covers of what is behind it.
    pub look: Vec4,
}

impl Material for SpectreMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn depth_bias(&self) -> f32 {
        draw_order::GHOST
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
        // Its near side hides its insides, which would blur the shape.
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}
