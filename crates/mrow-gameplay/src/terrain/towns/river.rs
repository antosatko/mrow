//! A river city's river: the reaches of the world's rivers that cross its
//! land, relative to its centre, chained into lines and indexed for quick
//! lookups. It gives the ground near the water, the quay streets along each
//! bank, and which streets cross on bridges.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{REACH, outline::Outline};
use crate::terrain::{BIG_RIVER_WIDTH, RiverPoint, sites::PAD_BLEND};
/// Height of the quays above the water, in metres.
const RISE: f32 = 1.8;
/// Width of the embankment from the water's edge to the quay street.
pub(super) const WALL: f32 = 3.0;
/// Width of a quay street.
const QUAY: f32 = 10.0;
/// Side of the squares the reaches are indexed by.
const CELL: f32 = 32.0;
/// Furthest from the water anything asks about it.
const NEAR: f32 = 120.0;
/// Steepest the ground climbs away from the quays.
const CLIMB: f32 = 0.25;
/// Points of big river (about 9 m apart) a river city needs within so many
/// metres of its middle.
const THROUGH: (f32, usize) = (200.0, 28);
/// Highest the middle of a river city stands above its water.
const HIGHEST: f32 = 20.0;

/// What the river is like near a point.
#[derive(Clone, Copy)]
pub(super) struct Near {
    /// Distance outside the water's edge, negative in it.
    pub outside: f32,
    /// Height of the water's surface there.
    pub surface: f32,
}

pub(super) struct River {
    /// The reaches as lines of points, relative to the town's centre.
    lines: Vec<Vec<RiverPoint>>,
    /// Reaches (line, index of its first point) near each square.
    squares: HashMap<IVec2, Vec<(u32, u32)>>,
}

impl River {
    /// Chains `reaches` (each from a point to the next downstream, in world
    /// space) into lines relative to `center`; `None` if no big river runs
    /// among them. Small streams are kept too, so nothing is built on them.
    pub fn new(center: Vec2, reaches: &[(RiverPoint, RiverPoint)]) -> Option<Self> {
        let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
        let mut onward: HashMap<(u32, u32), usize> = HashMap::new();
        for (i, (a, _)) in reaches.iter().enumerate() {
            onward.insert(key(a.position), i);
        }
        let ends: std::collections::HashSet<(u32, u32)> =
            reaches.iter().map(|(_, b)| key(b.position)).collect();
        let mut used = vec![false; reaches.len()];
        let mut lines = Vec::new();
        // Lines start where no reach leads in; what is left are loops.
        for first in [true, false] {
            for start in 0..reaches.len() {
                if used[start] || (first && ends.contains(&key(reaches[start].0.position))) {
                    continue;
                }
                let mut line = vec![reaches[start].0];
                let mut at = start;
                while !used[at] {
                    used[at] = true;
                    let next = reaches[at].1;
                    line.push(next);
                    match onward.get(&key(next.position)) {
                        Some(&i) => at = i,
                        None => break,
                    }
                }
                if line.len() >= 2 {
                    for point in &mut line {
                        point.position -= center;
                    }
                    lines.push(line);
                }
            }
        }
        let big = |line: &Vec<RiverPoint>| line.iter().any(|p| p.width >= BIG_RIVER_WIDTH);
        if !lines.iter().any(big) {
            return None;
        }
        let mut river = Self {
            lines,
            squares: HashMap::new(),
        };
        for (l, line) in river.lines.iter().enumerate() {
            for i in 0..line.len() - 1 {
                let (a, b) = (line[i].position, line[i + 1].position);
                let margin = NEAR + line[i].width.max(line[i + 1].width);
                let low = ((a.min(b) - margin) / CELL).floor().as_ivec2();
                let high = ((a.max(b) + margin) / CELL).floor().as_ivec2();
                for z in low.y..=high.y {
                    for x in low.x..=high.x {
                        let square = river.squares.entry(IVec2::new(x, z)).or_default();
                        square.push((l as u32, i as u32));
                    }
                }
            }
        }
        Some(river)
    }

