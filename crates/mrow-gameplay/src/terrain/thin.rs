//! What is made of the leaves and branches of tree and bush models as they
//! load: thicker crowns, and a middle level of detail: branches with fewer sides and rings, and fewer but larger
//! leaves, so that a crown stays as dense from some way off.

use std::ops::Range;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

use super::scatter::SplitMix;

/// The share of leaves kept, and how much larger each is drawn. Fully making
/// up for those gone would take 1 / sqrt(KEPT); as leaves hide one another,
/// less will do.
const KEPT: f32 = 0.4;
const LARGER: f32 = 1.45;
/// Of a plant with more branches than this, the thinnest quarter goes.
const MANY: usize = 40;
/// Below this many separate pieces, or above this many vertices in one, a
/// mesh is not made of leaf cards.
const FEWEST_LEAVES: usize = 50;
const LARGEST_LEAF: usize = 16;

/// Extra leaves a tree gets, as a share of those its model has.
const THICKER: f32 = 0.7;

/// Thickens the crown whose leaves are `mesh`: a share of its cards gets a
/// copy, turned about the stem so that it still grows from the same twig.
/// Other meshes, and willows with their curtains, stay as they are.
pub(super) fn thicken(mesh: &mut Mesh) {
    let Some(extra) = extra_leaves(mesh) else {
        return;
    };
    if let Err(error) = mesh.merge(&extra) {
        warn!("Could not thicken a crown: {error}");
    }
}

fn extra_leaves(mesh: &Mesh) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let VertexAttributeValues::Float32x2(uvs) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)? else {
        return None;
    };
    let indices = indices(mesh)?;
    let cards = pieces(positions.len(), &indices);
    if cards.len() < FEWEST_LEAVES || cards.iter().any(|card| card.len() != 4) {
        return None;
    }
    let mut picked = Picked::default();
    let mut places = Vec::new();
    let mut moved = vec![None; positions.len()];
    let mut rng = SplitMix::from_key(!(cards.len() as u64));
    for card in cards {
        if rng.unit() >= THICKER {
            continue;
        }
        // The picture's lower edge, where its twig comes in.
        let foot = card.clone().filter(|&at| uvs[at][1] > 0.5);
        let stem = foot.map(|at| Vec3::from(positions[at])).sum::<Vec3>() / 2.0;
        // Never near the leaf itself or its back, where it would hide.
        let turn = Quat::from_rotation_y(1.0 + rng.unit() * 1.1)
            * Quat::from_rotation_x((rng.unit() - 0.5) * 0.7);
        for at in card {
            moved[at] = Some(picked.vertices.len() as u32);
            picked.vertices.push(at);
            places.push((stem + turn * (Vec3::from(positions[at]) - stem)).to_array());
        }
    }
    picked.keep_triangles(&indices, &moved);
    Some(
        picked
            .of(mesh)?
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places),
    )
}

/// Which vertices of the old mesh the new one takes, and its triangles.
#[derive(Default)]
struct Picked {
    vertices: Vec<usize>,
    triangles: Vec<u32>,
}

/// A lighter copy of the leaves `mesh`, or `None` if it is not made of
/// separate cards.
pub(super) fn leaves(mesh: &Mesh) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let indices = indices(mesh)?;
    let cards = pieces(positions.len(), &indices);
    if cards.len() < FEWEST_LEAVES || cards.iter().any(|card| card.len() > LARGEST_LEAF) {
        return None;
    }
    let mut picked = Picked::default();
    let mut places = Vec::new();
    let mut moved = vec![None; positions.len()];
    // Any order will do as long as it does not follow the branches.
    let mut rng = SplitMix::from_key(cards.len() as u64);
    for card in cards {
        if rng.unit() >= KEPT {
            continue;
        }
        let middle = middle(positions, card.clone());
        for at in card {
            moved[at] = Some(picked.vertices.len() as u32);
            picked.vertices.push(at);
            places.push((middle + (Vec3::from(positions[at]) - middle) * LARGER).to_array());
        }
    }
    picked.keep_triangles(&indices, &moved);
    Some(
        picked
            .of(mesh)?
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places),
    )
}

/// A tube around a branch: rings of vertices one after the other, the last of
/// each in the same place as its first.
struct Tube {
    first: usize,
    sides: usize,
    rings: usize,
    radius: f32,
}

