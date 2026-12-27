//! Wind in trees and bushes: the material that sways them, and what each
//! leaf's vertices tell it.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::thin::pieces;

const SHADER: &str = "embedded://mrow_gameplay/terrain/wind.wesl";

pub type WindMaterial = ExtendedMaterial<StandardMaterial, Wind>;

/// Moves vertices with the wind: a plant leans with height, its branches
/// rock, and leaves with a second UV set flutter.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Wind {}

impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The material a swaying mesh has when it stands still, as one knocked over
/// does.
#[derive(Component)]
pub(super) struct Calm(pub Handle<StandardMaterial>);

/// Stops the wind in `part`, for good.
pub(super) fn calm(world: &mut World, part: Entity) {
    if let Ok(mut part) = world.get_entity_mut(part)
        && let Some(Calm(material)) = part.take::<Calm>()
    {
        part.remove::<MeshMaterial3d<WindMaterial>>()
            .insert(MeshMaterial3d(material));
    }
}

/// Gives the leaves `mesh` a second UV set: how freely each vertex moves,
/// from 0 where its leaf hangs on to 1 at the tip, and when its leaf's turn
/// comes, as a share of the cycle.
pub(super) fn loosen(mesh: &mut Mesh) {
    let (Some(positions), Some(indices)) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|positions| positions.as_float3()),
        mesh.indices(),
    ) else {
        return;
    };
    let indices: Vec<usize> = indices.iter().collect();
    let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) => uvs,
        _ => return,
    };
    let mut loose = vec![[0.0; 2]; positions.len()];
    for (index, leaf) in pieces(positions.len(), &indices).into_iter().enumerate() {
        let turn = (index as f32 * 0.618_034).fract();
        let heights = positions[leaf.clone()].iter().map(|at| at[1]);
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
        let single = leaf.len() == 4;
        for at in leaf {
            let free = if single {
                // A picture of a twig, which grows from its lower edge.
                1.0 - uvs[at][1]
            } else {
                // A willow's curtain, which hangs from its top.
                (high - positions[at][1]) / (high - low).max(1e-3)
            };
            loose[at] = [free, turn];
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, loose);
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "wind.wesl");
    app.add_plugins(MaterialPlugin::<WindMaterial>::default());
    #[cfg(feature = "raytracing")]
    crate::graphics::rays_see(app, |_: &Wind| LinearRgba::WHITE);
}
