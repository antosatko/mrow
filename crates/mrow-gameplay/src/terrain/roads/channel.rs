//! Which canals hold water. A canal is dug by many roads, forks and places
//! at once, so each stretch is checked against the finished ground: it has
//! water only if its banks stand above the surface all along and the ground
//! closes both its ends. Otherwise the whole stretch is a dry ditch.

use std::sync::{Arc, PoisonError};

use bevy::prelude::*;

use super::{CELL, RoadMap};
use crate::terrain::TerrainHeight;

/// How far above the water its edges must lie underground, in metres: more
/// than the drawn ground strays from the real one between its points.
const MARGIN: f32 = 0.1;
/// Places checked along each channel.
const CHECKS: usize = 4;

/// A length of canal water: the middle of each end, and the way from there
/// to the water's edge.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
    pub ends: [(Vec3, Vec2); 2],
}

impl Channel {
    /// The middle of the water and the way to its edge, `t` along it.
    fn at(&self, t: f32) -> (Vec3, Vec2) {
        let [a, b] = self.ends;
        (a.0.lerp(b.0, t), a.1.lerp(b.1, t))
    }

    /// Whether the ground covers both its edges all along.
    fn banked(&self, height: &TerrainHeight) -> bool {
        (0..=CHECKS).all(|i| {
            let (middle, half) = self.at(i as f32 / CHECKS as f32);
            [half, -half]
                .iter()
                .all(|half| covered(middle, *half, height))
        })
    }

    /// Height of its water at `point`, if it reaches there.
    fn water(&self, point: Vec2) -> Option<f32> {
        let [a, b] = self.ends.map(|(middle, _)| middle.xz());
        let along = b - a;
        let t = (point - a).dot(along) / along.length_squared().max(1e-3);
        let (middle, half) = self.at(t.clamp(0.0, 1.0));
        // The ends of neighbours meet at an angle, so reach a little past.
        ((-0.1..=1.1).contains(&t) && middle.xz().distance(point) <= half.length())
            .then_some(middle.y)
    }
}

/// Whether the ground `offset` from the water's `middle` lies above it.
fn covered(middle: Vec3, offset: Vec2, height: &TerrainHeight) -> bool {
    let at = middle.xz() + offset;
    height.height(at.x, at.y) > middle.y + MARGIN
}

impl RoadMap {
    /// The canal water whose middle lies in the 64 m cell `cell`.
    pub fn channels(&self, cell: IVec2, height: &TerrainHeight) -> Arc<[Channel]> {
        let known = self.channels.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = known.get(&cell) {
            return found.clone();
        }
        drop(known);
        let dug = &self.roadside(cell, height).canals;
        // Whole stretches stand or fall together, so each is looked at once.
        let mut settled: Vec<Option<bool>> = vec![None; dug.len()];
        for first in 0..dug.len() {
            if settled[first].is_some() {
                continue;
            }
            let (stretch, holds) = self.stretch(cell, first, height);
            for (at, index) in stretch {
                if at == cell {
                    settled[index] = Some(holds);
                }
            }
        }
        let filled = dug
            .iter()
            .zip(settled)
            .filter(|(_, holds)| *holds == Some(true))
            .map(|(channel, _)| *channel)
            .collect();
        self.channels
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(cell)
            .or_insert(filled)
            .clone()
    }

    /// Every channel joined to the one at `index` of `cell`, and whether
    /// they all hold water together.
    fn stretch(
        &self,
        cell: IVec2,
        index: usize,
        height: &TerrainHeight,
    ) -> (Vec<(IVec2, usize)>, bool) {
        let mut found = vec![(cell, index)];
        let mut holds = true;
        let mut next = 0;
        while let Some(&(cell, index)) = found.get(next) {
            next += 1;
            let channel = self.roadside(cell, height).canals[index];
            holds = holds && channel.banked(height);
            for (middle, half) in channel.ends {
                let mut joined = false;
                // A neighbour's middle is only metres from the shared end.
                for (cell, others) in self.around(middle.xz(), height) {
                    for (i, other) in others.canals.iter().enumerate() {
                        let itself = found[next - 1] == (cell, i);
                        let meets = |end: &(Vec3, Vec2)| end.0.distance_squared(middle) < 0.1;
                        if itself || !other.ends.iter().any(meets) {
                            continue;
                        }
                        joined = true;
                        if !found.contains(&(cell, i)) {
                            found.push((cell, i));
                        }
                    }
                }
                let closed = || {
                    let offsets = [-1.0, -0.5, 0.0, 0.5, 1.0];
                    offsets
                        .iter()
                        .all(|share| covered(middle, half * *share, height))
                };
                holds = holds && (joined || closed());
            }
        }
        (found, holds)
    }

    /// What lines the roads in the cells within a few metres of `point`.
    fn around(&self, point: Vec2, height: &TerrainHeight) -> Vec<(IVec2, Arc<super::Roadside>)> {
        cells_around(point)
            .map(|cell| (cell, self.roadside(cell, height)))
            .collect()
    }

    /// Height of the canal water at `point`, if there is any.
    pub fn canal_water(&self, point: Vec2, height: &TerrainHeight) -> Option<f32> {
        self.sample(point, height)?
            .canal
            .filter(|canal| canal.bank() > 0.0)?;
        cells_around(point)
            .flat_map(|cell| self.channels(cell, height).to_vec())
            .find_map(|channel| channel.water(point))
    }
}

/// The cells within `REACH` metres of `point`.
fn cells_around(point: Vec2) -> impl Iterator<Item = IVec2> {
    const REACH: f32 = 5.0;
    let low = ((point - REACH) / CELL).floor().as_ivec2();
    let high = ((point + REACH) / CELL).floor().as_ivec2();
    (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |z| IVec2::new(x, z)))
}