/// A lighter copy of the bark `mesh`, or `None` if it is not made of tubes.
pub(super) fn bark(mesh: &Mesh) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let at = |index: usize| Vec3::from(positions[index]);
    let mut tubes = pieces(positions.len(), &indices(mesh)?)
        .into_iter()
        .map(|piece| {
            let first = piece.start;
            let sides = (3..piece.len()).find(|n| at(first).distance(at(first + n)) < 1e-5)?;
            let rings = piece.len() / (sides + 1);
            (rings > 1 && piece.len() == rings * (sides + 1)).then(|| Tube {
                first,
                sides,
                rings,
                radius: at(first).distance(middle(positions, first..first + sides)),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    tubes.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    if tubes.len() > MANY {
        tubes.truncate(tubes.len() * 3 / 4);
    }
    let mut picked = Picked::default();
    for (rank, tube) in tubes.iter().enumerate() {
        // The first is the trunk, which stands alone against the sky.
        let (sides, spans) = if rank == 0 {
            (tube.sides, tube.rings.div_ceil(2))
        } else {
            (tube.sides.div_ceil(2).max(3), (tube.rings + 1) / 4)
        };
        let spans = spans.clamp(1, tube.rings - 1);
        let base = picked.vertices.len();
        for ring in 0..=spans {
            let ring = ring * (tube.rings - 1) / spans;
            picked.vertices.extend(
                (0..=sides)
                    .map(|side| tube.first + ring * (tube.sides + 1) + side * tube.sides / sides),
            );
        }
        for corner in
            (0..spans).flat_map(|ring| (0..sides).map(move |side| base + ring * (sides + 1) + side))
        {
            let above = corner + sides + 1;
            for mut triangle in [[corner, corner + 1, above], [corner + 1, above + 1, above]] {
                let [a, b, c] = triangle.map(|index| picked.vertices[index]);
                let faces = (at(b) - at(a)).cross(at(c) - at(a));
                let out: Vec3 = [a, b, c]
                    .map(|index| Vec3::from(normals[index]))
                    .iter()
                    .sum();
                if faces.dot(out) < 0.0 {
                    triangle.swap(1, 2);
                }
                picked.triangles.extend(triangle.map(|index| index as u32));
            }
        }
    }
    picked.of(mesh)
}

impl Picked {
    /// Takes the triangles whose corners all have a new place in `moved`.
    fn keep_triangles(&mut self, indices: &[usize], moved: &[Option<u32>]) {
        for corners in indices.chunks_exact(3) {
            if let [Some(a), Some(b), Some(c)] =
                [corners[0], corners[1], corners[2]].map(|at| moved[at])
            {
                self.triangles.extend([a, b, c]);
            }
        }
    }

    /// The new mesh, with every attribute `mesh` has.
    fn of(self, mesh: &Mesh) -> Option<Mesh> {
        let mut new = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        for (attribute, values) in mesh.attributes() {
            let values = match values {
                VertexAttributeValues::Float32x2(values) => {
                    VertexAttributeValues::Float32x2(self.take(values))
                }
                VertexAttributeValues::Float32x3(values) => {
                    VertexAttributeValues::Float32x3(self.take(values))
                }
                VertexAttributeValues::Float32x4(values) => {
                    VertexAttributeValues::Float32x4(self.take(values))
                }
                _ => return None,
            };
            new.insert_attribute(*attribute, values);
        }
        new.insert_indices(Indices::U32(self.triangles));
        Some(new)
    }

    fn take<T: Copy>(&self, values: &[T]) -> Vec<T> {
        self.vertices.iter().map(|&at| values[at]).collect()
    }
}

fn indices(mesh: &Mesh) -> Option<Vec<usize>> {
    Some(mesh.indices()?.iter().collect())
}

/// The runs of vertices that no triangle joins to others.
pub(super) fn pieces(count: usize, indices: &[usize]) -> Vec<Range<usize>> {
    // How far the triangles that start at each vertex reach.
    let mut ends: Vec<usize> = (0..count).collect();
    for corners in indices.chunks_exact(3) {
        let low = corners[0].min(corners[1]).min(corners[2]);
        let high = corners[0].max(corners[1]).max(corners[2]);
        ends[low] = ends[low].max(high);
    }
    let mut pieces = Vec::new();
    let (mut start, mut reach) = (0, 0);
    for (at, &end) in ends.iter().enumerate() {
        if at > reach {
            pieces.push(start..at);
            start = at;
        }
        reach = reach.max(end);
    }
    if count > 0 {
        pieces.push(start..count);
    }
    pieces
}

fn middle(positions: &[[f32; 3]], of: Range<usize>) -> Vec3 {
    let count = of.len() as f32;
    positions[of].iter().copied().map(Vec3::from).sum::<Vec3>() / count
}
