//! A routed road's final shape: the grid route rounded into curves and
//! resampled every few metres, and a height profile that follows the
//! ground smoothly within a grade limit, so the road cuts through rises and
//! rides over dips, meets each site's pad at its height, and clears the
//! water where it crosses a river on a bridge.

use bevy::prelude::*;

use super::{Road, RoadPoint, route::Route, tunnels};
use crate::terrain::{Site, SiteKind, TerrainHeight, sites::PAD_BLEND, smoothstep};

/// Spacing of a road's points, in metres.
const SPACING: f32 = 4.0;
/// Steepest grade the profile allows.
const MAX_GRADE: f32 = 0.09;
/// What it allows instead, in turn, around points where the road would lie
/// more than `HIGH` metres above the ground, up to `AROUND` points away.
const STEEPER: [f32; 3] = [0.11, 0.13, 0.15];
const HIGH: f32 = 3.0;
const AROUND: usize = 24;
/// How far from a river's water a bridge may reach.
const BANK: f32 = 20.0;
/// Radius of the rounded crest a road takes over a bridge, in metres: at
/// 150 km/h this pulls less than half a g, so a car stays on the road.
const CREST: f32 = 400.0;
/// How far above the deck the ground beside a bridge's end may lie before
/// the bridge reaches further out over it.
const LANDING: f32 = 0.6;
/// Height of a bridge deck above the water.
const CLEARANCE: f32 = 2.2;
/// Half the window the ground is averaged over, in points.
const WINDOW: usize = 8;

