//! Lines of trees across open meadows: old windbreaks and field boundaries
//! that run for a hundred metres or two and give the grassland something to
//! steer by. Where they run depends only on the seed.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{SplitMix, TerrainHeight, biome::Biome, swamp::DEAD, vegetation::Species};

/// Side of the cell that holds at most one line, and the chance it does.
const CELL: f32 = 340.0;
const CHANCE: f32 = 0.5;
/// Shortest and longest line, in metres; less than half a cell to each side
/// of its middle, so only the cells around a point matter to it.
const LENGTH: [f32; 2] = [120.0, 300.0];
/// Metres from one tree to the next, at least and at most.
const SPACING: [f32; 2] = [4.5, 6.5];
/// Sharpest a line bends, in radians per metre.
const BEND: f32 = 1.0 / 450.0;
/// Share of lines that are two rows, and the space between the rows.
const DOUBLE: f32 = 0.2;
const ROWS: f32 = 9.0;
/// Share of trees that have died and left a gap.
const GAPS: f32 = 0.05;
/// Percent of lines with a fence beside them, how far from the nearest row,
/// and the length of fence between two posts.
const FENCED: u32 = 45;
const FENCE: f32 = 3.5;
const PANEL: f32 = 3.0;
/// Share of meadow the land must have for a line's trees to stand there.
const OPEN: f32 = 0.5;

/// The trees of every line in the square from `low` to `high`, each with its
/// line's kind. Roads, places, water and so on are not looked at.
pub(super) fn trees_in(
    height: &TerrainHeight,
    seed: u32,
    low: Vec2,
    high: Vec2,
) -> Vec<(Vec2, u32)> {
    cells(low, high)
        .flat_map(|cell| line(seed, cell).trees)
        .filter(|(at, _)| at.cmpge(low).all() && at.cmplt(high).all())
        .filter(|(at, _)| height.biomes.weights(at.x, at.y)[Biome::MEADOW] > OPEN)
        .collect()
}

/// The two ends of every length of fence beside a line, in the same way.
pub(super) fn fences_in(
    height: &TerrainHeight,
    seed: u32,
    low: Vec2,
    high: Vec2,
) -> Vec<[Vec2; 2]> {
    cells(low, high)
        .flat_map(|cell| line(seed, cell).fence)
        .filter(|[a, b]| {
            let middle = a.midpoint(*b);
            middle.cmpge(low).all()
                && middle.cmplt(high).all()
                && height.biomes.weights(middle.x, middle.y)[Biome::MEADOW] > OPEN
        })
        .collect()
}

/// The cells whose lines may reach the square from `low` to `high`.
fn cells(low: Vec2, high: Vec2) -> impl Iterator<Item = IVec2> {
    let first = (low / CELL).floor().as_ivec2() - 1;
    let last = (high / CELL).floor().as_ivec2() + 1;
    (first.x..=last.x).flat_map(move |x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
}

#[derive(Default)]
struct Line {
    trees: Vec<(Vec2, u32)>,
    fence: Vec<[Vec2; 2]>,
}

/// The line in `cell`, empty if it has none.
fn line(seed: u32, cell: IVec2) -> Line {
    let mut rng = SplitMix::new(seed ^ 0x7EE_11E5, cell);
    if rng.unit() >= CHANCE {
        return Line::default();
    }
    let between = |[low, high]: [f32; 2], t: f32| low + (high - low) * t;
    let middle = (cell.as_vec2() + Vec2::new(rng.unit(), rng.unit())) * CELL;
    let heading = rng.unit() * TAU;
    let length = between(LENGTH, rng.unit());
    let spacing = between(SPACING, rng.unit());
    let bend = (rng.unit() * 2.0 - 1.0) * BEND;
    let rows: &[f32] = if rng.unit() < DOUBLE {
        &[-ROWS / 2.0, ROWS / 2.0]
    } else {
        &[0.0]
    };
    let kind = Species::any(rng.next() as u32) & !DEAD;
    // The line's point `along` metres from its middle, and its direction.
    let course = |along: f32| {
        // Along the chord of the arc from the middle to here.
        let chord = Vec2::from_angle(heading + bend * along / 2.0);
        (
            middle + chord * along,
            Vec2::from_angle(heading + bend * along),
        )
    };
    let count = (length / spacing) as usize;
    let mut trees = Vec::new();
    for i in 0..count {
        let along = (i as f32 - count as f32 / 2.0) * spacing;
        let (on_line, way) = course(along);
        for row in rows {
            let stray = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 0.9;
            if rng.unit() >= GAPS {
                trees.push((on_line + way.perp() * *row + stray, kind));
            }
        }
    }
    let mut fence = Vec::new();
    if kind >> 8 & 0xFF < FENCED * 256 / 100 {
        let side = if kind & 1 == 0 { 1.0 } else { -1.0 };
        let off = side * (rows[rows.len() - 1] + FENCE);
        let post = |i: i32| {
            let (at, way) = course(i as f32 * PANEL);
            at + way.perp() * off
        };
        let half = (length / 2.0 / PANEL) as i32;
        fence.extend((-half..half).map(|i| [post(i), post(i + 1)]));
    }
    Line { trees, fence }
}
