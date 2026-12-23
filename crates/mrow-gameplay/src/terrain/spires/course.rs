//! The sea road's course through the Spires, cut into beats that alternate
//! between squeezing through rock and bursting into open water. Everything
//! else is composed around it. It runs down local Z, from `REACH` to
//! `-REACH`, wandering along X.

use bevy::prelude::*;

use super::noise::{Field, between, lerp};
use crate::terrain::{SplitMix, WATER_LEVEL, smoothstep};

/// Metres between points.
pub(super) const STEP: f32 = 2.0;
/// Half the way across, in metres.
pub(super) const REACH: f32 = 1000.0;
/// Length of the beats that end the course on dry land.
const SHORE: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Beat {
    Shore,
    /// Tight walls on both sides.
    Slot,
    /// Rock arches over the road.
    Arch,
    /// The road is notched into a cliff that hangs over it.
    Gallery,
    /// Open water around one huge pierced stack.
    Lagoon,
    /// A cliff with waterfalls.
    Falls,
    /// The road climbs and crosses between stacks on a tall viaduct.
    Viaduct,
}

impl Beat {
    fn open(self) -> bool {
        matches!(self, Self::Lagoon | Self::Falls | Self::Viaduct)
    }
}

/// A beat and where it runs, in metres along the course.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stretch {
    pub beat: Beat,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Point {
    pub at: Vec2,
    pub y: f32,
    /// Unit vector along the course.
    pub ahead: Vec2,
    /// 0 between tight walls, 1 in open water.
    pub open: f32,
    /// 1 where the road stands on a viaduct.
    pub bridge: f32,
}

impl Point {
    /// The place `away` metres to the side (positive is to the right).
    pub fn beside(&self, away: f32) -> Vec2 {
        self.at + self.ahead.perp() * away
    }
}

/// What a place knows of the road.
#[derive(Clone, Copy, Debug)]
pub(super) struct Near {
    pub distance: f32,
    pub y: f32,
    pub open: f32,
    pub bridge: f32,
}

pub(super) struct Course {
    pub points: Vec<Point>,
    pub stretches: Vec<Stretch>,
    /// The point at each `STEP` of Z, from `-REACH`.
    by_z: Vec<u32>,
}

impl Course {
    pub fn new(seed: u32) -> Self {
        let bend = Field::new(seed.wrapping_add(21));
        let wander = |z: f32| {
            let ease = smoothstep(REACH, REACH - 260.0, z.abs());
            let at = Vec2::new(z, 0.0);
            (bend.flat(at, 430.0, 3.3) * 250.0 + bend.flat(at, 230.0, 9.1) * 44.0) * ease
        };
        // Averaged along the way, so no bend is too tight for speed.
        let line = |z: f32| (-3..=3).map(|k| wander(z + k as f32 * 24.0)).sum::<f32>() / 7.0;
        let mut way = Vec::new();
        let mut z = REACH;
        while z > -REACH {
            let x = line(z);
            way.push(Vec2::new(x, z));
            let slope = line(z - 1.0) - x;
            z -= STEP / (1.0 + slope * slope).sqrt();
        }
        let count = way.len();
        let stretches = beats(seed, count as f32 * STEP);
        let along = |i: usize| i as f32 * STEP;
        let beat_at = |s: f32| {
            (stretches.iter())
                .find(|stretch| s < stretch.to)
                .unwrap_or(&stretches[stretches.len() - 1])
        };
        let mut open: Vec<f32> = (0..count)
            .map(|i| match beat_at(along(i)).beat {
                Beat::Shore => 0.6,
                beat => f32::from(beat.open()),
            })
            .collect();
        average(&mut open, 14);
        let mut height: Vec<f32> = (0..count)
            .map(|i| match beat_at(along(i)).beat {
                Beat::Viaduct => WATER_LEVEL + 23.0,
                Beat::Shore => WATER_LEVEL + 8.0,
                _ => WATER_LEVEL + 4.2 + bend.flat(Vec2::new(along(i), 0.0), 90.0, 17.0) * 1.6,
            })
            .collect();
        average(&mut height, 52);
        average(&mut height, 18);
        let mut bridge: Vec<f32> = (0..count)
            .map(|i| {
                let stretch = beat_at(along(i));
                let share = (along(i) - stretch.from) / (stretch.to - stretch.from);
                let gap = match stretch.beat {
                    Beat::Lagoon => (0.36..0.62).contains(&share),
                    Beat::Falls => (0.3..0.72).contains(&share),
                    Beat::Viaduct => true,
                    _ => false,
                };
                // Or too high for a bank of rock to carry.
                let high = height[i] > WATER_LEVEL + 12.0 && stretch.beat != Beat::Shore;
                f32::from(gap || high)
            })
            .collect();
        average(&mut bridge, 1);
        let points: Vec<Point> = (0..count)
            .map(|i| Point {
                at: way[i],
                y: height[i],
                ahead: (way[(i + 1).min(count - 1)] - way[i.saturating_sub(1)])
                    .normalize_or(Vec2::NEG_Y),
                open: open[i],
                bridge: bridge[i],
            })
            .collect();
        let mut by_z = Vec::new();
        let mut i = count - 1;
        for step in 0..=(2.0 * REACH / STEP) as usize {
            let z = step as f32 * STEP - REACH;
            while i > 0 && points[i].at.y < z {
                i -= 1;
            }
            by_z.push(i as u32);
        }
        Self {
            points,
            stretches,
            by_z,
        }
    }

