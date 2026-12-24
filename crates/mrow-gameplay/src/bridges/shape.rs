//! What a bridge looks like: boxes of planks, stone, and cobbles whose
//! textures keep their size, however long the bridge is.

use bevy::{
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{DECK, RAIL};

/// Metres one tile of each texture covers: twice life size, to read from a
/// moving car.
const PLANKS_TILE: f32 = 8.4;
pub(crate) const STONES_TILE: f32 = 8.8;
pub(crate) const COBBLES_TILE: f32 = 8.0;
/// Boards side by side on a tile of planks, which run along V.
const BOARDS: usize = 18;
/// Distance between the posts of a timber rail.
const POSTS: f32 = 2.4;

/// How a box is textured.
#[derive(Clone, Copy)]
enum Skin {
    /// Repeating every so many metres.
    Tiled(f32),
    /// One board of the planks on every side.
    Board(usize),
}

/// Boxes gathered into one mesh, in the bridge's frame.
#[derive(Default)]
pub(super) struct Blocks {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Blocks {
    /// A box of stone, its courses level.
    pub(super) fn masonry(&mut self, size: Vec3, center: Vec3) {
        self.add(size, center, 1, Skin::Tiled(STONES_TILE), &[]);
    }

    /// A beam cut from board number `board`, its grain along its length.
    fn beam(&mut self, size: Vec3, center: Vec3, board: usize) {
        let grain = size.max_position();
        self.add(size, center, grain, Skin::Board(board % BOARDS), &[]);
    }

    /// Adds a box whose texture's V runs along axis `grain`, but for the
    /// faces looking along `skipped`.
    fn add(&mut self, size: Vec3, center: Vec3, grain: usize, skin: Skin, skipped: &[Vec3]) {
        for facing in 0..3 {
            let v_axis = if facing == grain {
                (facing + 1) % 3
            } else {
                grain
            };
            let u_axis = 3 - facing - v_axis;
            for side in [-1.0, 1.0] {
                let mut normal = Vec3::ZERO;
                normal[facing] = side;
                if skipped.contains(&normal) {
                    continue;
                }
                let (mut across, mut along) = (Vec3::ZERO, Vec3::ZERO);
                across[u_axis] = 1.0;
                along[v_axis] = 1.0;
                let first = self.positions.len() as u32;
                for (s, t) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    let at = center
                        + normal * size[facing] / 2.0
                        + across * size[u_axis] * s
                        + along * size[v_axis] * t;
                    self.positions.push(at.into());
                    self.normals.push(normal.into());
                    // Images have V pointing down.
                    self.uvs.push(match skin {
                        Skin::Tiled(tile) => [at[u_axis] / tile, -at[v_axis] / tile],
                        Skin::Board(board) => [
                            (board as f32 + 0.5 + s * 0.8) / BOARDS as f32,
                            -at[v_axis] / PLANKS_TILE + board as f32 * 0.37,
                        ],
                    });
                }
                let corners = if across.cross(along).dot(normal) > 0.0 {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                self.indices.extend(corners.map(|corner| first + corner));
            }
        }
    }

    /// The mesh, if there are any boxes.
    pub(super) fn mesh(self) -> Option<Mesh> {
        if self.positions.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices));
        if let Err(error) = mesh.generate_tangents() {
            warn!("A bridge has no tangents, so it looks flat: {error}");
        }
        Some(mesh)
    }
}

/// A deck of boards laid across, on two beams, with posts and two rails
/// along each side.
pub(super) fn timber_deck(wood: &mut Blocks, width: f32, length: f32) {
    const BOARD: f32 = 0.12;
    let top = 0.05;
    wood.add(
        Vec3::new(width + 0.16, BOARD, length),
        Vec3::new(0.0, top - BOARD / 2.0, 0.0),
        0,
        Skin::Tiled(PLANKS_TILE),
        &[],
    );
    let under = DECK - BOARD;
    // The boards' undersides stay hidden behind the beams along the edges.
    wood.add(
        Vec3::new(width, under, length),
        Vec3::new(0.0, top - BOARD - under / 2.0, 0.0),
        2,
        Skin::Tiled(PLANKS_TILE),
        &[Vec3::Y],
    );
    let gaps = (length / POSTS).ceil().max(1.0);
    for (side, seed) in [(-1.0, 0), (1.0, 4)] {
        let x = side * (width - RAIL.1) / 2.0;
        for post in 0..=gaps as usize {
            let z = (post as f32 / gaps - 0.5) * (length - 0.2);
            wood.beam(
                Vec3::new(0.2, RAIL.0 + 0.12, 0.2),
                Vec3::new(x, top + (RAIL.0 + 0.12) / 2.0, z),
                post * 2 + seed,
            );
        }
        for (y, size, board) in [
            (RAIL.0 - 0.06, Vec3::new(0.26, 0.12, length), 1),
            (0.5, Vec3::new(0.09, 0.2, length), 3),
            (0.17, Vec3::new(0.24, 0.24, length), 6),
        ] {
            // The rails are nailed on toward the road.
            let inward = if size.x < 0.2 { -side * 0.12 } else { 0.0 };
            wood.beam(size, Vec3::new(x + inward, y, 0.0), board + seed);
        }
    }
}

/// A cobbled deck between walls of stone under a wider coping.
pub(super) fn stone_deck(stone: &mut Blocks, paving: &mut Blocks, width: f32, length: f32) {
    let top = 0.05;
    stone.add(
        Vec3::new(width, DECK, length),
        Vec3::new(0.0, top - DECK / 2.0, 0.0),
        1,
        Skin::Tiled(STONES_TILE),
        &[Vec3::Y],
    );
    // Only its top shows.
    paving.add(
        Vec3::new(width - RAIL.1 * 2.0, 0.1, length),
        Vec3::new(0.0, top - 0.05, 0.0),
        2,
        Skin::Tiled(COBBLES_TILE),
        &[Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::NEG_Y],
    );
    const COPING: f32 = 0.14;
    for side in [-1.0, 1.0] {
        let x = side * (width - RAIL.1) / 2.0;
        stone.masonry(
            Vec3::new(RAIL.1, RAIL.0 - COPING, length),
            Vec3::new(x, (RAIL.0 - COPING) / 2.0, 0.0),
        );
        stone.masonry(
            Vec3::new(RAIL.1 + 0.12, COPING, length + 0.1),
            Vec3::new(x, RAIL.0 - COPING / 2.0, 0.0),
        );
    }
}
