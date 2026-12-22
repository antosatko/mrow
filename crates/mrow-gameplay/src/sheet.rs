//! Sheets: meshes built face by face along a road or a track, with the share
//! of the sky's light that reaches each vertex, so tunnels are dark inside.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, UvChannel},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// How far the sky's light reaches into a tunnel, and the least of it left
/// inside.
const DAYLIGHT: f32 = 9.0;
const GLOOM: f32 = 0.05;

/// The share of the open sky's light `inside` metres past a portal.
pub(crate) fn daylight(inside: f32) -> f32 {
    GLOOM + (1.0 - GLOOM) * (-inside.max(0.0) / DAYLIGHT).exp()
}

/// The ramp `sheltered` surfaces read the sky's share of light from.
pub(crate) fn light_ramp(images: &mut Assets<Image>) -> Handle<Image> {
    images.add(Image::new(
        Extent3d {
            width: 256,
            ..default()
        },
        TextureDimension::D2,
        (0..=255).collect(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

/// `material`, lit by the sky only as much as each vertex of a sheet says.
/// Occlusion spares the lamps' light, unlike a darker colour. It is read
/// straight from the second UV, off `ramp`.
pub(crate) fn sheltered(material: StandardMaterial, ramp: &Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        occlusion_texture: Some(ramp.clone()),
        occlusion_channel: UvChannel::Uv1,
        ..material
    }
}

/// Faces gathered into one mesh, in the chunk's frame.
#[derive(Default)]
pub(crate) struct Sheet {
    pub positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
    /// The share of the sky's light that reaches each vertex, in U.
    skies: Vec<Vec2>,
    indices: Vec<u32>,
}

impl Sheet {
    pub(crate) fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, sky: f32) {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.skies.push(Vec2::new(sky, 0.5));
    }

    /// Joins the last two rows of `count` vertices each, facing the way of
    /// the vertices' normals.
    pub(crate) fn join(&mut self, count: usize) {
        let base = self.positions.len() - 2 * count;
        for i in 0..count - 1 {
            let [a, b, c, d] = [i, i + 1, i + count, i + count + 1].map(|v| base + v);
            self.face([a, b, c, d]);
        }
    }

    /// The square between corners `a`, `b`, `c`, `d`, listed in rows, if it
    /// has any width.
    pub(crate) fn face(&mut self, [a, b, c, d]: [usize; 4]) {
        let at = |i: usize| self.positions[i];
        if at(a) == at(b) && at(c) == at(d) {
            return;
        }
        let facing = (at(b) - at(a) + at(d) - at(c)).cross(at(c) - at(a) + at(d) - at(b));
        let order = if facing.dot(self.normals[a] + self.normals[d]) > 0.0 {
            [a, b, c, b, d, c]
        } else {
            [a, c, b, b, c, d]
        };
        self.indices.extend(order.map(|i| i as u32));
    }

    /// A flat square whose texture's axes run along `u` and `v`.
    pub(crate) fn flat(&mut self, corners: [Vec3; 4], normal: Vec3, [u, v]: [Vec3; 2], tile: f32) {
        let base = self.positions.len();
        for corner in corners {
            let uv = Vec2::new(corner.dot(u), -corner.dot(v)) / tile;
            self.vertex(corner, normal, uv, 1.0);
        }
        self.face([base, base + 1, base + 2, base + 3]);
    }

    /// A box in `frame`, `size` about `center`.
    pub(crate) fn block(&mut self, frame: &Frame, center: Vec3, size: Vec3, tile: f32) {
        let half = size / 2.0;
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let (u, v) = if u == 1 { (v, u) } else { (u, v) };
            for sign in [-1.0, 1.0] {
                let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(s, t)| {
                    let mut at = Vec3::ZERO;
                    at[axis] = sign * half[axis];
                    at[u] = s * half[u];
                    at[v] = t * half[v];
                    frame.point(center + at)
                });
                let axes = [u, v].map(|axis| frame.way(Vec3::AXES[axis]));
                self.flat(corners, frame.way(Vec3::AXES[axis] * sign), axes, tile);
            }
        }
    }

    /// Lets only `sky` of the sky's light reach the vertices from `first`
    /// on.
    pub(crate) fn shade(&mut self, first: usize, sky: f32) {
        for light in &mut self.skies[first..] {
            light.x = sky;
        }
    }

    /// The corners and triangles of several sheets as one.
    pub(crate) fn triangles(sheets: &[&Self]) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for sheet in sheets {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&sheet.positions);
            let found = sheet.indices.as_chunks::<3>().0.iter();
            triangles.extend(found.map(|corners| corners.map(|i| i + base)));
        }
        (vertices, triangles)
    }

    pub(crate) fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.skies)
        .with_inserted_indices(Indices::U32(self.indices));
        if let Err(error) = mesh.generate_tangents() {
            warn!("A surface has no tangents, so it looks flat: {error}");
        }
        mesh
    }
}

/// A cross-section of a road or track: X runs to its right, Y up, -Z along it.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub at: Vec3,
    pub right: Vec3,
    pub ahead: Vec3,
    /// Metres along what it is a section of.
    pub along: f32,
}

impl Frame {
    pub(crate) fn new(at: Vec3, ahead: Vec3, along: f32) -> Self {
        let ahead = ahead.normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        Self {
            at,
            right,
            ahead,
            along,
        }
    }

    pub(crate) fn way(&self, local: Vec3) -> Vec3 {
        self.right * local.x + Vec3::Y * local.y - self.ahead * local.z
    }

    pub(crate) fn point(&self, local: Vec3) -> Vec3 {
        self.at + self.way(local)
    }
}