/// The road along `route`, which meets the ground of the places in `sites`
/// and, where it ends on another road, that road at its point `meet`.
pub(super) fn profile(
    height: &TerrainHeight,
    route: &Route,
    sites: &[&Site],
    meets: &[RoadPoint],
) -> Road {
    // The driveways stay as they are: straight, and clear of buildings.
    let mut path = route.leave.to_vec();
    path.extend(course(&route.run, height));
    path.extend(route.arrive);
    let line = resample(&rounded(&path));
    let mut ground = Vec::with_capacity(line.len());
    let mut wet = Vec::with_capacity(line.len());
    let mut banks = Vec::with_capacity(line.len());
    let mut floor = Vec::with_capacity(line.len());
    for &point in &line {
        let water = height.water(point);
        let raw = height.raw(point.x, point.y);
        let river = water.outside < 2.0;
        wet.push(river);
        banks.push(water.outside < BANK);
        floor.push(if river {
            water.surface + CLEARANCE
        } else {
            f32::NEG_INFINITY
        });
        ground.push(if river {
            raw.max(water.surface + CLEARANCE)
        } else {
            raw
        });
    }

    // A town's ground is its own, however steep.
    let meet_towns = |heights: &mut [f32]| {
        if sites.iter().any(|site| site.kind == SiteKind::Town) {
            for (h, &point) in heights.iter_mut().zip(&line) {
                if let Some(town) = height.town_near(point) {
                    *h = town.shape(point, *h);
                }
            }
        }
    };

    // The road's heights with each point at most `rises` from the last.
    let follow = |rises: &[f32]| {
        // Follow the ground, averaged twice, then meet the pads.
        let mut heights = average(&average(&ground));
        for site in sites.iter().filter(|s| s.kind != SiteKind::Town) {
            for (h, &point) in heights.iter_mut().zip(&line) {
                let blend = smoothstep(
                    site.radius() + PAD_BLEND + 30.0,
                    site.radius(),
                    site.center.distance(point),
                );
                *h += (site.ground - *h) * blend;
            }
        }
        meet_towns(&mut heights);
        for meet in meets {
            for (h, point) in heights.iter_mut().zip(&line) {
                let blend = smoothstep(80.0, 10.0, meet.position.distance(*point));
                *h += (meet.height - *h) * blend;
            }
        }
        limit_grade(&mut heights, rises);
        // Which shifts the ends too: each place's ground stays, and the road
        // comes up or down to it no steeper than the limit.
        for site in sites.iter().filter(|s| s.kind != SiteKind::Town) {
            let on_pad = |i: usize| site.center.distance(line[i]) < site.radius();
            let mut reach = site.ground;
            let mut settle = |i: usize| {
                if on_pad(i) {
                    heights[i] = site.ground;
                } else {
                    let rise = rises[i];
                    heights[i] = heights[i].clamp(reach - rise, reach + rise);
                }
                reach = heights[i];
            };
            if on_pad(0) {
                (0..line.len()).for_each(&mut settle);
            } else {
                (0..line.len()).rev().for_each(&mut settle);
            }
        }
        for meet in meets {
            // Level across the other road, then no steeper than the limit.
            let mut reach = meet.height;
            let mut settle = |(back, (h, rise)): (usize, (&mut f32, &f32))| {
                let rise = if back < 3 { 0.0 } else { *rise };
                *h = h.clamp(reach - rise, reach + rise);
                reach = *h;
            };
            let along = heights.iter_mut().zip(rises);
            let to = |at: &Vec2| meet.position.distance(*at);
            if to(&line[0]) < to(&line[line.len() - 1]) {
                along.enumerate().for_each(&mut settle);
            } else {
                along.rev().enumerate().for_each(&mut settle);
            }
        }
        meet_towns(&mut heights);
        heights
    };
    let mut rises = vec![MAX_GRADE * SPACING; line.len()];
    let mut heights = follow(&rises);
    // Where the land climbs faster than the road may, the road would stand
    // on a high bank: let it climb faster there.
    for grade in STEEPER {
        let high: Vec<usize> = (0..line.len())
            .filter(|&i| !wet[i] && heights[i] - ground[i] > HIGH)
            .collect();
        if high.is_empty() {
            break;
        }
        for i in high {
            let around = i.saturating_sub(AROUND)..(i + AROUND).min(line.len());
            rises[around].fill(grade * SPACING);
        }
        heights = follow(&rises);
    }
    // Bridges stay above the water, with ramps up to them that round over
    // the top (a vertical curve of radius `CREST`, then the steepest grade)
    // rather than meeting in a peak that would throw a fast car.
    let knee = CREST * MAX_GRADE;
    let drop = |metres: f32| {
        if metres < knee {
            metres * metres / (2.0 * CREST)
        } else {
            knee * knee / (2.0 * CREST) + MAX_GRADE * (metres - knee)
        }
    };
    for (index, &low) in floor.iter().enumerate() {
        if low.is_finite() {
            for (other, h) in heights.iter_mut().enumerate() {
                *h = h.max(low - drop(SPACING * index.abs_diff(other) as f32));
            }
        }
    }

    // A bridge spans the river and its banks, out to where the ground comes
    // up within `LANDING` of the deck, so each end meets raised road, but
    // never further than the
    // banks: past them a high road is an embankment, not a bridge.
    let mut bridge = wet.clone();
    for _ in 0..2 {
        for index in 0..line.len() {
            let near = (index > 0 && bridge[index - 1]) || bridge.get(index + 1) == Some(&true);
            if near && banks[index] && heights[index] - ground[index] > LANDING {
                bridge[index] = true;
            }
        }
        for index in (0..line.len()).rev() {
            let near = (index > 0 && bridge[index - 1]) || bridge.get(index + 1) == Some(&true);
            if near && banks[index] && heights[index] - ground[index] > LANDING {
                bridge[index] = true;
            }
        }
    }

    Road {
        points: line
            .iter()
            .zip(heights)
            .zip(bridge)
            .map(|((&position, height), bridge)| RoadPoint {
                position,
                height,
                bridge,
                track: 0.0,
                canal: 0.0,
                rest: 0.0,
                tunnel: tunnels::OPEN,
                tilt: Vec2::ZERO,
            })
            .collect(),
        ..default()
    }
}

