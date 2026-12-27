//! Where the props people put up stand (`breakables.rs` has their looks):
//! hay and potatoes on bare fields and farms, and fences around farms' own
//! fields, along roads and treelines, and at rest sites.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use super::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, Site, SiteKind, SplitMix, TerrainHeight,
    breakables::PANEL,
    farmland::{Crop, Field},
    scatter::in_field,
    treelines,
};

/// Spacing of the spots on a field where something may lie, in metres, how
/// far from its spot it lies at most, and how far inside the field.
const SPOTS: f32 = 21.0;
const STRAY: f32 = 3.5;
/// Steepest ground a fence stands on, as rise over run.
const STEEPEST: f32 = 0.45;

/// What lies on a field, if anything, and the share of its spots that hold
/// one.
pub(crate) fn lies_on(field: &Field) -> Option<(PropKind, f32)> {
    match (field.crop, field.mark % 100) {
        (Crop::Stubble, 0..60) => Some((PropKind::Bale, 0.42)),
        (Crop::Stubble, _) => Some((PropKind::Haystack, 0.2)),
        (Crop::Ploughed, 0..60) => Some((PropKind::Potatoes, 0.26)),
        (Crop::Ploughed, 60..85) => Some((PropKind::Haystack, 0.16)),
        _ => None,
    }
}

/// What stands on one chunk.
struct Yard<'a> {
    height: &'a TerrainHeight,
    coord: ChunkCoord,
    props: Vec<PropPlacement>,
}

