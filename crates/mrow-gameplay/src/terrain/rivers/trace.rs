//! Tracing rivers: picks springs high on hills and mountains (some welling
//! from a small tarn) in each river tile, and the springs of the few big
//! rivers high in each big tile, and follows the broad terrain down
//! a 10 m lattice, always to the lowest neighbour. Where it reaches a
//! hollow it fills it (`basin.rs`), leaving a lake if the hollow is big
//! enough, and goes on over the saddle, until it reaches open water. The
//! lattice path is then smoothed, given a gentle meander, and resampled,
//! and its bed laid so that it never rises.

use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};

use super::{
    Lake, RiverPoint, TILE, bank,
    basin::{self, NEIGHBOURS},
};
use crate::terrain::{SplitMix, WATER_LEVEL};

/// Spacing of the lattice rivers are traced on, and of the points of a
/// traced river, in metres.
pub(super) const GRID: f32 = 10.0;
pub(super) const STEP: f32 = GRID;
/// Longest river, in lattice steps.
pub(super) const MAX_STEPS: usize = 450;
/// Longest big river, in lattice steps.
pub(super) const BIG_STEPS: usize = 800;
/// Side of the square tile big rivers are traced per, in metres.
pub(super) const BIG_TILE: f32 = 4096.0;
/// Share of big tiles a big river springs in.
const BIG_CHANCE: f32 = 0.95;
/// Spring candidates looked at per big tile, and the highest of them
/// traced; the longest river is kept.
const BIG_CANDIDATES: usize = 24;
const BIG_TRACED: usize = 6;
/// Shortest big river kept, in metres: shorter ones reach the sea or a
/// dead end before they grow wide.
const BIG_SHORTEST: f32 = 1500.0;
/// Spring candidates tried per tile, and rivers kept at most.
const ATTEMPTS: usize = 5;
const MAX_RIVERS: usize = 2;
/// Springs rise at least this far above the sea.
const SPRING_HEIGHT: f32 = 26.0;
/// Lakes a river may pass through; later hollows are crossed without one.
const MAX_LAKES: usize = 3;
/// Hollows a river may fill and spill out of, with or without a lake.
const MAX_SPILLS: usize = 150;
/// A flooded hollow smaller than this (in square metres) holds no lake.
const POND_AREA: f32 = 1500.0;
const BIG_POND_AREA: f32 = 20_000.0;
/// No springs this close to the world origin, and rivers stop short of it,
/// so the start area stays dry.
const START_CLEAR: f32 = 260.0;
/// Points either side a big river's course is averaged over (`relax`).
const RELAX: usize = 8;
/// Sideways swing of the meander, in metres, and its wavelength.
const MEANDER: f32 = 4.0;
const MEANDER_LENGTH: f32 = 90.0;

/// One traced river: its points from spring to mouth, and the lakes it
/// rises from, passes through, or ends in.
#[derive(Clone, Debug, Default)]
pub struct RiverPath {
    pub points: Vec<RiverPoint>,
    pub lakes: Vec<Lake>,
}

/// The kind of river traced: how long it may run, how its width grows,
/// and how widely it meanders.
#[derive(Clone, Copy)]
struct Class {
    max_steps: usize,
    meander: f32,
    meander_length: f32,
    big: bool,
}

const SMALL: Class = Class {
    max_steps: MAX_STEPS,
    meander: MEANDER,
    meander_length: MEANDER_LENGTH,
    big: false,
};
const BIG: Class = Class {
    max_steps: BIG_STEPS,
    meander: MEANDER * 3.0,
    meander_length: MEANDER_LENGTH * 3.0,
    big: true,
};

impl Class {
    /// Half the width of a river this far (in metres) from its spring.
    fn width_at(self, length: f32) -> f32 {
        if self.big {
            4.0 + (length / 150.0).min(14.0)
        } else {
            1.8 + (length / 700.0).min(5.5)
        }
    }
}

/// Depth of the water in a channel `width` wide.
pub(super) fn depth_for(width: f32) -> f32 {
    0.7 + width * 0.12
}

/// Height of the bed that puts a river's water just below a lake's.
fn bed_below(lake: &Lake, width: f32) -> f32 {
    lake.level - depth_for(width) * 0.65 - 0.2
}

