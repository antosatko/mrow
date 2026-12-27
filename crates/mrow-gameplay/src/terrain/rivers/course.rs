//! The rivers themselves, laid along the drainage: where each runs, how
//! wide it is and how high its water stands. A cell's part of a river
//! depends only on the cells just up and down it and on the way from there
//! to the sea, so tiles laid apart fit together. Water never stands lower
//! than the water it runs into, so nothing ever flows uphill.

use std::sync::Arc;

use bevy::{platform::collections::HashMap, prelude::*};

use super::{
    Reach, RiverPoint,
    drainage::{View, around, cells_of, index_of, tile_of},
    lake::Lake,
    levels::{LevelView, flood},
    value_noise,
};
use crate::terrain::{WATER_LEVEL, smoothstep};

/// Catchment, in square kilometres of ordinary rain, from which water runs
/// as a stream.
const SPRING: f32 = 0.12;
/// Half a river's width in metres for a catchment of 1 km²; it grows with
/// the root of the catchment, as rivers' do. And the most it grows to.
const WIDTH: f32 = 9.5;
const WIDEST: f32 = 34.0;
/// Main rivers are wider still, by up to this share, between these
/// catchments: land here is too small for them to grow great otherwise.
const MAIN: (f32, f32, f32) = (0.7, 0.4, 1.4);
/// Cells downstream the water's height is averaged over, so it runs down
/// steps in the land rather than over them, and the most that lowers it.
const EVEN: usize = 4;
const GORGE: f32 = 8.0;
/// Cells either way a narrow and a wide river's course is averaged over.
const BENDS: (usize, usize) = (3, 7);
/// Longest way to the sea looked down, in cells.
const LONGEST: usize = 3000;

/// The water of one tile.
#[derive(Default)]
pub(super) struct Net {
    pub reaches: Vec<Reach>,
    pub lakes: Vec<Arc<Lake>>,
}

/// What laying courses looks at, kept at hand for one tile's work.
pub(super) struct Courses<'a> {
    pub view: View<'a>,
    pub levels: LevelView<'a>,
    /// Finds a tile's catchments (`runoff.rs`).
    pub runoff: &'a dyn Fn(IVec2) -> Arc<[f32]>,
    pub flows: HashMap<IVec2, Arc<[f32]>>,
    pub surfaces: HashMap<IVec2, f32>,
    pub points: HashMap<IVec2, RiverPoint>,
}

