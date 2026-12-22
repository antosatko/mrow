//! Levels of detail for the ground: each chunk's mesh at a vertex every 1,
//! 2, 4 and 8 cells, the distances each level draws at, and the skirts that
//! hide the cracks between neighbouring chunks drawn at different levels.
//! Around a tunnel's portal every level keeps the finest cells, less those
//! the portal opens.
//! Levels crossfade per pixel, by each pixel's distance from the camera
//! (`band`, in `ground.wesl`), so a handoff is a thin dithered ring around
//! the camera rather than whole chunks fading.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::VisibilityRange,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{CHUNK_CELLS, mesh::ChunkData};

/// Levels, finest first: level `k` has a vertex every `2^k` cells.
pub(super) const LEVELS: usize = 4;
/// Distance from the camera where each level starts handing over to the
/// next. Ground near the car stays at full detail, where the collider
/// matches what is drawn.
const HANDOFF: [f32; LEVELS - 1] = [96.0, 192.0, 384.0];
/// Metres over which neighbouring levels crossfade.
const BAND: f32 = 16.0;
/// Extra depth of a skirt beyond the widest crack it must cover.
const SKIRT_MARGIN: f32 = 0.5;
/// `GroundLevel::reach` is rounded up to a multiple of this, so chunks
/// share a handful of `VisibilityRange`s. Bevy never frees a range's GPU
/// slot, and past 65,535 distinct ranges it culls new meshes wrongly.
const REACH_STEP: f32 = 8.0;

const VERTS: usize = CHUNK_CELLS + 1;

/// Marks one level's ground mesh under its chunk.
#[derive(Component, Clone, Copy)]
pub(super) struct GroundLevel {
    pub level: usize,
    /// From the mesh's bounding-box centre to its furthest corner, rounded
    /// up to `REACH_STEP`: how far any of its pixels can be from where the
    /// range is measured.
    reach: f32,
}

/// Distances from the camera where a level fades in (`x` to `y`) and out
/// (`z` to `w`), for the ground shaders' per-pixel crossfade.
pub(super) fn band(level: usize) -> Vec4 {
    let (fade_in, fade_out) = (
        // The finest level's fade-in ends before the camera.
        level
            .checked_sub(1)
            .map_or(-2.0 * BAND, |inner| HANDOFF[inner]),
        HANDOFF.get(level).copied().unwrap_or(1e9),
    );
    Vec4::new(fade_in, fade_in + BAND, fade_out, fade_out + BAND)
}

impl GroundLevel {
    /// The range a chunk's mesh at this level is drawn in: wherever any
    /// of its pixels can fall in the level's `band`, and not past `far`,
    /// where the chunk has no pixel left inside the ground's own fade.
    /// The shaders pick the pixels, so the cut itself is abrupt.
    pub fn range(self, far: f32) -> VisibilityRange {
        let band = band(self.level);
        let start = (band.x - self.reach).max(0.0);
        let end = (band.w + self.reach).min(far);
        if start >= end {
            return VisibilityRange::abrupt(0.0, 0.0);
        }
        VisibilityRange {
            start_margin: start..start,
            end_margin: end..end,
            use_aabb: true,
        }
    }
}

impl ChunkData {
    /// The chunk's render meshes, finest first, each with its level.
    pub fn level_meshes(&self) -> Vec<(Mesh, GroundLevel)> {
        let skirt = self.skirt_depth();
        (0..LEVELS)
            .map(|level| {
                let (mesh, reach) = self.level_mesh(level, skirt);
                (mesh, GroundLevel { level, reach })
            })
            .collect()
    }

    /// How far skirts hang: twice the furthest any edge vertex lies from
    /// the coarsest level's edge, which bounds the crack between any two
    /// levels. Neighbours see the same vertices along the edge they share.
    fn skirt_depth(&self) -> f32 {
        let step = 1 << (LEVELS - 1);
        let mut worst = 0.0_f32;
        for edge in 0..4 {
            let at = |i: usize| {
                let (x, z) = match edge {
                    0 => (i, 0),
                    1 => (i, CHUNK_CELLS),
                    2 => (0, i),
                    _ => (CHUNK_CELLS, i),
                };
                self.positions[z * VERTS + x][1]
            };
            for i in 0..=CHUNK_CELLS {
                let low = i / step * step;
                let high = (low + step).min(CHUNK_CELLS);
                let t = (i - low) as f32 / step as f32;
                let line = at(low) + (at(high) - at(low)) * t;
                worst = worst.max((at(i) - line).abs());
            }
        }
        2.0 * worst + SKIRT_MARGIN
    }