impl Yard<'_> {
    fn bounds(&self) -> (Vec2, Vec2) {
        let half = Vec2::splat(CHUNK_SIZE / 2.0);
        (self.coord.center() - half, self.coord.center() + half)
    }

    fn holds(&self, at: Vec2) -> bool {
        let (low, high) = self.bounds();
        at.cmpge(low).all() && at.cmplt(high).all()
    }

    /// Stands a prop at `at`, if that is on this chunk.
    fn stand(&mut self, kind: PropKind, at: Vec2, yaw: f32, scale: f32) {
        if !self.holds(at) {
            return;
        }
        let local = at - self.coord.center();
        self.props.push(PropPlacement {
            kind,
            position: Vec3::new(local.x, self.height.height(at.x, at.y), local.y),
            yaw,
            pitch: 0.0,
            scale,
            variant: 0,
        });
    }

    /// Puts up one length of fence from `a` to `b` if its middle is on this
    /// chunk, and the ground is not too steep.
    fn fence(&mut self, a: Vec2, b: Vec2) {
        let middle = a.midpoint(b);
        if !self.holds(middle) {
            return;
        }
        let [from, to] = [a, b].map(|at| self.height.height(at.x, at.y));
        let (along, rise) = (b - a, to - from);
        let length = along.length();
        if length < 0.5 || rise.abs() > STEEPEST * length {
            return;
        }
        let local = middle - self.coord.center();
        self.props.push(PropPlacement {
            kind: PropKind::Fence,
            position: Vec3::new(local.x, (from + to) / 2.0, local.y),
            yaw: (-along.y).atan2(along.x),
            pitch: (rise / length).atan(),
            scale: length.hypot(rise) / PANEL,
            variant: 0,
        });
    }

    /// Fences off the line through `corners`.
    fn fence_along(&mut self, corners: &[Vec2]) {
        for pair in corners.windows(2) {
            let count = (pair[0].distance(pair[1]) / PANEL).round().max(1.0) as usize;
            let post = |i: usize| pair[0].lerp(pair[1], i as f32 / count as f32);
            for i in 0..count {
                self.fence(post(i), post(i + 1));
            }
        }
    }

    fn farm(&mut self, site: &Site) {
        let world = |x: f32, z: f32| {
            site.center + (Quat::from_rotation_y(site.yaw) * Vec3::new(x, 0.0, z)).xz()
        };
        // Around the field, with a gate to the road.
        for side in [-1.0, 1.0] {
            let corners = [
                (4.0, 8.0),
                (34.5, 8.0),
                (34.5, 20.0),
                (20.0, 35.5),
                (0.0, 38.5),
            ];
            self.fence_along(&corners.map(|(x, z)| world(side * x, z)));
        }
        let mut rng = SplitMix::from_key(site.seed ^ 0xBA1E);
        for _ in 0..7 {
            let at = world((rng.unit() - 0.5) * 44.0, 13.0 + rng.unit() * 19.0);
            self.stand(PropKind::Bale, at, rng.unit() * TAU, 1.0);
        }
        // Beside the barn, clear of the yard's middle.
        self.stand(PropKind::Haystack, world(-2.5, -27.0), 0.0, 1.1);
        self.stand(PropKind::Haystack, world(-28.0, -17.0), 2.0, 0.95);
        self.stand(
            PropKind::Potatoes,
            world(13.5, -12.5),
            rng.unit() * TAU,
            1.0,
        );
    }

    /// Hay and potatoes on fields nothing grows on, one kind to a field.
    fn fields(&mut self, seed: u32) {
        let height = self.height;
        let (low, high) = self.bounds();
        if height.farmland_at(self.coord.center()) < 0.3 {
            return;
        }
        let corners = [
            low,
            high,
            Vec2::new(low.x, high.y),
            Vec2::new(high.x, low.y),
        ]
        .map(|at| height.farmland.to_lattice(at));
        let first = corners.into_iter().fold(Vec2::INFINITY, Vec2::min) - STRAY;
        let last = corners.into_iter().fold(Vec2::NEG_INFINITY, Vec2::max) + STRAY;
        let (first, last) = (
            (first / SPOTS).floor().as_ivec2(),
            (last / SPOTS).ceil().as_ivec2(),
        );
        for x in first.x..=last.x {
            for y in first.y..=last.y {
                let spot = IVec2::new(x, y);
                let mut rng = SplitMix::new(seed ^ 0x07A7_0E5, spot);
                let (pick, turn, size) = (rng.unit(), rng.unit(), rng.unit());
                let stray = (Vec2::new(rng.unit(), rng.unit()) - 0.5) * 2.0 * STRAY;
                if pick > 0.42 {
                    continue;
                }
                let at = height.farmland.from_lattice(spot.as_vec2() * SPOTS + stray);
                if !self.holds(at) {
                    continue;
                }
                let field = height.farmland.field(at);
                let Some((kind, share)) = lies_on(&field) else {
                    continue;
                };
                if pick > share
                    || field.cover < 0.95
                    || height.field_at(at).is_none_or(|field| field.cover < 0.95)
                {
                    continue;
                }
                // Bales lie as the baler dropped them, across its rows.
                let yaw = match kind {
                    PropKind::Bale => {
                        (-field.rows.y).atan2(field.rows.x) + FRAC_PI_2 + (turn - 0.5) * 0.5
                    }
                    _ => turn * TAU,
                };
                self.stand(kind, at, yaw, 0.9 + 0.3 * size);
            }
        }
    }

    /// The fences along roads and treelines.
    fn lines(&mut self, seed: u32) {
        let height = self.height;
        for [a, b] in &height.roads.roadside(self.coord.0, height).fences {
            self.fence(*a, *b);
        }
        let (low, high) = self.bounds();
        for [a, b] in treelines::fences_in(height, seed, low, high) {
            let barred = [a, b].into_iter().any(|at| {
                at.length() < 40.0
                    || height.on_site(at, 6.0)
                    || height.on_road(at)
                    || height.near_water(at, 2.5)
                    || in_field(height, at)
            });
            if !barred {
                self.fence(a, b);
            }
        }
    }

    /// Tables, a fence at the edge, and a tree at either end of a rest site.
    fn rests(&mut self) {
        let height = self.height;
        for rest in height.roads.rests(self.coord.0, height).iter() {
            let yaw = rest.yaw();
            let key = rest.middle.x.to_bits() ^ rest.middle.z.to_bits().rotate_left(16);
            let mut rng = SplitMix::from_key(key.into());
            for x in [-9.0, 0.5, 9.0] {
                let at = rest.world(x + rng.unit() * 2.0, 14.0 + rng.unit());
                self.stand(PropKind::Table, at, yaw + (rng.unit() - 0.5) * 0.5, 1.0);
            }
            self.fence_along(&[
                rest.world(-25.0, 14.0),
                rest.world(-25.0, 18.2),
                rest.world(25.0, 18.2),
                rest.world(25.0, 14.0),
            ]);
            for x in [-21.0, 20.0] {
                let at = rest.world(x, 15.2);
                self.stand(PropKind::Tree, at, rng.unit() * TAU, 1.1);
                if let Some(tree) = self.props.last_mut()
                    && tree.kind == PropKind::Tree
                {
                    tree.variant = super::vegetation::Species::any(key) & !super::swamp::DEAD;
                }
            }
        }
    }
}

impl Yard<'_> {
    /// The fences by the lighthouse and the road of the Reefs.
    fn reefs(&mut self) {
        let reef = (self.height.biomes).reef_near(self.coord.center(), CHUNK_SIZE);
        for fence in reef.iter().flat_map(|reef| reef.fences()) {
            self.fence_along(&fence);
        }
    }
}

/// Everything put up on the chunk at `coord`.
pub(super) fn placed(height: &TerrainHeight, seed: u32, coord: ChunkCoord) -> Vec<PropPlacement> {
    let mut yard = Yard {
        height,
        coord,
        props: Vec::new(),
    };
    if let Some(site) = height.site_near(coord.center())
        && site.kind == SiteKind::Farm
    {
        yard.farm(&site);
    }
    yard.fields(seed);
    yard.lines(seed);
    yard.rests();
    yard.reefs();
    yard.props
}
