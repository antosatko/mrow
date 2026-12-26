//! The ground as rays hit it: one of a chunk's own meshes, each triangle in
//! the average colour of the ground kinds its corners mix.

use std::sync::Arc;

use bevy::{
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
};

use super::{CHUNK_CELLS, ground::LAYER_COLORS, lod::GroundLevel};
use crate::graphics::{RaySource, flat_mesh};

/// The ground level copied: a vertex every second cell.
const LEVEL: usize = 1;
/// Metres the ground may lie off that level before rays near the camera need
/// every cell: on cliffs the copy would cover rocks and ground that show.
const ROUGH: f32 = 0.25;
/// What `ground.wesl` makes of grass under blades.
const GRASS_MASS: Vec3 = Vec3::new(0.50, 0.56, 0.22);

/// What rays hit of a chunk with these `ChunkData::level_meshes`.
pub(super) fn source(meshes: &[(Mesh, GroundLevel)]) -> Option<RaySource> {
    let usual = Arc::new(copy(&meshes[LEVEL].0)?);
    let close = if roughness(&meshes[0].0)? > ROUGH {
        copy(&meshes[0].0).map(Arc::new)
    } else {
        None
    };
    Some(RaySource { usual, close })
}

/// How far the ground lies off `LEVEL` at most, halfway along its cells, by
/// its `finest` mesh, whose vertices start with one row after another.
fn roughness(finest: &Mesh) -> Option<f32> {
    const SIDE: usize = CHUNK_CELLS + 1;
    let positions = finest.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let positions = positions.get(..SIDE * SIDE)?;
    let height = |x: usize, z: usize| positions[z * SIDE + x][1];
    let odd = || (1..CHUNK_CELLS).step_by(2);
    let mut worst = 0.0_f32;
    for along in 0..SIDE {
        for at in odd() {
            let x = height(at - 1, along).midpoint(height(at + 1, along));
            let z = height(along, at - 1).midpoint(height(along, at + 1));
            worst = worst
                .max((height(at, along) - x).abs())
                .max((height(along, at) - z).abs());
        }
    }
    Some(worst)
}

/// The copy of `mesh`, one of `ChunkData::level_meshes`.
fn copy(mesh: &Mesh) -> Option<Mesh> {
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
