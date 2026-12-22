//! The primitive looks of wild plants, used where no model file stands in:
//! a tree for each species (`vegetation.rs`) and the bush looks, each a
//! clump of lumpy, faceted, vertex-coloured blobs, darker underneath, so
//! they read as foliage from the road and bake into imposters like trees.

use bevy::{mesh::VertexAttributeValues, prelude::*};

use super::{
    breakables::{join, tinted},
    prop_models::Part,
};

const BARK: [f32; 3] = [0.36, 0.25, 0.16];
const BIRCH_BARK: [f32; 3] = [0.78, 0.76, 0.7];

/// One tree look per species, in `Species::ALL` order.
pub(super) fn tree_looks(
    meshes: &mut Assets<Mesh>,
    foliage: &Handle<StandardMaterial>,
) -> Vec<Vec<Part>> {
    let part = |meshes: &mut Assets<Mesh>, mesh: Mesh| {
        vec![(meshes.add(mesh), foliage.clone(), Transform::IDENTITY)]
    };
    let trunk = |radius: f32, tall: f32, color: [f32; 3]| {
        tinted(
            ConicalFrustum {
                radius_top: radius * 0.45,
                radius_bottom: radius,
                height: tall,
            }
            .mesh()
            .resolution(7)
            .build(),
            color,
        )
        .with_duplicated_vertices()
        .translated_by(Vec3::Y * tall / 2.0)
    };
    // A broadleaf: a wide crown of a few blobs on a short trunk.
    let broadleaf = join([
        trunk(0.24, 3.6, BARK),
        blob(
            Vec3::new(0.0, 4.6, 0.0),
            Vec3::new(2.3, 1.9, 2.2),
            [0.2, 0.36, 0.14],
            1,
        ),
        blob(
            Vec3::new(1.1, 5.4, 0.4),
            Vec3::new(1.5, 1.3, 1.5),
            [0.23, 0.4, 0.16],
            2,
        ),
        blob(
            Vec3::new(-0.9, 5.6, -0.6),
            Vec3::new(1.4, 1.3, 1.4),
            [0.21, 0.38, 0.15],
            3,
        ),
    ]);
    // A conifer: tiers of drooping cones narrowing to a spire.
    let mut conifer = vec![trunk(0.22, 4.0, BARK)];
    for (tier, (y, radius, tall)) in [(1.6, 2.0, 3.0), (3.4, 1.55, 2.7), (5.0, 1.05, 2.4)]
        .into_iter()
        .enumerate()
    {
        let shade = 0.1 + 0.02 * tier as f32;
        conifer.push(lumpy(
            tinted(
                Cone {
                    radius,
                    height: tall,
                }
                .mesh()
                .resolution(9)
                .build(),
                [shade, 0.25 + shade * 0.5, 0.15],
            )
            .translated_by(Vec3::Y * (y + tall / 2.0)),
            0.12,
            tier as u32 + 7,
        ));
    }
    // A birch or aspen: a pale trunk under a narrow, light crown.
    let pioneer = join([
        trunk(0.16, 4.4, BIRCH_BARK),
        blob(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(1.3, 2.4, 1.3),
            [0.36, 0.5, 0.2],
            4,
        ),
        blob(
            Vec3::new(0.4, 6.4, 0.2),
            Vec3::new(0.9, 1.4, 0.9),
            [0.4, 0.54, 0.22],
            5,
        ),
    ]);
    // A willow: a wide dome that hangs nearly to the ground.
    let willow = join([
        trunk(0.32, 3.4, BARK),
        blob(
            Vec3::new(0.0, 4.4, 0.0),
            Vec3::new(3.2, 3.2, 3.2),
            [0.36, 0.46, 0.2],
            6,
        ),
    ]);
    vec![
        part(meshes, broadleaf),
        part(meshes, join(conifer)),
        part(meshes, pioneer),
        part(meshes, willow),
    ]
}