/// The rivers that spring in `tile`.
pub(super) fn tile_rivers(seed: u32, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Vec<RiverPath> {
    let mut rng = SplitMix::new(seed ^ 0x0721_7E55, tile);
    let mut rivers = Vec::new();
    for _ in 0..ATTEMPTS {
        let spring = (tile.as_vec2() + Vec2::new(rng.unit(), rng.unit())) * TILE;
        let tarn = rng.unit() < 0.35;
        let meander = rng.unit() * 1000.0;
        if rivers.len() >= MAX_RIVERS
            || spring.length() < START_CLEAR
            || base(spring) < WATER_LEVEL + SPRING_HEIGHT
        {
            continue;
        }
        if let Some(river) = trace(spring, tarn, meander, SMALL, base) {
            rivers.push(river);
        }
    }
    rivers
}

/// The big river that springs in the big tile `tile`, if any: from the
/// highest of a few spots, the first that runs far enough to grow wide.
pub(super) fn big_river(seed: u32, tile: IVec2, base: &impl Fn(Vec2) -> f32) -> Option<RiverPath> {
    let mut rng = SplitMix::new(seed ^ 0x0B16_7E55, tile);
    if rng.unit() >= BIG_CHANCE {
        return None;
    }
    let meander = rng.unit() * 1000.0;
    let mut springs: Vec<(Vec2, f32)> = (0..BIG_CANDIDATES)
        .map(|_| {
            let at = (tile.as_vec2() + Vec2::new(rng.unit(), rng.unit())) * BIG_TILE;
            (at, base(at))
        })
        .filter(|(at, height)| at.length() > START_CLEAR * 4.0 && *height > WATER_LEVEL + 40.0)
        .collect();
    springs.sort_by(|a, b| b.1.total_cmp(&a.1));
    (springs.into_iter().take(BIG_TRACED))
        .filter_map(|(spring, _)| trace(spring, false, meander, BIG, base))
        .filter(|river| river.points.len() as f32 * STEP >= BIG_SHORTEST)
        .max_by_key(|river| river.points.len())
}

fn trace(
    spring: Vec2,
    tarn: bool,
    meander: f32,
    class: Class,
    base: &impl Fn(Vec2) -> f32,
) -> Option<RiverPath> {
    let (course, mut lakes) = walk(spring, class, base);
    if tarn
        && let Some(lake) = lake_at(spring, 26.0 + meander % 18.0, base)
        && base(spring) - lake.level < 4.0
    {
        lakes.insert(0, lake);
    }
    if course.len() < 12 {
        return None;
    }
    let mut course = resample(&smooth(&course), STEP);
    // A big river's channel is wide enough that the lattice's steps and the
    // paths through filled hollows would show as zigzags and blobs: it
    // follows a running average of its course instead.
    if class.big {
        for _ in 0..3 {
            course = relax(&course, RELAX);
        }
        course = resample(&course, STEP);
    }
    let count = course.len();
    let sides: Vec<Vec2> = (0..count)
        .map(|i| {
            let before = course[i.saturating_sub(1)];
            let after = course[(i + 1).min(count - 1)];
            (after - before).normalize_or(Vec2::X).perp()
        })
        .collect();
    // A gentle meander, fading in from the spring and out at the mouth.
    let course: Vec<Vec2> = (0..count)
        .map(|i| {
            let along = i as f32 * STEP;
            let fade = (i.min(count - 1 - i) as f32 / 6.0).min(1.0);
            let swing = (along / class.meander_length * std::f32::consts::TAU + meander).sin()
                + (along / (class.meander_length * 0.37) + meander * 1.3).sin() * 0.35;
            course[i] + sides[i] * swing * class.meander * fade
        })
        .collect();
    let in_lake = |at: Vec2| lakes.iter().find(|lake| lake.outside(at) < 5.0);
    // The bed: below the lowest ground across the channel, never rising,
    // and level with any lake it runs through.
    let mut bed = f32::MAX;
    let mut beds = Vec::with_capacity(count);
    for (i, &at) in course.iter().enumerate() {
        let width = class.width_at(i as f32 * STEP);
        if let Some(lake) = in_lake(at) {
            bed = bed_below(lake, width);
        } else {
            let across = sides[i] * (width + 3.0);
            let low = base(at).min(base(at + across)).min(base(at - across));
            bed = bed.min(low - depth_for(width) - 0.6);
        }
        beds.push(bed);
    }
    // Near a lake a river's water stands level with the lake's, so neither
    // hangs over the other's shore.
    for (i, &at) in course.iter().enumerate() {
        for lake in &lakes {
            let outside = lake.outside(at);
            if outside < 40.0 {
                let width = class.width_at(i as f32 * STEP);
                // Down the lake's bank rather than over it: the bank is
                // carved lower than the land the river came across.
                let down = bank(lake.level + 0.4, outside.max(0.0)) - depth_for(width);
                beds[i] = beds[i].min(down).max(bed_below(lake, width));
            }
        }
    }
    for i in 1..count {
        beds[i] = beds[i].min(beds[i - 1]);
    }
    let points = (0..count)
        .map(|i| RiverPoint {
            position: course[i],
            bed: beds[i],
            width: class.width_at(i as f32 * STEP),
            side: sides[i],
        })
        .collect();
    Some(RiverPath { points, lakes })
}

/// The ground on the lattice, each cell sampled once: a river looks at the
/// cells around its course over and over.
pub(super) struct Lattice<'a, F> {
    base: &'a F,
    known: HashMap<IVec2, f32>,
}

