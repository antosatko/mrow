//! Meshes in the making for the buildings on one chunk: one per surface, from
//! flat faces laid out in metres and copies of the kit's parts.

use bevy::{
    math::Affine3A,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::kit::{Part, Role};

/// What a face is made of: a texture set in `textures/towns/`, tinted by
/// vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Plaster,
    Brick,
    Ashlar,
    Tiles,
    Slate,
    Paint,
    Iron,
    /// Window panes and still water: no textures.
    Glass,
    /// Panes with a lamp behind them by night.
    Lit,
}

impl Surface {
    pub const ALL: [Self; 9] = [
        Self::Plaster,
        Self::Brick,
        Self::Ashlar,
        Self::Tiles,
        Self::Slate,
        Self::Paint,
        Self::Iron,
        Self::Glass,
        Self::Lit,
    ];

    /// Metres one repeat of its textures covers.
    pub fn tile(self) -> f32 {
        match self {
            Self::Plaster => 3.0,
            Self::Brick | Self::Tiles => 2.0,
            Self::Ashlar | Self::Slate => 2.4,
            Self::Paint | Self::Iron | Self::Glass | Self::Lit => 1.0,
        }
    }

    /// Its colour, normal and roughness textures.
    pub fn textures(self) -> Option<[&'static str; 3]> {
        macro_rules! set {
            ($name:literal) => {
                Some([
                    concat!("textures/towns/", $name, "_color.webp"),
                    concat!("textures/towns/", $name, "_normal.webp"),
                    concat!("textures/towns/", $name, "_surface.webp"),
                ])
            };
        }
        match self {
            Self::Plaster => set!("plaster"),
            Self::Brick => set!("brick"),
            Self::Ashlar => set!("ashlar"),
            Self::Tiles => set!("tiles"),
            Self::Slate => set!("slate"),
            Self::Paint => set!("paint"),
            Self::Iron => set!("iron"),
            Self::Glass | Self::Lit => None,
        }
    }
}

/// A surface and its colour, in linear light.
pub(super) type Finish = (Surface, Vec3);

/// The colours a building gives the parts it is dressed with.
#[derive(Clone, Copy)]
pub(super) struct Dress {
    pub wall: Finish,
    pub roof: Finish,
    pub plinth: Finish,
    pub trim: Vec3,
    pub frame: Vec3,
    pub accent: Vec3,
    /// Whether a lamp is lit behind the panes.
    pub lit: bool,
}

#[derive(Default)]
struct Sheet {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    tangents: Vec<Vec4>,
    uvs: Vec<Vec2>,
    colors: Vec<Vec4>,
    indices: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Canvas([Sheet; Surface::ALL.len()]);

impl Canvas {
    /// A flat face, its corners counter-clockwise from outside. Its texture
    /// is level with `right`, as seen from there.
    pub fn face(&mut self, (surface, tint): Finish, corners: &[Vec3], right: Vec3) {
        self.shaded((surface, tint), corners, right, &[]);
    }

    /// The same, each corner darkened to its level.
    pub fn shaded(
        &mut self,
        (surface, tint): Finish,
        corners: &[Vec3],
        right: Vec3,
        levels: &[f32],
    ) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let right = (right - normal * right.dot(normal)).normalize_or(Vec3::X);
        let up = normal.cross(right);
        let sheet = &mut self.0[surface as usize];
        let first = sheet.positions.len() as u32;
        for (i, &corner) in corners.iter().enumerate() {
            let level = levels.get(i).copied().unwrap_or(1.0);
            sheet.positions.push(corner);
            sheet.normals.push(normal);
            sheet.tangents.push(right.extend(1.0));
            sheet
                .uvs
                .push(Vec2::new(corner.dot(right), -corner.dot(up)) / surface.tile());
            sheet.colors.push((tint * level).extend(1.0));
        }
        for i in 1..corners.len() as u32 - 1 {
            sheet.indices.extend([first, first + i, first + i + 1]);
        }
    }

    /// A box around `middle` from its half sizes along three axes at right
    /// angles, `x` cross `y` pointing along `z`. The face away from `z` is
    /// left out.
    pub fn block(&mut self, finish: Finish, middle: Vec3, [x, y, z]: [Vec3; 3]) {
        self.face(
            finish,
            &[
                middle + z - x - y,
                middle + z + x - y,
                middle + z + x + y,
                middle + z - x + y,
            ],
            if x.length_squared() > y.length_squared() {
                x
            } else {
                y
            },
        );
        for (side, long) in [(x, y), (-x, -y), (y, -x), (-y, x)] {
            self.face(
                finish,
                &[
                    middle + side - long + z,
                    middle + side - long - z,
                    middle + side + long - z,
                    middle + side + long + z,
                ],
                long,
            );
        }
    }

    /// A copy of a kit part, coloured by `dress`.
    pub fn stamp(&mut self, part: &Part, place: Affine3A, dress: &Dress) {
        let turned = place.matrix3.inverse().transpose();
        for piece in &part.pieces {
            let ((surface, tint), spread) = match piece.role {
                Role::Own => ((piece.surface, Vec3::ONE), 1.0),
                Role::Trim => ((piece.surface, dress.trim), 1.0),
                Role::Frame => ((piece.surface, dress.frame), 1.0),
                Role::Accent => ((piece.surface, dress.accent), 1.0),
                Role::Wall => (dress.wall, 3.0 / dress.wall.0.tile()),
                Role::Roof => (dress.roof, 2.0 / dress.roof.0.tile()),
            };
            let lit = dress.lit && surface == Surface::Glass;
            let surface = if lit { Surface::Lit } else { surface };
            let sheet = &mut self.0[surface as usize];
            let first = sheet.positions.len() as u32;
            let at = |p: &Vec3| place.transform_point3(*p);
            sheet.positions.extend(piece.positions.iter().map(at));
            let normal = |n: &Vec3| (turned * *n).normalize_or(Vec3::Y);
            sheet.normals.extend(piece.normals.iter().map(normal));
            sheet.tangents.extend(piece.tangents.iter().map(|t| {
                (place.transform_vector3(t.truncate()).normalize_or(Vec3::X)).extend(t.w)
            }));
            sheet.uvs.extend(piece.uvs.iter().map(|uv| *uv * spread));
            let tint = tint.extend(1.0);
            sheet.colors.extend(piece.colors.iter().map(|c| *c * tint));
            sheet
                .indices
                .extend(piece.indices.iter().map(|i| first + i));
        }
    }

    pub fn meshes(self) -> impl Iterator<Item = (Surface, Mesh)> {
        (Surface::ALL.into_iter().zip(self.0))
            .filter(|(_, sheet)| !sheet.indices.is_empty())
            .map(|(surface, sheet)| {
                let mesh = Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, sheet.positions)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, sheet.normals)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, sheet.tangents)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sheet.uvs)
                    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, sheet.colors)
                    .with_inserted_indices(Indices::U32(sheet.indices));
                (surface, mesh)
            })
    }
}
