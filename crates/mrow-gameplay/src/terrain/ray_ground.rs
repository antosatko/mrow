//! The ground as rays hit it: one of a chunk's own meshes, each triangle in
//! the average colour of the ground kinds its corners mix.

use bevy::{
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
};

use super::ground::LAYER_COLORS;
use crate::graphics::flat_mesh;

/// The ground level copied: a vertex every second cell.
pub(super) const LEVEL: usize = 1;
/// What `ground.wesl` makes of grass under blades.
const GRASS_MASS: Vec3 = Vec3::new(0.50, 0.56, 0.22);

/// The copy of `mesh`, one of `ChunkData::level_meshes`.
pub(super) fn copy(mesh: &Mesh) -> Option<Mesh> {
    let fours = |attribute| match mesh.attribute(attribute) {
        Some(VertexAttributeValues::Float32x4(values)) => Some(values),
        _ => None,
    };
    let twos = |attribute| match mesh.attribute(attribute) {
        Some(VertexAttributeValues::Float32x2(values)) => Some(values),
        _ => None,
    };
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let colors = fours(Mesh::ATTRIBUTE_COLOR)?;
    let fields = fours(Mesh::ATTRIBUTE_TANGENT)?;
    let first = twos(Mesh::ATTRIBUTE_UV_0)?;
    let second = twos(Mesh::ATTRIBUTE_UV_1)?;
    let Some(Indices::U32(indices)) = mesh.indices() else {
        return None;
    };
    let kinds = LAYER_COLORS.map(|[r, g, b]| {
        let color = LinearRgba::from(Srgba::rgb(r, g, b));
        Vec3::new(color.red, color.green, color.blue)
    });
    let color = |at: usize| {
        let [r, g, b, asphalt] = colors[at];
        let (asphalt, soil) = (asphalt.max(0.0), fields[at][3].max(0.0));
        let mud = (-fields[at][3]).max(0.0);
        let [grass, dirt] = first[at];
        let [rock, sand] = second[at];
        let snow = (1.0 - grass - dirt - rock - sand - asphalt - soil - mud).max(0.0);
        kinds[0] * Vec3::new(r, g, b) * GRASS_MASS * grass
            + kinds[1] * (dirt + 0.5 * mud)
            + kinds[2] * rock
            + kinds[3] * sand
            + kinds[4] * snow
            + kinds[5] * asphalt
            + kinds[6] * soil
    };
    Some(flat_mesh(positions, normals, indices, |[a, b, c]| {
        (color(a) + color(b) + color(c)) / 3.0
    }))
}
