//! One line: its smooth curves and heights, its bridges and tunnels, and
//! where along it something is.

use bevy::prelude::*;

use super::{OVER_WATER, Stop, stops::LEVEL};
use crate::terrain::{
    TerrainHeight, WATER_LEVEL,
    roads::{Bridge, OPEN, Road, RoadPoint, bore, resample, rounded},
};

/// Distance from the middle of the line to that of each track.
pub const SIDE: f32 = 2.1;
/// Distance between a line's points, and the steepest grade.
const SPACING: f32 = 4.0;
const GRADE: f32 = 0.03;
/// Points each way the curves and the heights are averaged over.
const BEND: usize = 16;
const EVEN: usize = 24;
const ROUND: usize = 10;
/// A line this high over the land goes on a viaduct, out to where it is no
/// more than `LANDING` over it.
const HIGH: f32 = 9.0;
const LANDING: f32 = 3.5;
/// Points to a deck of a viaduct: a pier stands at each end of one.
const DECK: usize = 3;

/// A line from one station to the next.
#[derive(Debug, PartialEq)]
pub struct Line {
    /// Its two ends, in the way its points run.
    pub stops: [Stop; 2],
    pub(super) road: Road,
    length: f32,
    /// Metres along it at each point, from the middle of the first station.
    along: Vec<f32>,
}

impl Line {
    /// Lays the line along `run`, from the end of one station's straight
    /// track to the start of the other's; `goes_on`
    /// tells whether other lines meet it in the stations.
    pub(super) fn lay(
        [from, to]: [Stop; 2],
        goes_on: [bool; 2],
        run: &[Vec2],
        height: &TerrainHeight,
    ) -> Self {
        // From middle to middle, so that the stations stay straight.
        let run = [&[from.middle.xz()], run, &[to.middle.xz()]].concat();
        let mut line = resample(&rounded(&run));
        for _ in 0..2 {
            line = averaged(&line, BEND);
        }
        // Where no line comes in or leads on, the track ends past the station.
        let begin = if goes_on[0] { 0.0 } else { -LEVEL };
        let end = if goes_on[1] { 0.0 } else { LEVEL };
        let mut path = vec![from.middle.xz() + from.along * begin];
        path.extend(line);
        path.push(to.middle.xz() + to.along * end);
        path.dedup();
        let line = resample(&path);
        let mut along = vec![begin];
        for pair in line.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }

        let mut ground = Vec::with_capacity(line.len());
        let mut floor = Vec::with_capacity(line.len());
        for &at in &line {
            let water = height.water(at);
            ground.push(height.raw(at.x, at.y));
            let land = ground[ground.len() - 1];
            floor.push(if water.outside < 3.0 || land < WATER_LEVEL + 1.0 {
                water
                    .water_surface()
                    .unwrap_or(WATER_LEVEL)
                    .max(WATER_LEVEL)
                    + OVER_WATER
            } else {
                f32::NEG_INFINITY
            });
        }
        let heights = heights(&ground, &floor, &along, [from.middle.y, to.middle.y], end);
        let mut bridge: Vec<bool> = (0..line.len())
            .map(|i| floor[i].is_finite() || heights[i] - ground[i] > HIGH)
            .collect();
        let lands = |i: usize| heights[i] - ground[i] <= LANDING;
        for i in 1..line.len() {
            bridge[i] |= bridge[i - 1] && !lands(i);
        }
        for i in (0..line.len() - 1).rev() {
            bridge[i] |= bridge[i + 1] && !lands(i);
        }
        let mut points: Vec<RoadPoint> = (0..line.len())
            .map(|i| RoadPoint {
                position: line[i],
                height: heights[i],
                bridge: bridge[i],
                track: 0.0,
                canal: 0.0,
                rest: 0.0,
                tunnel: OPEN,
                tilt: Vec2::ZERO,
            })
            .collect();
        bore(&mut points, height, |_, _| Vec::new());
        Self {
            stops: [from, to],
            length: along[along.len() - 1] - end,
            road: Road::of(points),
            along,
        }
    }

    pub fn points(&self) -> &[RoadPoint] {
        &self.road.points
    }

    /// Metres along the line at point `i`.
    pub fn along(&self, i: usize) -> f32 {
        self.along[i]
    }

    /// Metres from the middle of one station to that of the other.
    pub fn length(&self) -> f32 {
        self.length
    }

    /// The middle of the bed `along` metres from the first station's middle.
    pub fn at(&self, along: f32) -> Vec3 {
        let points = self.points();
        let next = self
            .along
            .partition_point(|&at| at <= along)
            .clamp(1, points.len() - 1);
        let (a, b) = (&points[next - 1], &points[next]);
        let t = (along - self.along[next - 1]) / (self.along[next] - self.along[next - 1]);
        // On past an end, straight.
        let at = a.position + (b.position - a.position) * t;
        at.extend(a.height + (b.height - a.height) * t).xzy()
    }

    /// Its decks, short enough to follow a curve.
    pub(super) fn bridges(&self) -> Vec<Bridge> {
        let points = self.points();
        let end = |i: usize| points[i].position.extend(points[i].height).xzy();
        let mut bridges = Vec::new();
        let mut first = 0;
        while first + 1 < points.len() {
            // A deck rests on the bank a point before and after the bridge.
            if !points[first].bridge && !points[first + 1].bridge {
                first += 1;
                continue;
            }
            let mut last = first + 1;
            while last - first < DECK && last + 1 < points.len() && points[last].bridge {
                last += 1;
            }
            bridges.push(Bridge {
                start: end(first),
                end: end(last),
                half_width: 4.4,
                stone: true,
                goes_on: points[last].bridge && last + 1 < points.len(),
            });
            first = last;
        }
        bridges
    }
}

