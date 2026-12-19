//! The ground a town stands on: the natural land around it smoothed
//! until streets can run over it, with a hill raised under the old town.

use bevy::prelude::*;

use super::{Layout, REACH, outline::QUAY_FLAT};
use crate::terrain::{SNOW_LINE, WATER_LEVEL, sites::PAD_BLEND, smoothstep};

/// Spacing of the stored heights, in metres.
const CELL: f32 = 12.0;
/// Half width of the smoothing window, in cells, and the least and most
/// often it runs.
const WINDOW: usize = 4;
const PASSES: (usize, usize) = (3, 12);
/// Most smoothing may move the rim off the natural land, in metres.
const MAX_STEP: f32 = 9.0;
/// Least height of the hill (`TownKind::hill`) where the land leaves room under the snow.
const LOWEST_HILL: f32 = 6.0;
/// Width of the hill, as a share of the town's radius.
const HILL_WIDTH: f32 = 0.3;
/// Steepest the smoothed land may be before the hill is raised on it.
const MAX_SLOPE: f32 = 0.14;

/// Heights on a grid centred on the town.
pub(super) struct Land {
    side: usize,
    heights: Vec<f32>,
}

impl Land {
    /// The land in the town's outline and the blend around it; `None` where
    /// it is too rough or high. `natural` gives the height at a point relative to the centre.
    pub fn new(layout: &Layout, natural: impl Fn(Vec2) -> f32) -> Option<Self> {
        // A margin for the smoothing window and the curve's outer points.
        let half = ((REACH + PAD_BLEND) / CELL).ceil() as usize + WINDOW + 2;
        let side = 2 * half + 1;
        let mut land = Self {
            side,
            heights: Vec::new(),
        };
        land.heights = (0..side * side).map(|i| natural(land.at(i))).collect();
        let natural_heights = land.heights.clone();
        let within: Vec<usize> = (0..side * side)
            .filter(|&i| {
                let at = land.at(i);
                at.length() < layout.outline.reach(at)
            })
            .collect();
        let rim: Vec<(Vec2, f32)> = (layout.outline.line().into_iter())
            .map(|at| (at, land.height(at)))
            .collect();
        // Rough land takes more smoothing, as long as its rim stays near
        // the land around it.
        let mut passes = 0;
        while passes < PASSES.0 || land.steepest(&within) > MAX_SLOPE {
            let off = |(at, natural): &(Vec2, f32)| (land.height(*at) - natural).abs() > MAX_STEP;
            if passes == PASSES.1 || rim.iter().any(off) {
                return None;
            }
            land.smooth();
            passes += 1;
        }
        // Smoothing pulls a quay down toward the riverbed beside it; it
        // stays at least as high as the dry bank it stands on.
        for i in 0..side * side {
            let at = land.at(i);
            let beyond = at.length() - layout.outline.reach(at);
            let quay = layout.outline.quay(at)
                * smoothstep(-60.0, -30.0, beyond)
                * smoothstep(QUAY_FLAT + 6.0, QUAY_FLAT, beyond);
            if quay > 0.0 {
                let floor = natural_heights[i];
                let raised = land.heights[i].max(floor);
                land.heights[i] += (raised - land.heights[i]) * quay;
            }
        }
        let low = (within.iter())
            .map(|&i| land.heights[i])
            .fold(f32::INFINITY, f32::min);
        let room = SNOW_LINE - 22.0 - land.height(Vec2::ZERO);
        if low < WATER_LEVEL + 3.0 || room < LOWEST_HILL {
            return None;
        }
        let width = layout.radius * HILL_WIDTH;
        for i in 0..side * side {
            let far = land.at(i).length() / width;
            land.heights[i] += layout.kind.hill().min(room) * (-far * far / 2.0).exp();
        }
        Some(land)
    }

    /// The steepest slope at the grid points `within`.
    fn steepest(&self, within: &[usize]) -> f32 {
        let h = &self.heights;
        let slope = |&i: &usize| {
            Vec2::new(h[i + 1] - h[i - 1], h[i + self.side] - h[i - self.side]).length()
                / (2.0 * CELL)
        };
        within.iter().map(slope).fold(0.0, f32::max)
    }

    fn at(&self, index: usize) -> Vec2 {
        let half = (self.side / 2) as f32;
        (Vec2::new((index % self.side) as f32, (index / self.side) as f32) - half) * CELL
    }

    /// One pass of a box average, along each axis in turn.
    fn smooth(&mut self) {
        let side = self.side;
        for step in [1, side] {
            let across = side + 1 - step;
            let old = self.heights.clone();
            for line in 0..side {
                for k in 0..side {
                    let (low, high) = (k.saturating_sub(WINDOW), (k + WINDOW).min(side - 1));
                    let sum: f32 = (low..=high).map(|k| old[line * across + k * step]).sum();
                    self.heights[line * across + k * step] = sum / (high - low + 1) as f32;
                }
            }
        }
    }

    /// The height at a point relative to the centre: a cubic B-spline
    /// through the grid, so the ground has no creases.
    pub fn height(&self, at: Vec2) -> f32 {
        let p = at / CELL + (self.side / 2) as f32;
        let p = p.clamp(Vec2::ONE, Vec2::splat(self.side as f32 - 2.01));
        let cell = p.floor();
        let weights = |t: f32| {
            let (t2, t3) = (t * t, t * t * t);
            [
                (1.0 - 3.0 * t + 3.0 * t2 - t3) / 6.0,
                (4.0 - 6.0 * t2 + 3.0 * t3) / 6.0,
                (1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) / 6.0,
                t3 / 6.0,
            ]
        };
        let (wx, wz) = (weights(p.x - cell.x), weights(p.y - cell.y));
        let first = (cell.y as usize - 1) * self.side + cell.x as usize - 1;
        wz.iter()
            .enumerate()
            .map(|(z, wz)| {
                let row = first + z * self.side;
                let sum: f32 = wx
                    .iter()
                    .zip(&self.heights[row..])
                    .map(|(w, h)| w * h)
                    .sum();
                wz * sum
            })
            .sum()
    }

    /// The uphill gradient at a point relative to the centre.
    pub fn gradient(&self, at: Vec2) -> Vec2 {
        let step = |d: Vec2| self.height(at + d) - self.height(at - d);
        Vec2::new(step(Vec2::X * 6.0), step(Vec2::Y * 6.0)) / 12.0
    }
}
