//! A lake: water at one level over the lattice cells of a hollow. Its shore
//! is the contour of the land at that level, kept as a field of distances
//! to it so any point finds how far it is from the water.

use bevy::prelude::*;

use super::drainage::{GRID, View, point_of};

/// Cells of land around a lake its field covers.
const MARGIN: i32 = 11;

#[derive(Clone, Debug, PartialEq)]
pub struct Lake {
    /// Height of the water's surface.
    pub level: f32,
    /// Middle of the water.
    pub center: Vec2,
    /// Area of the water, in square metres.
    pub area: f32,
    /// The field's first cell and its cells each way.
    corner: IVec2,
    size: IVec2,
    /// Distance to the shore at each cell, negative in the water.
    field: Vec<f32>,
}

impl Lake {
    /// The lake over `cells`, which lie below `level`.
    pub(super) fn over(cells: &[IVec2], level: f32, view: &mut View) -> Self {
        let low = cells.iter().copied().fold(IVec2::MAX, IVec2::min) - MARGIN;
        let high = cells.iter().copied().fold(IVec2::MIN, IVec2::max) + MARGIN;
        let size = high - low + 1;
        let index = |cell: IVec2| ((cell.y - low.y) * size.x + cell.x - low.x) as usize;
        let mut wet = vec![false; (size.x * size.y) as usize];
        for &cell in cells {
            wet[index(cell)] = true;
        }
        let grid = |i: i32| low + IVec2::new(i % size.x, i / size.x);
        // How far each cell lies above the water, cut short so that a cliff
        // or a hole beside it does not drag the shore along.
        let above: Vec<f32> = (0..size.x * size.y)
            .map(|i| {
                let above = view.height(grid(i)) - level;
                if wet[i as usize] {
                    above.clamp(-1.5, -0.05)
                } else {
                    above.clamp(0.25, 1.5)
                }
            })
            .collect();
        // The shore: points where the lattice's edges cross the level, and
        // the lines between those of one square.
        let mut shore = Vec::new();
        for z in low.y..high.y {
            for x in low.x..high.x {
                let corners =
                    [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| IVec2::new(x + i, z + j));
                let mut cross = [Vec2::ZERO; 4];
                let mut count = 0;
                for i in 0..4 {
                    let (a, b) = (corners[i], corners[(i + 1) % 4]);
                    let (h, k) = (above[index(a)], above[index(b)]);
                    if (h < 0.0) != (k < 0.0) {
                        cross[count] = point_of(a).lerp(point_of(b), h / (h - k));
                        count += 1;
                    }
                }
                shore.extend((0..count / 2).map(|i| (cross[i * 2], cross[i * 2 + 1])));
            }
        }
        let field = (0..size.x * size.y)
            .map(|i| {
                let at = point_of(grid(i));
                let near = (shore.iter())
                    .map(|&(a, b)| {
                        let along = b - a;
                        let t = (at - a).dot(along) / along.length_squared().max(1e-6);
                        at.distance_squared(a + along * t.clamp(0.0, 1.0))
                    })
                    .fold(f32::INFINITY, f32::min)
                    .sqrt();
                if wet[i as usize] { -near } else { near }
            })
            .collect();
        Self {
            level,
            center: cells.iter().map(|cell| point_of(*cell)).sum::<Vec2>() / cells.len() as f32,
            area: cells.len() as f32 * GRID * GRID,
            corner: low,
            size,
            field,
        }
    }

    /// The square the lake's field covers.
    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        (
            point_of(self.corner + 1),
            point_of(self.corner + self.size - 2),
        )
    }

    /// How far `point` is from the shore, negative in the water; `INFINITY`
    /// beyond the field. Smoothed by a quadratic spline, so the shore has no
    /// corners.
    pub fn outside(&self, point: Vec2) -> f32 {
        let (low, high) = self.bounds();
        if point.cmple(low).any() || point.cmpge(high).any() {
            return f32::INFINITY;
        }
        let at = point / GRID - self.corner.as_vec2();
        let middle = at.round();
        let t = at - middle;
        let weights = |t: f32| {
            [
                0.5 * (0.5 - t).powi(2),
                0.75 - t * t,
                0.5 * (0.5 + t).powi(2),
            ]
        };
        let (across, down) = (weights(t.x), weights(t.y));
        let first = middle.as_ivec2() - 1;
        let mut sum = 0.0;
        for (z, w) in down.into_iter().enumerate() {
            for (x, v) in across.into_iter().enumerate() {
                let cell = first + IVec2::new(x as i32, z as i32);
                sum += w * v * self.field[(cell.y * self.size.x + cell.x) as usize];
            }
        }
        sum
    }
}