/// The heights of a line over `ground`: the land's evened out, never
/// steeper than the grade allows, above `floor`, and level in both stations.
fn heights(ground: &[f32], floor: &[f32], along: &[f32], stops: [f32; 2], end: f32) -> Vec<f32> {
    let count = ground.len();
    let last = along[count - 1] - end;
    // Metres past the level track of each station.
    let past = |i: usize| {
        [
            (along[i] - LEVEL).max(0.0),
            (last - LEVEL - along[i]).max(0.0),
        ]
    };
    let between = last - 2.0 * LEVEL - 2.0 * ROUND as f32 * SPACING;
    let grade = GRADE.max((stops[1] - stops[0]).abs() / between.max(1.0) * 1.05);
    let rise = grade * SPACING;
    let land: Vec<f32> = ground.iter().zip(floor).map(|(g, f)| g.max(*f)).collect();
    let even = mean(&mean(&land, EVEN), EVEN);
    // The highest and lowest lines the grade allows that keep to one side of
    // it: halfway between them lies as near it as can be.
    let (mut under, mut over) = (even.clone(), even);
    for i in 1..count {
        under[i] = under[i].min(under[i - 1] + rise);
        over[i] = over[i].max(over[i - 1] - rise);
    }
    for i in (0..count - 1).rev() {
        under[i] = under[i].min(under[i + 1] + rise);
        over[i] = over[i].max(over[i + 1] - rise);
    }
    let mut heights: Vec<f32> = (0..count).map(|i| under[i].midpoint(over[i])).collect();
    let mut wet = floor.to_vec();
    for i in 1..count {
        wet[i] = wet[i].max(wet[i - 1] - rise);
    }
    for i in (0..count - 1).rev() {
        wet[i] = wet[i].max(wet[i + 1] - rise);
    }
    for i in 0..count {
        heights[i] = heights[i].max(wet[i]);
        for (stop, past) in stops.into_iter().zip(past(i)) {
            // Room to round the start of a grade.
            let reach = grade * (past - ROUND as f32 * SPACING).max(0.0);
            heights[i] = heights[i].clamp(stop - reach, stop + reach);
        }
    }
    let smooth = mean(&heights, ROUND);
    (0..count)
        .map(|i| {
            let [a, b] = past(i);
            if a == 0.0 {
                stops[0]
            } else if b == 0.0 {
                stops[1]
            } else {
                smooth[i]
            }
        })
        .collect()
}

/// A moving average over `reach` values each way.
fn mean(values: &[f32], reach: usize) -> Vec<f32> {
    let mut sums = vec![0.0f64];
    for value in values {
        sums.push(sums[sums.len() - 1] + f64::from(*value));
    }
    (0..values.len())
        .map(|i| {
            let (low, high) = (i.saturating_sub(reach), (i + reach + 1).min(values.len()));
            ((sums[high] - sums[low]) / (high - low) as f64) as f32
        })
        .collect()
}

/// `line` with each point moved to the mean of those up to `reach` each way,
/// fewer near the ends, which stay.
fn averaged(line: &[Vec2], reach: usize) -> Vec<Vec2> {
    (0..line.len())
        .map(|i| {
            let reach = reach.min(i).min(line.len() - 1 - i);
            let around = &line[i - reach..=i + reach];
            around.iter().sum::<Vec2>() / around.len() as f32
        })
        .collect()
}