    fn index_at(&self, z: f32) -> usize {
        let step = ((z + REACH) / STEP).clamp(0.0, (self.by_z.len() - 1) as f32);
        self.by_z[step as usize] as usize
    }

    /// Where the course is at `z`, without looking for its nearest point.
    pub fn x_at(&self, z: f32) -> f32 {
        self.points[self.index_at(z)].at.x
    }

    /// The course nearest to `at`, if within `reach` metres.
    pub fn near(&self, at: Vec2, reach: f32) -> Option<Near> {
        let start = self.index_at(at.y);
        // It leans at most about 50 degrees from Z.
        if (at.x - self.points[start].at.x).abs() > reach * 1.7 + 4.0 {
            return None;
        }
        let mut best = (reach * reach, usize::MAX);
        let mut look = |i: usize| {
            let away = self.points[i].at - at;
            let distance = away.length_squared();
            if distance < best.0 {
                best = (distance, i);
            }
            away.y * away.y <= best.0
        };
        let _ = (start..self.points.len()).all(&mut look);
        let _ = (0..start).rev().all(&mut look);
        if best.1 == usize::MAX {
            return None;
        }
        // On to the exact foot between points, so nothing steps.
        let p = self.points[best.1];
        let along = (at - p.at).dot(p.ahead);
        let next = if along > 0.0 {
            (best.1 + 1).min(self.points.len() - 1)
        } else {
            best.1.saturating_sub(1)
        };
        let q = self.points[next];
        let t = (along.abs() / STEP).clamp(0.0, 1.0);
        Some(Near {
            distance: at.distance(p.at.lerp(q.at, t)),
            y: lerp(p.y, q.y, t),
            open: lerp(p.open, q.open, t),
            bridge: lerp(p.bridge, q.bridge, t),
        })
    }

    /// The point `s` metres along.
    pub fn at(&self, s: f32) -> Point {
        self.points[((s / STEP) as usize).min(self.points.len() - 1)]
    }

    /// The runs of points that stand on viaducts, each a little longer than
    /// its gap so that it rests on the banks.
    pub fn viaducts(&self) -> Vec<(usize, usize)> {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for i in (0..self.points.len()).filter(|&i| self.points[i].bridge > 0.02) {
            match runs.last_mut() {
                Some((_, last)) if *last + 1 >= i => *last = i,
                _ => runs.push((i, i)),
            }
        }
        for (first, last) in &mut runs {
            *first = first.saturating_sub(3);
            *last = (*last + 3).min(self.points.len() - 1);
        }
        runs
    }
}

/// Tight and open beats in turn; which of each comes from the seed, never
/// the same twice running.
fn beats(seed: u32, length: f32) -> Vec<Stretch> {
    const TIGHT: [Beat; 3] = [Beat::Slot, Beat::Arch, Beat::Gallery];
    const OPEN: [Beat; 3] = [Beat::Lagoon, Beat::Falls, Beat::Viaduct];
    let mut rng = SplitMix::new(seed, IVec2::new(71, 5));
    let shore = |from, to| Stretch {
        beat: Beat::Shore,
        from,
        to,
    };
    let mut list = vec![shore(0.0, SHORE)];
    let (mut tight, mut open) = (rng.next() as usize % 3, rng.next() as usize % 3);
    let mut s = SHORE;
    let end = length - SHORE;
    while s < end {
        let (beat, span) = if list.len() % 2 == 1 {
            tight += 1 + usize::from(rng.unit() < 0.3);
            (TIGHT[tight % 3], between(&mut rng, 120.0, 175.0))
        } else {
            open += 1 + usize::from(rng.unit() < 0.2);
            (OPEN[open % 3], between(&mut rng, 200.0, 270.0))
        };
        let to = if end - s - span < 90.0 { end } else { s + span };
        list.push(Stretch { beat, from: s, to });
        s = to;
    }
    list.push(shore(end, length));
    list
}

/// A moving average over `reach` values to each side.
fn average(values: &mut [f32], reach: usize) {
    let mut sums = vec![0.0; values.len() + 1];
    for (i, value) in values.iter().enumerate() {
        sums[i + 1] = sums[i] + value;
    }
    for i in 0..values.len() {
        let (a, b) = (i.saturating_sub(reach), (i + reach + 1).min(values.len()));
        values[i] = (sums[b] - sums[a]) / (b - a) as f32;
    }
}
