//! Turning a solid into triangles, by surface nets: one vertex in
//! each cell the surface passes through, where its edges cross it.

use bevy::prelude::*;

use super::noise::lerp;

/// Something solid, given by about how far a point is from its surface.
pub(in crate::terrain) trait Solid {
    /// What is worked out once for all points over one spot.
    type Upright: Copy;
    fn bounds(&self) -> (Vec3, Vec3);
    fn upright(&self, at: Vec2) -> Self::Upright;
    /// Signed distance, negative inside.
    fn distance(&self, p: Vec3, upright: Self::Upright) -> f32;
    /// Whether every point within `reach` of `p` is clear of the surface:
    /// `Some(true)` all inside, `Some(false)` all outside.
    fn settled(&self, p: Vec3, reach: f32) -> Option<bool>;
    /// Whether the surface at `p` can be seen at all.
    fn shows(&self, _p: Vec3) -> bool {
        true
    }
}

/// Cells along the side of a block that is skipped where all of it lies
/// clear of the surface.
const BLOCK: usize = 5;

/// A mesh in the frame of the Spires or Reefs it is part of.
#[derive(Default)]
pub(crate) struct Shape {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Texture coordinates; for rock, how open the air in front of the
    /// surface is, 0 to 1, in `x`.
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
}

impl Shape {
    pub fn push(&mut self, position: Vec3, normal: Vec3, uv: Vec2) -> u32 {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.positions.len() as u32 - 1
    }

    /// A flat four-cornered face, anticlockwise from its front.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4]) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b).normalize_or(Vec3::Y);
        let v: [u32; 4] = std::array::from_fn(|i| self.push(corners[i], normal, uvs[i]));
        self.indices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    }
}

/// A grid of the solid's distances.
struct Lattice {
    min: Vec3,
    cell: f32,
    size: [usize; 3],
    field: Vec<f32>,
}

impl Lattice {
    fn new<S: Solid>(solid: &S, cell: f32) -> Self {
        let (min, max) = solid.bounds();
        let size: [usize; 3] = ((max - min) / cell)
            .to_array()
            .map(|n| n.ceil() as usize + 2);
        let [nx, ny, nz] = size;
        let mut lattice = Self {
            min,
            cell,
            size,
            field: vec![1.0; nx * ny * nz],
        };
        let overs: Vec<_> = (0..nz)
            .flat_map(|z| (0..nx).map(move |x| (x, z)))
            .map(|(x, z)| solid.upright(lattice.point(x, 0, z).xz()))
            .collect();
        // Half a block's diagonal.
        let reach = BLOCK as f32 * cell * 0.87;
        for bz in (0..nz).step_by(BLOCK) {
            for bx in (0..nx).step_by(BLOCK) {
                for by in (0..ny).step_by(BLOCK) {
                    let middle =
                        lattice.point(bx, by, bz) + Vec3::splat((BLOCK - 1) as f32 * cell / 2.0);
                    let settled = solid.settled(middle, reach);
                    if settled == Some(false) {
                        continue;
                    }
                    for z in bz..(bz + BLOCK).min(nz) {
                        for x in bx..(bx + BLOCK).min(nx) {
                            let over = overs[z * nx + x];
                            for y in by..(by + BLOCK).min(ny) {
                                let id = lattice.id(x, y, z);
                                lattice.field[id] = match settled {
                                    Some(_) => -1.0,
                                    None => solid.distance(lattice.point(x, y, z), over),
                                };
                            }
                        }
                    }
                }
            }
        }
        lattice
    }