impl<'a, F: Fn(Vec2) -> f32> Lattice<'a, F> {
    fn new(base: &'a F) -> Self {
        Self {
            base,
            known: HashMap::default(),
        }
    }

    pub(super) fn height(&mut self, cell: IVec2) -> f32 {
        *self
            .known
            .entry(cell)
            .or_insert_with(|| (self.base)(cell.as_vec2() * GRID))
    }
}

/// Follows the lattice down from `spring`: the course, and the lakes left
/// in the hollows it filled.
fn walk(spring: Vec2, class: Class, base: &impl Fn(Vec2) -> f32) -> (Vec<Vec2>, Vec<Lake>) {
    let max_steps = class.max_steps;
    // A big river fills small hollows to the brim and runs on over them.
    let pond_area = if class.big { BIG_POND_AREA } else { POND_AREA };
    let at = |cell: IVec2| cell.as_vec2() * GRID;
    let mut here = (spring / GRID).round().as_ivec2();
    let mut ground = Lattice::new(base);
    let mut seen = HashSet::default();
    seen.insert(here);
    let mut course = vec![at(here)];
    let mut lakes = Vec::new();
    let mut spills = 0;
    while course.len() < max_steps {
        let height = ground.height(here);
        if height < WATER_LEVEL + 0.3 || at(here).length() < START_CLEAR {
            break;
        }
        let lowest = NEIGHBOURS
            .iter()
            .map(|step| here + *step)
            .filter(|cell| !seen.contains(cell))
            .map(|cell| (cell, ground.height(cell)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((next, lower)) = lowest
            && lower < height
        {
            here = next;
            seen.insert(here);
            course.push(at(here));
            continue;
        }
        // A hollow: fill it, and go on over its saddle.
        spills += 1;
        let Some(basin) = basin::fill(here, &seen, &mut ground) else {
            lakes.extend(lake_at(at(here), 40.0, base));
            break;
        };
        if basin.area > pond_area && lakes.len() < MAX_LAKES {
            let radius = (basin.area / std::f32::consts::PI).sqrt().clamp(18.0, 70.0);
            let lake = lake_at(basin.center, radius, base)
                .map(|lake| Lake {
                    level: lake.level.min(basin.spill - 0.6),
                    ..lake
                })
                .filter(|lake| lake.level > WATER_LEVEL + 1.5);
            lakes.extend(lake);
        }
        seen.extend(basin.filled);
        let Some(&outlet) = basin.path.last() else {
            break;
        };
        course.extend(basin.path.iter().map(|cell| at(*cell)));
        seen.extend(basin.path);
        here = outlet;
        if spills >= MAX_SPILLS * max_steps / MAX_STEPS {
            break;
        }
    }
    (course, lakes)
}

/// Two rounds of corner cutting, which turn the lattice's steps into
/// curves.
fn smooth(course: &[Vec2]) -> Vec<Vec2> {
    let mut points = course.to_vec();
    for _ in 0..2 {
        let mut next = vec![points[0]];
        for pair in points.windows(2) {
            next.push(pair[0].lerp(pair[1], 0.25));
            next.push(pair[0].lerp(pair[1], 0.75));
        }
        next.push(points[points.len() - 1]);
        points = next;
    }
    points
}

/// `course` with each point moved to the average of the points up to
/// `reach` either side of it; the ends stay.
fn relax(course: &[Vec2], reach: usize) -> Vec<Vec2> {
    let count = course.len();
    (0..count)
        .map(|i| {
            let reach = reach.min(i).min(count - 1 - i);
            let window = &course[i - reach..=i + reach];
            window.iter().sum::<Vec2>() / window.len() as f32
        })
        .collect()
}

/// Points every `spacing` metres along `course`.
fn resample(course: &[Vec2], spacing: f32) -> Vec<Vec2> {
    let mut points = vec![course[0]];
    let mut carried = 0.0;
    for pair in course.windows(2) {
        let length = pair[0].distance(pair[1]);
        let mut along = spacing - carried;
        while along <= length {
            points.push(pair[0].lerp(pair[1], along / length));
            along += spacing;
        }
        carried = length - (along - spacing);
    }
    points.push(course[course.len() - 1]);
    points
}

/// A lake of about `radius` metres at `center`, its surface just below the
/// lowest ground on and beyond its shore, so it lies in a hollow and the
/// water never stands above the land around it.
pub(super) fn lake_at(center: Vec2, radius: f32, base: &impl Fn(Vec2) -> f32) -> Option<Lake> {
    let lake = Lake {
        center,
        radius,
        level: 0.0,
        marsh: false,
    };
    let shore = (0..20)
        .flat_map(|i| {
            let out = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 20.0);
            let r = lake.shore(out);
            [r, r + 12.0, r + 25.0].map(|r| base(center + out * r))
        })
        .fold(f32::MAX, f32::min);
    let level = shore.min(base(center)) - 0.6;
    (level > WATER_LEVEL + 1.5).then_some(Lake { level, ..lake })
}