impl Courses<'_> {
    pub fn lay(&mut self, tile: IVec2) -> Net {
        let mut reaches = Vec::new();
        for cell in cells_of(tile) {
            if self.flow(cell) < SPRING || self.view.is_sea(cell) {
                continue;
            }
            let Some(next) = self.view.next(cell) else {
                continue;
            };
            // Well inside a lake there is no channel to see.
            if around(cell).all(|near| self.levels.lake(near).is_some()) {
                continue;
            }
            let a = self.point(cell);
            let mut b = self.point(next);
            let before = self.above(cell).map_or(a, |up| self.point(up));
            let after = (self.view.next(next)).map_or(b, |down| self.point(down));
            if self.above(next) != Some(cell) || self.view.is_sea(next) {
                // Runs into a greater river or the sea, as wide as it is
                // itself.
                b.width = a.width;
            }
            let middle =
                (a.position + b.position) * 0.5625 - (before.position + after.position) * 0.0625;
            let half = RiverPoint {
                position: middle,
                surface: (a.surface + b.surface) / 2.0,
                width: (a.width + b.width) / 2.0,
                side: (b.position - a.position).normalize_or(Vec2::X).perp(),
                fall: (a.fall + b.fall) / 2.0,
            };
            reaches.push(Reach(a, half));
            reaches.push(Reach(half, b));
        }
        let lakes = (self.view.pits(tile).into_iter())
            .filter_map(|pit| self.lake(pit))
            .map(Arc::new)
            .collect();
        Net { reaches, lakes }
    }

    /// The lake whose lowest cell is `pit`, if water stands there.
    fn lake(&mut self, pit: IVec2) -> Option<Lake> {
        let level = self.standing(pit)?;
        let bottom = self.view.height(pit);
        if level < bottom + 0.5 {
            return None;
        }
        let cells = flood(&mut self.view, pit, level)?;
        // One lake may lie over several hollows: the lowest has it.
        let lower = (cells.iter()).any(|&cell| {
            let height = self.view.height(cell);
            (height, cell.x, cell.y) < (bottom, pit.x, pit.y)
                && self.view.is_pit(cell)
                && self.standing(cell).is_some()
        });
        (!lower && cells.len() >= 4).then(|| Lake::over(&cells, level, &mut self.view))
    }

    /// Height of the water over the hollow at `pit`: that of its lake or of
    /// a river through it.
    fn standing(&mut self, pit: IVec2) -> Option<f32> {
        if self.flow(pit) >= SPRING {
            Some(self.surface(pit))
        } else {
            self.levels.lake(pit)
        }
    }

    /// The catchment of `cell`.
    fn flow(&mut self, cell: IVec2) -> f32 {
        let tile = tile_of(cell);
        (self.flows.entry(tile)).or_insert_with(|| (self.runoff)(tile))[index_of(cell)]
    }

    /// Half the width of the river at `cell`, narrow at its spring.
    fn width(&mut self, cell: IVec2) -> f32 {
        let flow = self.flow(cell);
        let spring = 0.4 + 0.6 * smoothstep(SPRING, SPRING * 2.0, flow);
        let main = 1.0 + MAIN.0 * smoothstep(MAIN.1, MAIN.2, flow);
        (WIDTH * flow.max(SPRING).sqrt() * spring * main).min(WIDEST)
    }

    /// The river cell most of the water of `cell` comes from.
    fn above(&mut self, cell: IVec2) -> Option<IVec2> {
        let mut most: Option<(f32, IVec2)> = None;
        for near in around(cell) {
            if self.view.next(near) != Some(cell) || self.view.is_sea(near) {
                continue;
            }
            let flow = self.flow(near);
            if flow >= SPRING && most.is_none_or(|(best, _)| flow > best) {
                most = Some((flow, near));
            }
        }
        most.map(|(_, cell)| cell)
    }

    /// Height of the water at `cell`: what its own ground gives it, or that
    /// of water further down that would stand back up to here.
    fn surface(&mut self, cell: IVec2) -> f32 {
        let mut chain = vec![cell];
        let mut below = WATER_LEVEL;
        while chain.len() < LONGEST {
            let last = chain[chain.len() - 1];
            if let Some(known) = self.surfaces.get(&last) {
                below = *known;
                chain.pop();
                break;
            }
            match self.view.next(last) {
                Some(next) if !self.view.is_sea(last) => chain.push(next),
                _ => break,
            }
        }
        while let Some(cell) = chain.pop() {
            below = self.own_surface(cell).max(below);
            self.surfaces.insert(cell, below);
        }
        below
    }

    /// Height the ground at `cell` gives the water there.
    fn own_surface(&mut self, cell: IVec2) -> f32 {
        if self.view.is_sea(cell) {
            return WATER_LEVEL;
        }
        if let Some(level) = self.levels.lake(cell) {
            return level;
        }
        let ground = self.levels.ground(cell);
        let (mut sum, mut count, mut at) = (0.0, 0.0, cell);
        for _ in 0..EVEN {
            let Some(next) = self.view.next(at) else {
                break;
            };
            at = next;
            sum += self.levels.ground(at);
            count += 1.0;
        }
        let even = if count > 0.0 { sum / count } else { ground };
        // Greater rivers have cut deeper into the land.
        let sunk = 0.3 + 0.17 * self.width(cell);
        even.clamp(ground - GORGE, ground) - sunk
    }

    /// The river's middle at `cell`: the drainage's course with its corners
    /// averaged away, swinging from side to side on level land.
    pub fn point(&mut self, cell: IVec2) -> RiverPoint {
        if let Some(known) = self.points.get(&cell) {
            return *known;
        }
        let (mut up, mut down) = (vec![cell], vec![cell]);
        for _ in 0..BENDS.1 {
            if let Some(next) = self.above(up[up.len() - 1]) {
                up.push(next);
            }
            if let Some(next) = self.view.next(down[down.len() - 1]) {
                down.push(next);
            }
        }
        let width = self.width(cell);
        let mean = |reach: usize| {
            let (mut sum, mut total) = (Vec2::ZERO, 0.0);
            for i in 0..=reach {
                let weight = 1.0 - i as f32 / (reach + 1) as f32;
                // Past an end of the river its last cell stands in.
                for side in [&up, &down] {
                    let cell = side[i.min(side.len() - 1)];
                    sum += super::drainage::point_of(cell) * weight;
                    total += weight;
                }
            }
            sum / total
        };
        let wide = smoothstep(4.0, 9.0, width);
        let course = mean(BENDS.0).lerp(mean(BENDS.1), wide);
        let surface = self.surface(cell);
        let (first, last) = (up[2.min(up.len() - 1)], down[4.min(down.len() - 1)]);
        let run = (up.len().min(3) + down.len().min(5) - 2).max(1) as f32;
        let fall = (self.surface(first) - self.surface(last)).max(0.0)
            / (run * super::drainage::GRID * 1.2);
        let lead = |cells: &[IVec2]| super::drainage::point_of(cells[1.min(cells.len() - 1)]);
        let far = |cells: &[IVec2]| super::drainage::point_of(cells[3.min(cells.len() - 1)]);
        let ahead = (far(&down) - far(&up) + lead(&down) - lead(&up)).normalize_or(Vec2::X);
        let level = smoothstep(0.07, 0.015, fall);
        let point = RiverPoint {
            position: course + meander(course, width) * level,
            surface,
            width,
            side: ahead.perp(),
            fall,
        };
        self.points.insert(cell, point);
        point
    }
}

/// How far bends carry a river `width` wide (half its width) sideways at
/// `at`: a drift that is the same for every river there, so that they still
/// meet, with bends as long as its width makes them.
fn meander(at: Vec2, width: f32) -> Vec2 {
    let drift = |length: f32, seed: f32| {
        let p = at / (length / 2.0) + seed;
        Vec2::new(value_noise(p), value_noise(p + 71.3)) * 2.0 - 1.0
    };
    drift(48.0, 3.1) * 7.0 * smoothstep(6.0, 3.0, width)
        + drift(120.0, 11.7) * 17.0 * smoothstep(1.5, 4.5, width) * smoothstep(15.0, 9.0, width)
        + drift(280.0, 29.3) * 38.0 * smoothstep(6.0, 13.0, width)
}