    /// The river near `at`, relative to the centre, if any is within `NEAR`.
    pub fn near(&self, at: Vec2) -> Option<Near> {
        let square = self.squares.get(&(at / CELL).floor().as_ivec2())?;
        let mut best: Option<Near> = None;
        for &(l, i) in square {
            let line = &self.lines[l as usize];
            let (a, b) = (line[i as usize], line[i as usize + 1]);
            let along = b.position - a.position;
            let t =
                ((at - a.position).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let width = a.width + (b.width - a.width) * t;
            // `width` is half the river's, as the world carves it.
            let outside = at.distance(a.position + along * t) - width;
            if best.is_none_or(|best| outside < best.outside) {
                let surface = a.surface() + (b.surface() - a.surface()) * t;
                best = Some(Near { outside, surface });
            }
        }
        best.filter(|near| near.outside < NEAR)
    }

    /// Which bank of the nearest water `at` is on, as the sign of its
    /// offset along that reach's `side`; 0 far from the water.
    pub fn bank(&self, at: Vec2) -> f32 {
        let Some(square) = self.squares.get(&(at / CELL).floor().as_ivec2()) else {
            return 0.0;
        };
        let mut best = (f32::INFINITY, 0.0);
        for &(l, i) in square {
            let line = &self.lines[l as usize];
            let (a, b) = (line[i as usize], line[i as usize + 1]);
            let along = b.position - a.position;
            let t =
                ((at - a.position).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let offset = at - (a.position + along * t);
            let width = a.width + (b.width - a.width) * t;
            let outside = offset.length() - width;
            if outside < best.0 {
                best = (outside, offset.dot(a.side).signum());
            }
        }
        best.1
    }

    /// Distance outside the water's edge; infinite far from it.
    pub fn outside(&self, at: Vec2) -> f32 {
        self.near(at).map_or(f32::INFINITY, |near| near.outside)
    }

    /// The least height of the ground near the water: the quays stand
    /// `RISE` above it, and it falls away from them.
    pub fn floor(&self, at: Vec2) -> f32 {
        self.near(at).map_or(f32::NEG_INFINITY, |near| {
            let fall = (near.outside - (WALL + QUAY + 10.0)).max(0.0);
            near.surface + RISE - fall * 0.5
        })
    }

    /// The most height of the ground near the water, so the river runs
    /// between quays rather than in a gorge: `RISE` above it at the quays,
    /// climbing gently away from them.
    pub fn ceiling(&self, at: Vec2) -> f32 {
        self.near(at).map_or(f32::INFINITY, |near| {
            let climb = (near.outside - (WALL + QUAY + 10.0)).max(0.0);
            near.surface + RISE + climb * CLIMB
        })
    }

    /// The middle lines of the quay streets along both banks of the big
    /// river, inside the town's outline.
    pub fn quays(&self, outline: &Outline) -> Vec<Vec<Vec2>> {
        let mut quays = Vec::new();
        for line in &self.lines {
            for side in [-1.0, 1.0] {
                let mut run: Vec<Vec2> = Vec::new();
                for point in line {
                    let at = point.position + point.side * side * (point.width + WALL + QUAY / 2.0);
                    // On to just past the rim, which they join there (loose
                    // ends are pruned), and clear of the other side of a bend.
                    let inside = at.length() < outline.reach(at) + 10.0;
                    let clear = self.outside(at) > WALL + QUAY / 2.0 - 1.0;
                    if inside && clear && point.width >= BIG_RIVER_WIDTH {
                        run.push(at);
                    } else {
                        finish(&mut quays, &mut run);
                    }
                }
                finish(&mut quays, &mut run);
            }
        }
        quays
    }

    /// The top of the embankments along both banks of the big river inside
    /// the town's outline, as lines of points: where the quays' parapets
    /// stand.
    pub fn embankments(&self, outline: &Outline) -> Vec<Vec<Vec2>> {
        let mut runs = Vec::new();
        for line in &self.lines {
            for side in [-1.0, 1.0] {
                let mut run: Vec<Vec2> = Vec::new();
                for point in line {
                    let at = point.position + point.side * side * (point.width + WALL * 0.6);
                    let inside = at.length() < outline.reach(at) - 5.0;
                    // Clear of other water, such as the far side of a bend.
                    let clear = self.outside(at) > WALL * 0.4;
                    if inside && clear && point.width >= BIG_RIVER_WIDTH {
                        run.push(at);
                    } else if run.len() >= 2 {
                        runs.push(std::mem::take(&mut run));
                    } else {
                        run.clear();
                    }
                }
                if run.len() >= 2 {
                    runs.push(run);
                }
            }
        }
        runs
    }

    /// Where a bridge carries the line from `a` to `b` over the water:
    /// from its first to its last point over the embankments, half a metre
    /// further each way so it rests on the quays. `None` where it stays dry.
    pub fn bridge(&self, a: Vec2, b: Vec2) -> Option<(Vec2, Vec2)> {
        let length = a.distance(b);
        let steps = (length / 1.0).ceil().max(1.0) as usize;
        let wet: Vec<f32> = (0..=steps)
            .map(|i| i as f32 / steps as f32)
            .filter(|t| self.outside(a.lerp(b, *t)) < WALL)
            .collect();
        let (first, last) = (*wet.first()?, *wet.last()?);
        // Just onto the quay's edge: the quay street starts there, and the
        // railings must not reach across it.
        let more = 0.5 / length.max(1.0);
        Some((
            a.lerp(b, (first - more).max(0.0)),
            a.lerp(b, (last + more).min(1.0)),
        ))
    }

    /// Whether the river runs near enough to the middle for the town to
    /// grow over it, far enough that the old town has dry ground, and not
    /// far below it in a gorge; `ground` is the land's height there.
    pub fn suits(&self, ground: f32) -> bool {
        // One big river runs through the town, not just past its edge, and
        // no other water crosses its middle.
        let inside = |line: &Vec<RiverPoint>| {
            (line.iter())
                .filter(|point| point.position.length() < THROUGH.0)
                .count()
        };
        let crossing: Vec<&Vec<RiverPoint>> =
            self.lines.iter().filter(|line| inside(line) > 0).collect();
        let big = |line: &&Vec<RiverPoint>| line.iter().any(|p| p.width >= BIG_RIVER_WIDTH);
        let one = matches!(crossing[..], [line] if big(&line) && inside(line) >= THROUGH.1);
        let near = self.near(Vec2::ZERO);
        one && near.is_some_and(|near| {
            (20.0..80.0).contains(&near.outside) && ground - near.surface < HIGHEST
        })
    }

    /// Points on big rivers, where a city may grow across one.
    pub fn sites(reaches: &[(RiverPoint, RiverPoint)]) -> Vec<RiverPoint> {
        (reaches.iter())
            .map(|(a, _)| *a)
            .filter(|point| point.width >= BIG_RIVER_WIDTH)
            .collect()
    }
}

/// Keeps a run of quay points long enough to be a street.
fn finish(quays: &mut Vec<Vec<Vec2>>, run: &mut Vec<Vec2>) {
    let length: f32 = run.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    if length > 40.0 {
        quays.push(std::mem::take(run));
    }
    run.clear();
}

/// The square around a town that its river is gathered from.
pub(super) fn span(center: Vec2) -> (Vec2, Vec2) {
    let reach = Vec2::splat(REACH + PAD_BLEND + NEAR);
    (center - reach, center + reach)
}
