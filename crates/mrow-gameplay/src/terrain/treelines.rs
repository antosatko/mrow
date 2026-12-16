//! Lines of trees across open meadows: old windbreaks and field boundaries
//! that run for a hundred metres or two and give the grassland something to
//! steer by. Where they run depends only on the seed.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{SplitMix, TerrainHeight, biome::Biome};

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
    let first = (low / CELL).floor().as_ivec2() - 1;
    let last = (high / CELL).floor().as_ivec2() + 1;
    (first.x..=last.x)
        .flat_map(|x| (first.y..=last.y).map(move |z| IVec2::new(x, z)))
        .flat_map(|cell| line(seed, cell))
        .filter(|(at, _)| at.cmpge(low).all() && at.cmplt(high).all())
        .filter(|(at, _)| height.biomes.weights(at.x, at.y)[Biome::MEADOW] > OPEN)
        .collect()
}

/// The trees of the line in `cell`, if it has one.
fn line(seed: u32, cell: IVec2) -> Vec<(Vec2, u32)> {
    let mut rng = SplitMix::new(seed ^ 0x7EE_11E5, cell);
    if rng.unit() >= CHANCE {
        return Vec::new();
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
    let kind = rng.next() as u32;
    let count = (length / spacing) as usize;
    let mut trees = Vec::new();
    for i in 0..count {
        let along = (i as f32 - count as f32 / 2.0) * spacing;
        let way = Vec2::from_angle(heading + bend * along);
        // Along the chord of the arc from the middle to here.
        let on_line = middle + Vec2::from_angle(heading + bend * along / 2.0) * along;
        for row in rows {
            let stray = Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 0.9;
            if rng.unit() >= GAPS {
                trees.push((on_line + way.perp() * *row + stray, kind));
            }
        }
    }
    trees
}
