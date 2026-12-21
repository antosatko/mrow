//! A pointwise erosion filter: branching gullies cut into slopes, evaluated
//! at any point on its own, so chunks still generate in any order. Each
//! octave lays stripes that run downhill (along the slope's gradient) and
//! blends the stripes of neighbouring cells, so they join into continuous
//! gullies; the next, finer octave follows the slope the previous one left,
//! so small gullies branch off the sides of large ones. Gullies scale with
//! the slope, keep the ground's average height, and leave flat ground
//! alone. The idea follows
//! Rune Skovbo Johansen's erosion filter (2026); this is an independent
//! implementation.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::smoothstep;

/// Cell size of the coarsest octave, in metres.
const BASE_CELL: f32 = 110.0;
const OCTAVES: usize = 4;
/// Gully depth per metre of cell size and unit of slope.
const DEPTH: f32 = 0.12;

/// Squared distance (in cells) past which a cell's stripes have no weight:
/// where `exp(-2 d) < 0.011`.
const NO_WEIGHT: f32 = 2.256;

pub struct Erosion {
    seed: u32,
}

impl Erosion {
    pub fn new(seed: u32) -> Self {
        Self { seed }
    }

    /// How much the gullies lower the ground at `point`, where the eroded
    /// surface has gradient `gradient` (rise per metre along X and Z).
    /// `strength` fades the filter out (`0..=1`), as along river floors.
    pub fn cut(&self, point: Vec2, gradient: Vec2, strength: f32) -> f32 {
        let mut gradient = gradient;
        let mut cell = BASE_CELL;
        let mut total = 0.0;
        for octave in 0..OCTAVES {
            let slope = gradient.length();
            if slope < 1e-4 || strength <= 0.0 {
                break;
            }
            let downhill = gradient / slope;
            let across = downhill.perp();
            let (wave, phase_slope) = self.stripes(point / cell, across, octave as u32);
            // The finest gullies are shallow, so slopes stay drivable at
            // speed.
            let fine = if octave + 1 == OCTAVES { 0.35 } else { 1.0 };
            let depth =
                cell * DEPTH * fine * slope.min(1.2) * smoothstep(0.02, 0.25, slope) * strength;
            // Gullies cut and the ridges between them rise by as much, so
            // the filter leaves the ground's average height alone and
            // fading it out (along water) leaves no step.
            total += wave * 0.5 * depth;
            // The gully walls tilt the slope across the stripes; finer
            // gullies run down those walls.
            gradient += across * (-phase_slope * TAU / cell * 0.5 * depth);
            cell *= 0.47;
        }
        total
    }

    /// Stripes across `across` through cell-space point `p`: the blended
    /// cosine (the height wave, `-1..=1`) and sine (its slope) of the
    /// stripes of the 4×4 nearest cells, each with its own pivot.
    fn stripes(&self, p: Vec2, across: Vec2, octave: u32) -> (f32, f32) {
        let base = p.floor();
        let mut sum = Vec2::ZERO;
        let mut weights = 0.0;
        for i in -1..=2 {
            for j in -1..=2 {
                let cell = base + Vec2::new(i as f32, j as f32);
                let pivot = cell + Vec2::splat(0.5) + self.jitter(cell, octave) * 0.5;
                let offset = p - pivot;
                let distance = offset.length_squared();
                // About half the cells are too far to have any weight.
                if distance > NO_WEIGHT {
                    continue;
                }
                let weight = ((-2.0 * distance).exp() - 0.011).max(0.0);
                let phase = offset.dot(across) * TAU;
                sum += Vec2::new(phase.cos(), phase.sin()) * weight;
                weights += weight;
            }
        }
        if weights <= 0.0 {
            return (0.0, 0.0);
        }
        // Blended unaligned waves shrink; partly renormalise so gullies keep
        // their depth without the loops a full normalisation makes.
        let sum = sum / weights;
        let scale = 1.0 / sum.length().max(0.5);
        (
            (sum.x * scale).clamp(-1.0, 1.0),
            (sum.y * scale).clamp(-1.0, 1.0),
        )
    }

    /// A cell's pivot offset in `-1..=1` on each axis.
    fn jitter(&self, cell: Vec2, octave: u32) -> Vec2 {
        let h = hash(
            cell.x as i32,
            cell.y as i32,
            self.seed ^ octave.wrapping_mul(0x9E37_79B9),
        );
        Vec2::new(
            (h & 0xFFFF) as f32 / 32767.5 - 1.0,
            (h >> 16) as f32 / 32767.5 - 1.0,
        )
    }
}

/// Integer hash of a lattice point.
fn hash(x: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (z as u32).wrapping_mul(0xD816_3841)
        ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
