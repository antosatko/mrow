//! The land of the Reefs in their frame: a plateau behind a ragged cliff
//! with a headland, a cove whose beach ramps down to the water, and the sea
//! floor falling away. `layout.rs` adds the earth pier, the sea stacks and
//! the lighthouse's level ground on top.

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{WATER_LEVEL, layout::Layout, smoothstep};

/// The plateau's height over the water: least and most, as it follows the
/// land behind it.
const TOP: (f32, f32) = (13.0, 17.5);
/// The highest the plateau is.
pub(super) const BROW: f32 = WATER_LEVEL + TOP.1;
/// How far the cliff's face reaches, from its foot to its brow.
const FACE: f32 = 3.2;
/// Grades of the cove's beach: up from the water, and down under it.
const BEACH_UP: f32 = 0.16;
const BEACH_DOWN: f32 = 0.075;
/// How deep the sea is at the cliff's foot, and out in the open.
const FOOT: f32 = 2.5;
const DEEP: f32 = 15.0;
/// How far out the sea reaches its full depth.
const SHELF: f32 = 220.0;

pub(super) struct Ground {
    noise: Perlin,
    /// Where along the shore the headland juts out, and how far.
    pub head: f32,
    head_out: f32,
    /// Where along the shore the cove is, and how far it bites in.
    pub cove: f32,
    cove_in: f32,
}

impl Ground {
    pub fn new(seed: u32) -> Self {
        let mut rng = super::SplitMix::new(seed, IVec2::new(7, 11));
        let head = (rng.unit() - 0.5) * 220.0;
        // The cove lies to the side of the headland with more room, close by
        // but clear of the lighthouse's level ground.
        let side = if head > 0.0 { -1.0 } else { 1.0 };
        let cove = head + side * (90.0 + rng.unit() * 20.0);
        Self {
            noise: Perlin::new(seed),
            head,
            head_out: 45.0 + rng.unit() * 20.0,
            cove,
            cove_in: 30.0 + rng.unit() * 12.0,
        }
    }

    /// Noise at `p` metres over `scale`, about -1 to 1, from one of a few
    /// layers.
    pub fn n(&self, p: Vec2, scale: f32, layer: f32) -> f32 {
        let q = p / scale;
        self.noise.get([
            f64::from(q.x) + f64::from(layer) * 31.7,
            f64::from(q.y) - f64::from(layer) * 17.3,
        ]) as f32
    }

    /// How far out the shore line is at `x`.
    pub fn coast(&self, x: f32) -> f32 {
        let bump = |middle: f32, wide: f32| (-((x - middle) / wide).powi(2)).exp();
        let p = Vec2::new(x, 0.0);
        7.0 * self.n(p, 60.0, 1.0)
            + 3.0 * self.n(p, 14.0, 2.0)
            + self.head_out * bump(self.head, 46.0)
            - self.cove_in * bump(self.cove, 38.0)
    }

    /// How much of the shore at `x` is the cove's beach, 0 to 1.
    pub fn in_cove(&self, x: f32) -> f32 {
        smoothstep(0.3, 0.8, (-((x - self.cove) / 42.0).powi(2)).exp())
    }

    /// The level ground the lighthouse and its buildings stand on.
    pub fn pad(&self) -> f32 {
        WATER_LEVEL + TOP.0 + 1.0
    }

    /// The sea floor where the shore is `inland` metres away (negative).
    fn sea_floor(&self, p: Vec2, inland: f32) -> f32 {
        WATER_LEVEL - FOOT - (DEEP - FOOT) * smoothstep(0.0, SHELF, -inland)
            + 1.2 * self.n(p, 25.0, 3.0)
    }

    /// The height at `p` in the frame, given the height `land` it would
    /// have without the Reefs.
    pub fn at(&self, p: Vec2, land: f32, layout: &Layout) -> f32 {
        let inland = self.coast(p.x) - p.y;
        let top = land.clamp(WATER_LEVEL + TOP.0, WATER_LEVEL + TOP.1) + 0.8 * self.n(p, 40.0, 4.0);
        // The cliff: a ragged brow, a steep face, rocks fallen at its foot.
        let ragged = 1.6 * self.n(p, 5.0, 5.0) + 0.8 * self.n(p, 2.1, 6.0);
        let edge = inland + ragged;
        let floor = self.sea_floor(p, inland.min(0.0));
        let mut cliff = if edge > 0.0 {
            (WATER_LEVEL - 1.0).lerp(top, smoothstep(0.0, FACE, edge))
        } else {
            floor
        };
        if (-12.0..0.0).contains(&inland) {
            let fallen = 3.0 * self.n(p, 3.0, 7.0).max(0.0) * (1.0 + inland / 12.0);
            cliff = cliff.max(WATER_LEVEL - 1.6 + fallen);
        }
        // The cove: a beach of a gentle grade instead.
        let cove = self.in_cove(p.x);
        let height = if cove > 0.0 {
            let grade = if inland > 0.0 { BEACH_UP } else { BEACH_DOWN };
            let beach = (WATER_LEVEL + 0.3 + inland * grade + 0.25 * self.n(p, 9.0, 8.0))
                .min(top)
                .max(floor);
            cliff.lerp(beach, cove)
        } else {
            cliff
        };
        layout.raise(p, height, self)
    }
}