    fn id(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.size[0] + x) * self.size[1] + y
    }

    fn point(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.min + Vec3::new(x as f32, y as f32, z as f32) * self.cell
    }

    /// The distance at any point, from the grid points around it.
    fn sample(&self, p: Vec3) -> f32 {
        let last = Vec3::from_array(self.size.map(|n| (n - 1) as f32));
        let g = ((p - self.min) / self.cell).clamp(Vec3::ZERO, last - 1e-3);
        let i = g.floor();
        let f = g - i;
        let id = self.id(i.x as usize, i.y as usize, i.z as usize);
        let (dx, dz) = (self.size[1], self.size[0] * self.size[1]);
        let up = |id: usize| lerp(self.field[id], self.field[id + 1], f.y);
        lerp(
            lerp(up(id), up(id + dx), f.x),
            lerp(up(id + dz), up(id + dx + dz), f.x),
            f.z,
        )
    }

    /// Where the surface runs in the cell from corner `x`, `y`, `z`, if it
    /// passes through it.
    fn crossing(&self, x: usize, y: usize, z: usize) -> Option<Vec3> {
        let id = self.id(x, y, z);
        let (dx, dz) = (self.size[1], self.size[0] * self.size[1]);
        let corners: [f32; 8] = std::array::from_fn(|k| {
            self.field[id + (k & 1) * dx + (k >> 1 & 1) + (k >> 2 & 1) * dz]
        });
        let inside = corners.iter().filter(|c| **c < 0.0).count();
        if inside == 0 || inside == 8 {
            return None;
        }
        let mut sum = Vec3::ZERO;
        let mut crossings = 0.0;
        for a in 0..8usize {
            for axis in 0..3 {
                let b = a | 1 << axis;
                if b == a || (corners[a] < 0.0) == (corners[b] < 0.0) {
                    continue;
                }
                let mut at = Vec3::new((a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2 & 1) as f32);
                at[axis] = corners[a] / (corners[a] - corners[b]);
                sum += at;
                crossings += 1.0;
            }
        }
        Some(self.point(x, y, z) + sum / crossings * self.cell)
    }
}

/// The surface of `solid` in cells of `cell` metres.
pub(in crate::terrain) fn mesh<S: Solid>(solid: &S, cell: f32) -> Shape {
    let lattice = Lattice::new(solid, cell);
    let [nx, ny, nz] = lattice.size;
    let mut shape = Shape::default();
    let mut vertices = vec![u32::MAX; lattice.field.len()];
    for z in 0..nz - 1 {
        for x in 0..nx - 1 {
            for y in 0..ny - 1 {
                let Some(p) = lattice.crossing(x, y, z) else {
                    continue;
                };
                if !solid.shows(p) {
                    continue;
                }
                let e = cell * 0.8;
                let slope =
                    |axis: Vec3| lattice.sample(p + axis * e) - lattice.sample(p - axis * e);
                let n =
                    Vec3::new(slope(Vec3::X), slope(Vec3::Y), slope(Vec3::Z)).normalize_or(Vec3::Y);
                // How open the air is in front and above: clefts and the
                // undersides of overhangs are dark.
                let toward = Vec3::new(n.x, n.y * 0.7 + 0.45, n.z);
                let air = [(1.6, 0.3), (4.0, 0.35), (9.0, 0.35)]
                    .map(|(far, share)| {
                        share * (lattice.sample(p + toward * far) / (far * 0.8)).clamp(0.0, 1.0)
                    })
                    .into_iter()
                    .sum();
                vertices[lattice.id(x, y, z)] = shape.push(p, n, Vec2::new(air, 0.0));
            }
        }
    }
    let (dx, dz) = (ny, nx * ny);
    for z in 1..nz - 1 {
        for x in 1..nx - 1 {
            for y in 1..ny - 1 {
                let id = lattice.id(x, y, z);
                let here = lattice.field[id] < 0.0;
                // The four cells around each edge that starts here.
                for (next, around) in [
                    (dx, [id - 1 - dz, id - dz, id, id - 1]),
                    (1, [id - dx - dz, id - dx, id, id - dz]),
                    (dz, [id - dx - 1, id - 1, id, id - dx]),
                ] {
                    if here == (lattice.field[id + next] < 0.0) {
                        continue;
                    }
                    let v = around.map(|cell| vertices[cell]);
                    if v.contains(&u32::MAX) {
                        continue;
                    }
                    if here {
                        shape.indices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
                    } else {
                        shape.indices.extend([v[0], v[2], v[1], v[0], v[3], v[2]]);
                    }
                }
            }
        }
    }
    shape
}
