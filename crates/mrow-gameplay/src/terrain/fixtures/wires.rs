//! The wires between electricity poles: three sagging cables from each
//! pole's cross-arm to the next pole's, built as one mesh per chunk.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::terrain::{ChunkCoord, TerrainHeight};

/// Where the wires leave a pole, in its own frame (X along the cross-arm):
/// the tops of the insulators of both pole models.
const ATTACH: [Vec3; 3] = [
    Vec3::new(-0.45, 5.86, 0.115),
    Vec3::new(0.0, 5.86, 0.115),
    Vec3::new(0.45, 5.86, 0.115),
];
/// How far a wire sags at its middle, as a share of its span.
const SAG: f32 = 0.022;
const RADIUS: f32 = 0.02;
/// Lengths along a wire and corners around it.
const STEPS: usize = 12;
const SIDES: usize = 4;

/// The wires starting at the poles on the chunk at `coord`, in coordinates
/// local to its centre, if any.
pub(in crate::terrain) fn wires(height: &TerrainHeight, coord: ChunkCoord) -> Option<Mesh> {
    let roadside = height.roads.roadside(coord.0, height);
    let center = coord.center();
    let top = |at: Vec2, across: Vec2, attach: Vec3| {
        let foot = at - center + across * attach.x + across.perp() * attach.z;
        Vec3::new(foot.x, height.height(at.x, at.y) + attach.y, foot.y)
    };
    let mut cables = Cables::default();
    for pole in roadside.poles.iter() {
        let Some((next, next_across)) = pole.next else {
            continue;
        };
        for attach in ATTACH {
            cables.add(
                top(pole.at, pole.across, attach),
                top(next, next_across, attach),
            );
        }
    }
    (!cables.positions.is_empty()).then(|| cables.mesh())
}

#[derive(Default)]
struct Cables {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Cables {
    /// A thin tube hanging from `a` to `b`.
    fn add(&mut self, a: Vec3, b: Vec3) {
        let sag = SAG * a.distance(b);
        let along = (b - a).normalize_or(Vec3::X);
        let side = along.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = side.cross(along);
        let first = self.positions.len() as u32;
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let middle = a.lerp(b, t) - Vec3::Y * 4.0 * sag * t * (1.0 - t);
            for corner in 0..SIDES {
                let angle = corner as f32 / SIDES as f32 * std::f32::consts::TAU;
                let out = side * angle.cos() + up * angle.sin();
                self.positions.push((middle + out * RADIUS).into());
                self.normals.push(out.into());
            }
        }
        let ring = SIDES as u32;
        for step in 0..STEPS as u32 {
            for corner in 0..ring {
                let next = (corner + 1) % ring;
                let [p, q] = [step, step + 1].map(|s| first + s * ring);
                self.indices.extend([
                    p + corner,
                    q + corner,
                    p + next,
                    p + next,
                    q + corner,
                    q + next,
                ]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