/// The bush looks, in `Shrub` order.
pub(super) fn bush_looks(
    meshes: &mut Assets<Mesh>,
    foliage: &Handle<StandardMaterial>,
) -> Vec<Vec<Part>> {
    let hazel = join([
        blob(
            Vec3::new(0.0, 0.8, 0.0),
            Vec3::new(1.1, 0.9, 1.0),
            [0.22, 0.38, 0.14],
            11,
        ),
        blob(
            Vec3::new(0.6, 1.2, 0.3),
            Vec3::new(0.7, 0.7, 0.7),
            [0.25, 0.42, 0.16],
            12,
        ),
        blob(
            Vec3::new(-0.5, 1.1, -0.4),
            Vec3::new(0.7, 0.75, 0.6),
            [0.2, 0.36, 0.13],
            13,
        ),
    ]);
    let juniper = join([
        blob(
            Vec3::new(0.0, 0.45, 0.0),
            Vec3::new(1.4, 0.55, 1.1),
            [0.13, 0.25, 0.17],
            21,
        ),
        blob(
            Vec3::new(0.8, 0.35, 0.5),
            Vec3::new(0.8, 0.4, 0.7),
            [0.12, 0.23, 0.16],
            22,
        ),
        blob(
            Vec3::new(-0.3, 0.75, -0.2),
            Vec3::new(0.6, 0.5, 0.6),
            [0.14, 0.27, 0.18],
            23,
        ),
    ]);
    let thorn = join([
        blob(
            Vec3::new(0.0, 0.7, 0.0),
            Vec3::new(0.9, 0.8, 1.1),
            [0.3, 0.42, 0.18],
            31,
        ),
        blob(
            Vec3::new(0.7, 0.5, -0.5),
            Vec3::new(0.6, 0.55, 0.6),
            [0.33, 0.44, 0.2],
            32,
        ),
        blob(
            Vec3::new(-0.6, 0.95, 0.4),
            Vec3::new(0.55, 0.6, 0.5),
            [0.28, 0.4, 0.17],
            33,
        ),
        blob(
            Vec3::new(0.1, 1.35, 0.2),
            Vec3::new(0.45, 0.4, 0.45),
            [0.35, 0.46, 0.21],
            34,
        ),
    ]);
    let willow = join([
        blob(
            Vec3::new(0.0, 1.2, 0.0),
            Vec3::new(0.9, 1.3, 0.9),
            [0.32, 0.42, 0.26],
            41,
        ),
        blob(
            Vec3::new(0.6, 0.9, 0.4),
            Vec3::new(0.6, 0.9, 0.6),
            [0.3, 0.4, 0.25],
            42,
        ),
        blob(
            Vec3::new(-0.5, 1.6, -0.3),
            Vec3::new(0.55, 0.9, 0.55),
            [0.34, 0.45, 0.28],
            43,
        ),
    ]);
    [hazel, juniper, thorn, willow]
        .into_iter()
        .map(|mesh| vec![(meshes.add(mesh), foliage.clone(), Transform::IDENTITY)])
        .collect()
}

/// A lumpy, faceted ball of leaves at `center` with half-extents `size`,
/// in `color`, shaded darker toward its underside.
fn blob(center: Vec3, size: Vec3, color: [f32; 3], seed: u32) -> Mesh {
    let ball = Sphere::new(1.0)
        .mesh()
        .ico(2)
        .expect("two subdivisions are within the icosphere limit");
    let mesh = lumpy(tinted(ball, color), 0.22, seed);
    let mut mesh = mesh.scaled_by(size).translated_by(center);
    shade_underside(&mut mesh, center.y - size.y, center.y + size.y);
    mesh
}

/// `mesh` with each point pushed in or out by up to `amount` of its
/// distance from the mesh's axis, faceted so each lump catches the light.
fn lumpy(mesh: Mesh, amount: f32, seed: u32) -> Mesh {
    let mut mesh = mesh;
    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        let salt = seed as f32 * 12.9898;
        for at in positions.iter_mut() {
            let point = Vec3::from(*at);
            let key = point.dot(Vec3::new(41.3, 17.9, 29.1)) + salt;
            let push = (key.sin() * 4375.85).rem_euclid(1.0) * 2.0 - 1.0;
            let out = Vec3::new(point.x, 0.0, point.z);
            *at = (point + out * push * amount + Vec3::Y * push * amount * 0.3).to_array();
        }
    }
    mesh.with_duplicated_vertices().with_computed_flat_normals()
}

/// Darkens vertex colours toward `bottom`, as leaves shade those below.
fn shade_underside(mesh: &mut Mesh, bottom: f32, top: f32) {
    let heights: Vec<f32> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(positions)) => {
            positions.iter().map(|at| at[1]).collect()
        }
        _ => return,
    };
    if let Some(VertexAttributeValues::Float32x4(colors)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    {
        for (color, y) in colors.iter_mut().zip(heights) {
            let up = ((y - bottom) / (top - bottom).max(0.01)).clamp(0.0, 1.0);
            let shade = 0.55 + 0.45 * up;
            for channel in &mut color[..3] {
                *channel *= shade;
            }
        }
    }
}
