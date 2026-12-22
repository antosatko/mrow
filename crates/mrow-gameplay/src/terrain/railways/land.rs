//! What the searches for lines know of the land: samples on one lattice all
//! of them share, taken a square at a time and kept.

use std::sync::Arc;

use bevy::prelude::*;

use super::OVER_WATER;
use crate::terrain::{
    SiteMap, SummitMap, TerrainHeight, WATER_LEVEL, once_map::OnceMap, sites::PAD_BLEND,
};

/// Lattice spacing, in metres.
pub(super) const STEP: f32 = 32.0;
/// Lattice points along a square.
const SIDE: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lie {
    Open,
    /// In a river, which takes a bridge.
    River,
    /// Under a lake or the sea.
    Water,
    /// A place is on it.
    Built,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    /// The height a line would best lie at.
    pub ground: f32,
    pub lie: Lie,
}

#[derive(Default)]
pub(super) struct Lattice(OnceMap<IVec2, Arc<[Spot]>>);

pub(super) fn point_of(at: IVec2) -> Vec2 {
    at.as_vec2() * STEP
}

/// The lattice as one search sees it: a square is looked up only when the
/// search steps into another.
pub(super) struct View<'a> {
    lattice: &'a Lattice,
    height: &'a TerrainHeight,
    first: IVec2,
    across: i32,
    squares: Vec<Option<Arc<[Spot]>>>,
}

impl<'a> View<'a> {
    /// Of the lattice points from `low` to `high`.
    pub fn new(lattice: &'a Lattice, height: &'a TerrainHeight, low: IVec2, high: IVec2) -> Self {
        let first = low.div_euclid(IVec2::splat(SIDE));
        let size = high.div_euclid(IVec2::splat(SIDE)) - first + 1;
        Self {
            lattice,
            height,
            first,
            across: size.x,
            squares: vec![None; (size.x * size.y) as usize],
        }
    }

    pub fn at(&mut self, at: IVec2) -> Spot {
        let square = at.div_euclid(IVec2::splat(SIDE));
        let slot = square - self.first;
        let spots =
            self.squares[(slot.y * self.across + slot.x) as usize].get_or_insert_with(|| {
                (self.lattice.0).get_or_init(square, || survey(square, self.height))
            });
        let within = at - square * SIDE;
        spots[(within.y * SIDE + within.x) as usize]
    }
}

fn survey(square: IVec2, height: &TerrainHeight) -> Arc<[Spot]> {
    let low = point_of(square * SIDE);
    let first = SiteMap::region_of(low - 200.0);
    let last = SiteMap::region_of(low + STEP * SIDE as f32 + 200.0);
    let pads: Vec<_> = (first.x..=last.x)
        .flat_map(|x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
        .filter_map(|region| height.standing(region))
        .collect();
    (0..SIDE * SIDE)
        .map(|i| {
            let at = low + IVec2::new(i % SIDE, i / SIDE).as_vec2() * STEP;
            let (ground, _) = height.route_base(at);
            let water = height.water(at);
            if ground < WATER_LEVEL + 1.0 || water.lake < 20.0 {
                let surface = water.water_surface().unwrap_or(WATER_LEVEL);
                return Spot {
                    ground: surface.max(WATER_LEVEL) + OVER_WATER,
                    lie: Lie::Water,
                };
            }
            // Towns see to their own ground below.
            let on_pad = pads.iter().any(|site| {
                site.radius() < 200.0 && site.center.distance(at) < site.radius() + PAD_BLEND + 20.0
            });
            let built = on_pad
                || at.length() < 160.0
                || height.town_near(at).is_some()
                || (height.station_in_cell(SummitMap::cell_of(at)))
                    .is_some_and(|site| site.center.distance(at) < 120.0);
            if built {
                Spot {
                    ground,
                    lie: Lie::Built,
                }
            } else if water.outside < 4.0 {
                Spot {
                    ground: ground.max(water.surface + OVER_WATER),
                    lie: Lie::River,
                }
            } else {
                Spot {
                    ground,
                    lie: Lie::Open,
                }
            }
        })
        .collect()
}