/// The grid route with points dropped while the line stays within a few
/// metres of it (Douglas–Peucker), so straight runs lose the grid's steps.
/// `run` simplified, but straight for a few steps where it crosses a
/// railway, so that rounding its bends leaves the angle it crosses at.
fn course(run: &[Vec2], height: &TerrainHeight) -> Vec<Vec2> {
    let mut path = vec![run[0]];
    let mut from = 0;
    for i in 1..run.len() - 1 {
        if i <= from || !height.railways.crossed(run[i - 1], run[i], height) {
            continue;
        }
        let (first, last) = (
            (i - 1).saturating_sub(1).max(from),
            (i + 1).min(run.len() - 1),
        );
        if first > from {
            path.extend(&simplified(&run[from..=first])[1..]);
        }
        // Rounding starts halfway to the next point.
        path.extend([0.2, 0.8, 1.0].map(|t| run[first].lerp(run[last], t)));
        from = last;
    }
    path.extend(&simplified(&run[from..])[1..]);
    path
}

fn simplified(path: &[Vec2]) -> Vec<Vec2> {
    const TOLERANCE: f32 = 9.0;
    fn keep(path: &[Vec2], kept: &mut Vec<Vec2>) {
        let (first, last) = (path[0], path[path.len() - 1]);
        let along = last - first;
        let far = path
            .iter()
            .enumerate()
            .map(|(index, &p)| {
                let t = ((p - first).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (index, p.distance(first + along * t))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match far {
            Some((index, distance))
                if distance > TOLERANCE && index > 0 && index < path.len() - 1 =>
            {
                keep(&path[..=index], kept);
                keep(&path[index..], kept);
            }
            _ => kept.push(last),
        }
    }
    let mut kept = vec![path[0]];
    if path.len() > 1 {
        keep(path, &mut kept);
    }
    kept
}

/// Chaikin's corner cutting, four times, keeping the ends.
pub(in crate::terrain) fn rounded(path: &[Vec2]) -> Vec<Vec2> {
    let mut line = path.to_vec();
    for _ in 0..4 {
        if line.len() < 3 {
            break;
        }
        let mut next = vec![line[0]];
        for pair in line.windows(2) {
            next.push(pair[0].lerp(pair[1], 0.25));
            next.push(pair[0].lerp(pair[1], 0.75));
        }
        next.push(line[line.len() - 1]);
        line = next;
    }
    line
}

/// Points every `SPACING` metres along `line`.
pub(in crate::terrain) fn resample(line: &[Vec2]) -> Vec<Vec2> {
    let mut points = vec![line[0]];
    let mut carried = 0.0;
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        let mut along = SPACING - carried;
        while along <= length {
            points.push(pair[0].lerp(pair[1], along / length.max(1e-6)));
            along += SPACING;
        }
        carried = length - (along - SPACING);
    }
    if points
        .last()
        .is_some_and(|last| last.distance(line[line.len() - 1]) > 0.5)
    {
        points.push(line[line.len() - 1]);
    }
    points
}

/// A moving average over `WINDOW` points each way.
fn average(values: &[f32]) -> Vec<f32> {
    (0..values.len())
        .map(|index| {
            let low = index.saturating_sub(WINDOW);
            let high = (index + WINDOW).min(values.len() - 1);
            values[low..=high].iter().sum::<f32>() / (high - low + 1) as f32
        })
        .collect()
}

/// Pulls neighbouring heights together until no step is steeper than
/// `rises` allows, meeting each other halfway.
fn limit_grade(heights: &mut [f32], rises: &[f32]) {
    for _ in 0..400 {
        let mut changed = false;
        for index in 1..heights.len() {
            let rise = rises[index];
            let step = heights[index] - heights[index - 1];
            if step.abs() > rise + 1e-3 {
                let excess = (step.abs() - rise) * 0.5 * step.signum();
                heights[index] -= excess;
                heights[index - 1] += excess;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// The points where `road` stands on a bank so high that another way should
/// be looked for.
pub(super) fn banks(road: &Road, height: &TerrainHeight) -> Vec<Vec2> {
    const TOO_HIGH: f32 = 7.0;
    road.points
        .iter()
        .filter(|point| {
            let at = point.position;
            !point.bridge && point.height - height.raw(at.x, at.y) > TOO_HIGH
        })
        .map(|point| point.position)
        .collect()
}
