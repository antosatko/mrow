//! The wires between electricity poles: three sagging cables from each
//! pole's cross-arm to the next pole's, dragged along when a pole falls.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::terrain::{
    ChunkCoord, Fragment, Terrain, TerrainHeight,
    debris::{DEBRIS_LIFETIME, Debris},
};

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

/// The three wires from one pole to the next.
#[derive(Component, Clone, Debug)]
pub(in crate::terrain) struct Span {
    /// Where the two poles stand, which tells them apart.
    feet: [Vec2; 2],
    /// Where the wires meet each pole.
    tops: [[Vec3; 3]; 2],
    /// How long each wire is.
    lengths: [f32; 3],
    /// The centre of the chunk it belongs to, which its mesh is local to.
    origin: Vec3,
}

/// A knocked-over pole, by where it stood. It drags its wires down.
#[derive(Component, Debug)]
pub(in crate::terrain) struct DownedPole(pub Vec2);

/// The spans starting at the poles on the chunk at `coord`, with their
/// meshes, local to its centre.
pub(in crate::terrain) fn wires(height: &TerrainHeight, coord: ChunkCoord) -> Vec<(Mesh, Span)> {
    let center = coord.center();
    let tops = |at: Vec2, across: Vec2| {
        ATTACH.map(|attach| {
            let foot = at + across * attach.x + across.perp() * attach.z;
            Vec3::new(foot.x, height.height(at.x, at.y) + attach.y, foot.y)
        })
    };
    let roadside = height.roads.roadside(coord.0, height);
    let spans = roadside.poles.iter().filter_map(|pole| {
        let (next, next_across) = pole.next?;
        let tops = [tops(pole.at, pole.across), tops(next, next_across)];
        let span = Span {
            feet: [pole.at, next],
            tops,
            lengths: [0, 1, 2].map(|i| {
                // The arc of a shallow parabola.
                tops[0][i].distance(tops[1][i]) * (1.0 + 8.0 / 3.0 * SAG * SAG)
            }),
            origin: Vec3::new(center.x, 0.0, center.y),
        };
        Some((span.mesh(|_| f32::NEG_INFINITY), span))
    });
    spans.collect()
}

impl Span {
    /// Whether an end of it hangs on the pole standing at `foot`.
    pub(in crate::terrain) fn hangs_at(&self, foot: Vec2) -> bool {
        (self.feet.iter()).any(|end| end.distance_squared(foot) < 0.25)
    }

    /// The wires as they hang now, resting on `ground` where they reach it.
    fn mesh(&self, ground: impl Fn(Vec3) -> f32) -> Mesh {
        let mut cables = Cables::default();
        for (i, length) in self.lengths.iter().enumerate() {
            let [a, b] = [self.tops[0][i], self.tops[1][i]];
            let distance = a.distance(b);
            let sag = (0.375 * distance * (length - distance).max(0.0)).sqrt();
            cables.add(a, b, sag, self.origin, &ground);
        }
        cables.mesh()
    }
}

/// Hangs the wires of falling poles from where their cross-arms are now, and
/// lets them fade out with the pole.
pub(in crate::terrain) fn drag_wires(
    terrain: Res<Terrain>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    poles: Query<(&DownedPole, &Transform), Changed<Transform>>,
    mut spans: Query<(Entity, &mut Span, &mut Mesh3d, Has<Debris>)>,
) {
    if poles.is_empty() {
        return;
    }
    for (entity, mut span, mut mesh, loose) in &mut spans {
        let mut moved = false;
        for (pole, place) in &poles {
            for end in 0..2 {
                if span.feet[end].distance_squared(pole.0) < 0.25 {
                    span.tops[end] = ATTACH.map(|attach| place.transform_point(attach));
                    moved = true;
                }
            }
        }
        if !moved {
            continue;
        }
        // A new mesh, since the old one's data went to the GPU.
        mesh.0 = meshes.add(span.mesh(|at| terrain.height.height(at.x, at.z) + RADIUS));
        if !loose {
            commands
                .entity(entity)
                .insert((Fragment, Debris::staying(DEBRIS_LIFETIME)));
        }
    }
}

#[derive(Default)]
struct Cables {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Cables {
    /// A thin tube hanging from `a` to `b`, `sag` lower in the middle but
    /// never under `ground`, relative to `origin`.
    fn add(&mut self, a: Vec3, b: Vec3, sag: f32, origin: Vec3, ground: &impl Fn(Vec3) -> f32) {
        let along = (b - a).normalize_or(Vec3::X);
        let side = along.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = side.cross(along);
        let first = self.positions.len() as u32;
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let mut middle = a.lerp(b, t) - Vec3::Y * 4.0 * sag * t * (1.0 - t);
            middle.y = middle.y.max(ground(middle));
            middle -= origin;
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
