//! Rounded crowns: the leaves of tree and bush models take normals pointing
//! out from the middle of their canopy instead of each card's own, so a
//! crown shades as one mass, lit on the sun's side and dark on the far one.

use bevy::prelude::*;

use super::prop_models::PropModels;

/// Marks leaves for raytracing (`graphics/raytracing/shader.rs`): a roughness
/// of the clearcoat, of which they have none. `imposter.wesl` has it too.
const LEAF_MARK: f32 = 0.2;

/// Points every leaf normal of `models` away from the centre of its
/// variant's leaves. Leaves are the alpha-masked parts.
pub(super) fn round_leaves(
    models: &PropModels,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    for parts in &models.variants {
        let leaves: Vec<_> = parts
            .iter()
            .filter(|(_, material, _)| {
                materials
                    .get(material)
                    .is_some_and(|material| matches!(material.alpha_mode, AlphaMode::Mask(_)))
            })
            .collect();
        let Some((low, high)) = leaves
            .iter()
            .filter_map(|(mesh, ..)| {
                meshes
                    .get(mesh)?
                    .attribute(Mesh::ATTRIBUTE_POSITION)?
                    .as_float3()
            })
            .flatten()
            .map(|&p| (Vec3::from(p), Vec3::from(p)))
            .reduce(|(low, high), (min, max)| (low.min(min), high.max(max)))
        else {
            continue;
        };
        let centre = low.midpoint(high);
        for (mesh, material, _) in leaves {
            if let Some(mut mesh) = meshes.get_mut(mesh)
                && let Some(positions) = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .and_then(|positions| positions.as_float3())
            {
                let normals: Vec<[f32; 3]> = positions
                    .iter()
                    .map(|&p| (Vec3::from(p) - centre).normalize_or(Vec3::Y).to_array())
                    .collect();
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            }
            // Both sides of a card share the outward normal; two-sided
            // lighting would turn it inward on the back face.
            if let Some(mut material) = materials.get_mut(material) {
                material.double_sided = false;
                material.cull_mode = None;
                material.clearcoat_perceptual_roughness = LEAF_MARK;
            }
        }
    }
}
