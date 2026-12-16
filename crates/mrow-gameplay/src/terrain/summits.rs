//! Forecast stations: which mountain peaks carry one. Each square cell of
//! the world has its highest peak checked, and most of those on big
//! mountains get a station; the height field levels a small pad for it, and
//! `roads/climb.rs` lays a road up to it. Pure functions
//! of the seed, with each cell's answer cached.

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, PoisonError, RwLock},
};

use bevy::prelude::*;

use super::{
    height::smoothstep,
    scatter::SplitMix,
    sites::{Site, SiteKind},
};

/// Side of the cell that holds at most one station, in metres.
pub const CELL: f32 = 1400.0;
/// Chance that a peak tall enough has a station.
const CHANCE: f32 = 0.85;
/// Only big mountains have one: this high, and this far above the land
/// `AROUND` metres from the peak, on average.
const MIN_PEAK: f32 = 78.0;
const MIN_RISE: f32 = 48.0;
const AROUND: f32 = 400.0;
/// Width of the blend from the pad back to the mountain.
const BLEND: f32 = 24.0;
/// How far the pad is cut below the peak.
const CUT: f32 = 1.0;
/// Spacing of the first look over a cell, in metres.
const STEP: f32 = 70.0;
/// Peaks keep this far inside their cell, so a point only ever looks at its
/// own.
const MARGIN: f32 = SiteKind::Station.radius() + BLEND + 5.0;

/// A cell's answer, worked out by whichever task asks first. Reading the
/// height of a peak can take a second, so the others wait for it.
type Answer = Arc<OnceLock<Option<Site>>>;

pub struct SummitMap {
    seed: u32,
    checked: RwLock<HashMap<IVec2, Answer>>,
}

impl SummitMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            checked: RwLock::default(),
        }
    }

    pub fn cell_of(world: Vec2) -> IVec2 {
        (world / CELL).floor().as_ivec2()
    }

    /// The station in `cell`, if it has one. `broad` is the rough shape of
    /// the land and `raw` its natural height.
    pub(super) fn in_cell(
        &self,
        cell: IVec2,
        broad: impl Fn(Vec2) -> f32,
        raw: impl Fn(Vec2) -> f32,
    ) -> Option<Site> {
        let mut rng = SplitMix::new(self.seed ^ 0x0057_A710, cell);
        if rng.unit() >= CHANCE {
            return None;
        }
        let known = self
            .checked
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cell)
            .cloned();
        let answer = known.unwrap_or_else(|| {
            let mut checked = self.checked.write().unwrap_or_else(PoisonError::into_inner);
            checked.entry(cell).or_default().clone()
        });
        *answer.get_or_init(|| {
            let (center, height) = peak(cell, &broad, &raw)?;
            // Its open side, where its road leaves, faces the gentlest way
            // down: along a ridge.
            let (_, gentlest) = (0..16)
                .map(|i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8))
                .map(|out| (raw(center + out * 45.0) + raw(center + out * 25.0), out))
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some(Site {
                kind: SiteKind::Station,
                center,
                ground: height - CUT,
                yaw: gentlest.x.atan2(gentlest.y),
                seed: rng.next(),
                shop: center,
            })
        })
    }
}

/// `height` at `world` with the pad of `station` levelled in.
pub(super) fn level(station: &Site, world: Vec2, height: f32) -> f32 {
    let r = station.radius();
    let blend = smoothstep(r, r + BLEND, world.distance(station.center));
    station.ground + (height - station.ground) * blend
}

/// The highest peak in `cell`: its highest point on a coarse grid, then
/// uphill from there. Land that still rises at the cell's edge is the side
/// of a neighbour's mountain, not a peak.
fn peak(
    cell: IVec2,
    broad: impl Fn(Vec2) -> f32,
    raw: impl Fn(Vec2) -> f32,
) -> Option<(Vec2, f32)> {
    let low = cell.as_vec2() * CELL + MARGIN;
    let high = (cell + 1).as_vec2() * CELL - MARGIN;
    let count = ((high.x - low.x) / STEP) as i32;
    let (rough, start) = (0..=count)
        .flat_map(|x| (0..=count).map(move |z| low + IVec2::new(x, z).as_vec2() * STEP))
        .map(|at| (broad(at), at))
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    if rough < MIN_PEAK - 12.0 {
        return None;
    }
    let mut best = (raw(start), start);
    for step in [32.0, 14.0, 6.0, 2.5] {
        for _ in 0..12 {
            let next = (0..8)
                .map(|i| best.1 + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * step)
                .map(|at| (raw(at), at))
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            if next.0 <= best.0 {
                break;
            }
            if next.1.cmplt(low).any() || next.1.cmpgt(high).any() {
                return None;
            }
            best = next;
        }
    }
    if best.0 < MIN_PEAK {
        return None;
    }
    let around = (0..24)
        .map(|i| best.1 + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0) * AROUND)
        .map(&broad)
        .sum::<f32>()
        / 24.0;
    (best.0 - around >= MIN_RISE).then_some((best.1, best.0))
}