    /// One level's mesh, and its `GroundLevel::reach`.
    fn level_mesh(&self, level: usize, skirt: f32) -> (Mesh, f32) {
        let step = 1 << level;
        let side = CHUNK_CELLS / step + 1;
        let mut out = Attributes::default();
        for z in 0..side {
            for x in 0..side {
                out.push_averaged(self, x * step, z * step, step);
            }
        }
        let mut indices = Vec::with_capacity((side - 1) * (side - 1) * 6 + 4 * side * 12);
        for z in 0..side - 1 {
            for x in 0..side - 1 {
                if self.openings.near_block(x * step, z * step, step) {
                    self.push_opened(&mut out, &mut indices, [x, z], step);
                    continue;
                }
                let a = (z * side + x) as u32;
                let b = a + 1;
                let c = a + side as u32;
                let d = c + 1;
                // Counter-clockwise seen from above.
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        // Skirts: each edge copied `skirt` metres lower, joined by faces
        // wound both ways, so a crack shows ground from either side.
        let edges: [Vec<usize>; 4] = [
            (0..side).collect(),
            (0..side).map(|x| (side - 1) * side + x).collect(),
            (0..side).map(|z| z * side).collect(),
            (0..side).map(|z| z * side + side - 1).collect(),
        ];
        for edge in edges {
            let base = out.positions.len() as u32;
            for &vertex in &edge {
                let (x, z) = (vertex % side * step, vertex / side * step);
                let low = out.positions[vertex][1] - skirt;
                out.push_moved(vertex, self.openings.above_roof(x, z, low));
            }
            for i in 0..edge.len() - 1 {
                // `push_opened` hangs its own.
                let block = |vertex: usize| (vertex % side).min(side - 2) * step;
                let row = |vertex: usize| (vertex / side).min(side - 2) * step;
                if self.openings.near_block(block(edge[i]), row(edge[i]), step) {
                    continue;
                }
                let (a, b) = (edge[i] as u32, edge[i + 1] as u32);
                let (c, d) = (base + i as u32, base + i as u32 + 1);
                indices.extend_from_slice(&[a, c, b, b, c, d, a, b, c, b, d, c]);
            }
        }
        let (low, high) = out.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &point| (low.min(point.into()), high.max(point.into())),
        );
        let reach = ((high - low) * 0.5).length();
        (
            out.into_mesh(indices),
            (reach / REACH_STEP).ceil() * REACH_STEP,
        )
    }

    /// The block of `step` cells a side at `block` (in blocks) as its finest
    /// cells, but for the open ones, closed against coarser blocks beside it
    /// and hung with skirts along the chunk's edge.
    fn push_opened(
        &self,
        out: &mut Attributes,
        indices: &mut Vec<u32>,
        block: [usize; 2],
        step: usize,
    ) {
        let [x, z] = block.map(|at| at * step);
        let base = out.positions.len();
        let at = |i: usize, j: usize| base + j * (step + 1) + i;
        for j in 0..=step {
            for i in 0..=step {
                out.push_averaged(self, x + i, z + j, 1);
            }
        }
        for j in 0..step {
            for i in 0..step {
                if !self.openings.open((x + i) as i32, (z + j) as i32) {
                    let [a, b] = [at(i, j) as u32, at(i + 1, j) as u32];
                    let [c, d] = [at(i, j + 1) as u32, at(i + 1, j + 1) as u32];
                    indices.extend_from_slice(&[a, c, b, b, c, d]);
                }
            }
        }
        let skirt = self.skirt_depth();
        for (along_x, far) in [(true, false), (true, true), (false, false), (false, true)] {
            let across = if far { step } else { 0 };
            let edge = |k: usize| if along_x { (k, across) } else { (across, k) };
            let line = if along_x { z } else { x } + across;
            let rim = line == 0 || line == CHUNK_CELLS;
            if !rim {
                let toward = if far { step as i32 } else { -(step as i32) };
                let beside = if along_x { (0, toward) } else { (toward, 0) };
                let [x, z] = [x as i32 + beside.0, z as i32 + beside.1];
                if step == 1 || self.openings.near_block(x as usize, z as usize, step) {
                    continue;
                }
            }
            let vertex = |k: usize| at(edge(k).0, edge(k).1);
            let [first, last] = [vertex(0), vertex(step)].map(|v| out.positions[v][1]);
            let hung = out.positions.len() as u32;
            for k in 0..=step {
                let (i, j) = edge(k);
                let y = if rim {
                    let low = out.positions[vertex(k)][1] - skirt;
                    self.openings.above_roof(x + i, z + j, low)
                } else {
                    first + (last - first) * k as f32 / step as f32
                };
                out.push_moved(vertex(k), y);
            }
            for k in 0..step {
                let (i, j) = edge(k);
                let (x, z) = ((x + i) as i32, (z + j) as i32);
                let other = if along_x { (x, z - 1) } else { (x - 1, z) };
                if self.openings.open(x, z) || self.openings.open(other.0, other.1) {
                    continue;
                }
                let (a, b) = (vertex(k) as u32, vertex(k + 1) as u32);
                let (c, d) = (hung + k as u32, hung + k as u32 + 1);
                indices.extend_from_slice(&[a, c, b, b, c, d, a, b, c, b, d, c]);
            }
        }
    }
}

/// One level's vertex attributes, as `ChunkData` keeps them.
#[derive(Default)]
struct Attributes {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    weights_a: Vec<[f32; 2]>,
    weights_b: Vec<[f32; 2]>,
    fields: Vec<[f32; 4]>,
}

impl Attributes {
    /// The vertex at fine grid point `x`, `z`: its own height, and the
    /// normal and ground weights averaged over the cells it stands for, so
    /// far ground keeps the same overall look. Along a chunk's edge it
    /// averages only along the edge, which its neighbour shares, so the two
    /// agree there.
    fn push_averaged(&mut self, data: &ChunkData, x: usize, z: usize, step: usize) {
        let span = |i: usize| {
            if i == 0 || i == CHUNK_CELLS {
                i..=i
            } else {
                i - step / 2..=i + step / 2
            }
        };
        let (mut normal, mut tint) = (Vec3::ZERO, Vec3::ZERO);
        let (mut asphalt, mut flowers, mut soil) = (0.0, 0.0, 0.0);
        let (mut a, mut b) = (Vec2::ZERO, Vec2::ZERO);
        let mut count = 0.0;
        for fz in span(z) {
            for fx in span(x) {
                let index = fz * VERTS + fx;
                normal += Vec3::from(data.normals[index]);
                let color = data.colors[index];
                tint += Vec3::new(color[0], color[1], color[2]);
                asphalt += color[3].max(0.0);
                flowers += (-color[3]).max(0.0);
                soil += data.fields[index][3];
                a += Vec2::from(data.weights_a[index]);
                b += Vec2::from(data.weights_b[index]);
                count += 1.0;
            }
        }
        let index = z * VERTS + x;
        let (asphalt, flowers) = (asphalt / count, flowers / count);
        // Asphalt and flowers share the colour's alpha (`ground.wesl`).
        let alpha = if asphalt > 0.0 { asphalt } else { -flowers };
        let field = data.fields[index];
        self.positions.push(data.positions[index]);
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        self.colors.push((tint / count).extend(alpha).to_array());
        self.weights_a.push((a / count).to_array());
        self.weights_b.push((b / count).to_array());
        // The crop and its rows do not average; the soil's weight less the
        // mud's does, with the other weights, so they still sum as before.
        self.fields
            .push([field[0], field[1], field[2], soil / count]);
    }

    /// A copy of vertex `index` at height `y`, for a skirt.
    fn push_moved(&mut self, index: usize, y: f32) {
        let [x, _, z] = self.positions[index];
        self.positions.push([x, y, z]);
        self.normals.push(self.normals[index]);
        self.colors.push(self.colors[index]);
        self.weights_a.push(self.weights_a[index]);
        self.weights_b.push(self.weights_b[index]);
        self.fields.push(self.fields[index]);
    }

    fn into_mesh(self, indices: Vec<u32>) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.fields)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.weights_a)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.weights_b)
        .with_inserted_indices(Indices::U32(indices))
    }
}
