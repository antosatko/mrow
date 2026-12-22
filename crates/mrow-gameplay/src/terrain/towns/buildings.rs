//! The buildings of a town as geometry: those on one chunk share a mesh
//! per surface and one collider, so a whole town costs little to draw and to
//! stream. `facades.rs` dresses them, or `plain.rs` where there is no kit.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Town,
    canvas::Surface,
    facades::Facades,
    houses::{Building, Style},
    kit::Kit,
    plain::Painter,
};
use crate::terrain::{CHUNK_SIZE, ChunkCoord, SplitMix};

/// How far walls reach below the lowest ground under them, in metres.
const FOOTING: f32 = 0.8;
pub(super) const STOREY: f32 = 2.9;

/// What a town mesh is drawn with, and from how far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layer {
    /// Everything at once, coloured by vertex.
    Plain,
    /// Walls and roofs, at every distance.
    Shell(Surface),
    /// Windows, doors and the rest, up close.
    Near(Surface),
    /// The same as flat panels, from afar.
    Far(Surface),
}

/// The buildings on one chunk, relative to its centre.
pub(in crate::terrain) struct TownChunk {
    pub(super) meshes: Vec<(Layer, Mesh)>,
    pub(super) collider: Option<Collider>,
}

pub(in crate::terrain) fn town_chunk(
    town: &Town,
    coord: ChunkCoord,
    kit: Option<&Kit>,
) -> Option<TownChunk> {
    let middle = coord.center();
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let offset = town.site.center - middle;
    let mut facades = kit.map(Facades::new);
    let mut paint = Painter::default();
    let mut hulls = Vec::new();
    for building in town.buildings_in(middle - half, middle + half) {
        let grounds = building
            .corners
            .map(|at| town.ground(at + town.site.center));
        let low = grounds.iter().copied().fold(f32::INFINITY, f32::min) - FOOTING;
        let high = grounds.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let form = Form::new(building, offset, low, high);
        let key = (building.center() * 64.0).as_ivec2();
        let mut rng = SplitMix::new(town.site.seed as u32, key);
        match &mut facades {
            Some(facades) => {
                // The door is level with the street, not the garden.
                let step = grounds[0].max(grounds[1]);
                let open = |side: usize| !town.walled(building, side);
                facades.building(building, &form, step, &open, &mut rng);
            }
            None => paint.building(building, &form, &mut rng),
        }
        hulls.extend(Collider::convex_hull(&form.hull()));
    }
    if let Some(facades) = &mut facades {
        let (low, high) = (middle - half, middle + half);
        let ground = |at: Vec2| town.ground(at + town.site.center);
        let (marks, strips) = town.paving_in(low - town.site.center, high - town.site.center);
        for mark in marks {
            facades.mark(&mark, offset, &ground);
        }
        for strip in strips {
            facades.strip(&strip, offset, &ground);
        }
    }
    let meshes = match facades {
        Some(facades) => facades.meshes(),
        None if hulls.is_empty() => Vec::new(),
        None => vec![(Layer::Plain, paint.mesh())],
    };
    if hulls.is_empty() {
        return (!meshes.is_empty()).then_some(TownChunk {
            meshes,
            collider: None,
        });
    }
    let collider = Collider::compound(
        hulls
            .into_iter()
            .map(|hull| (Vec3::ZERO, Quat::IDENTITY, hull))
            .collect(),
    );
    Some(TownChunk {
        meshes,
        collider: Some(collider),
    })
}

/// A building's shape: four walls, and a roof whose ridge may shrink to a
/// point.
pub(super) struct Form {
    /// The corners, wall `i` running from `i` to the next, its inside on
    /// the `perp()` side.
    pub feet: [Vec3; 4],
    /// Height of the highest ground at the walls, and of the eaves.
    pub ground: f32,
    pub eaves: f32,
    /// The ridge's ends, each over the wall before it: over wall 1 and
    /// wall 3, or for a ridge across the street over wall 0 and wall 2.
    pub ridge: Option<[Vec3; 2]>,
    /// Whether the ridge runs along the street.
    pub along: bool,
    /// Whether the roof slopes down to every wall, the ridge stopping short
    /// of the ends.
    pub hipped: bool,
}

impl Form {
    fn new(building: &Building, offset: Vec2, low: f32, high: f32) -> Self {
        let feet = building.corners.map(|at| (at + offset).extend(low).xzy());
        let eaves = high + building.height;
        let size = building.size();
        let along = building.style == Style::OldTown || size.x >= size.y;
        let span = if along { size.y } else { size.x };
        // Every other villa or so.
        let hipped = building.style == Style::Suburb && (building.height * 97.0) as u32 % 5 < 2;
        let ridge = (building.pitch > 0.0).then(|| {
            let top = eaves + building.pitch * span / 2.0;
            let over = |a: usize, b: usize| ((feet[a] + feet[b]) / 2.0).with_y(top);
            let ends = if along {
                [over(1, 2), over(3, 0)]
            } else {
                [over(2, 3), over(0, 1)]
            };
            let middle = (ends[0] + ends[1]) / 2.0;
            if building.style == Style::Tower {
                [middle; 2]
            } else if hipped {
                let short = (span * 0.42 / ends[0].distance(middle)).min(0.8);
                ends.map(|end| end.lerp(middle, short))
            } else {
                ends
            }
        });
        Self {
            feet,
            ground: high,
            eaves,
            ridge,
            along,
            hipped,
        }
    }

    pub fn top(&self, corner: usize) -> Vec3 {
        self.feet[corner % 4].with_y(self.eaves)
    }

    fn hull(&self) -> Vec<Vec3> {
        let mut points: Vec<Vec3> = self.feet.to_vec();
        points.extend((0..4).map(|i| self.top(i)));
        match self.ridge {
            Some([a, b]) if a != b => points.extend([a, b]),
            Some([a, _]) => points.push(a),
            None => {}
        }
        points
    }
}
