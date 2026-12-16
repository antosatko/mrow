//! Where the water of separately traced rivers meets: a lake sinks to the
//! level of any channel that runs by below its shore, and a river that runs
//! into lower water (another river, a lake, or its own later course) falls
//! down to it. Each change looks only at water nearby, so every tile that
//! indexes the same rivers settles them the same way.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{Lake, RiverPoint, bank, trace::depth_for};

/// Side of the cells points are bucketed in for neighbour lookups.
const BUCKET: f32 = 32.0;
/// Steepest a river falls toward lower water, per point (10 m).
const FALL: f32 = 2.5;
/// How far along its own course a river must have run before it counts as
/// other water, in points.
const OWN_GAP: usize = 20;
/// Water this much lower than a river's own counts as lower.
const LOWER: f32 = 0.4;

/// Settles `rivers` and `lakes` against each other.
pub(super) fn settle(rivers: &mut [Vec<RiverPoint>], lakes: &mut [Lake]) {
    let mut buckets: HashMap<IVec2, Vec<(usize, usize)>> = HashMap::new();
    for (r, river) in rivers.iter().enumerate() {
        for (i, point) in river.iter().enumerate() {
            buckets
                .entry(bucket(point.position))
                .or_default()
                .push((r, i));
        }
    }
    let near = |at: Vec2, radius: f32| {
        let low = ((at - radius) / BUCKET).floor().as_ivec2();
        let high = ((at + radius) / BUCKET).floor().as_ivec2();
        let mut found = Vec::new();
        for x in low.x..=high.x {
            for z in low.y..=high.y {
                if let Some(list) = buckets.get(&IVec2::new(x, z)) {
                    found.extend_from_slice(list);
                }
            }
        }
        found
    };

    // A lake shows its water out past its shore, so ground a channel
    // carves there below the lake's level would leave the water hanging.
    for lake in lakes.iter_mut() {
        let mut level = lake.level;
        for (r, i) in near(lake.center, lake.radius * Lake::SPREAD + 40.0) {
            let point = rivers[r][i];
            let gap = lake.outside(point.position) - point.width - 0.8;
            let ground = if gap <= 0.0 {
                point.surface()
            } else {
                bank(point.bed + depth_for(point.width), gap)
            };
            if ground < lake.level - LOWER {
                level = level.min(ground - 0.1);
            }
        }
        lake.level = level;
    }

    // Where a river reaches lower water its bed drops to just under that
    // water, and upstream of that it falls no steeper than `FALL`.
    let settled: Vec<Vec<f32>> = rivers
        .iter()
        .enumerate()
        .map(|(r, river)| {
            let mut low: Vec<f32> = river
                .iter()
                .enumerate()
                .map(|(i, point)| {
                    let depth = depth_for(point.width) * 0.65;
                    let mut low = f32::INFINITY;
                    for lake in lakes.iter() {
                        // Cheap checks first: this runs for every river point
                        // and lake for kilometres around.
                        let reach = lake.radius * Lake::SPREAD;
                        if lake.center.distance_squared(point.position) < reach * reach
                            && lake.level < point.surface() - LOWER
                            && lake.outside(point.position) < 0.0
                        {
                            low = low.min(lake.level - 0.2 - depth);
                        }
                    }
                    for (other, j) in near(point.position, point.width + 12.0) {
                        if other == r && i.abs_diff(j) < OWN_GAP {
                            continue;
                        }
                        let them = rivers[other][j];
                        let touching =
                            point.position.distance(them.position) < point.width + them.width;
                        if touching && them.surface() < point.surface() - LOWER {
                            low = low.min(them.surface() - 0.25 - depth);
                        }
                    }
                    low
                })
                .collect();
            for i in (0..low.len().saturating_sub(1)).rev() {
                low[i] = low[i].min(low[i + 1] + FALL);
            }
            river
                .iter()
                .zip(low)
                .map(|(point, low)| point.bed.min(low))
                .collect()
        })
        .collect();
    for (river, beds) in rivers.iter_mut().zip(settled) {
        for (point, bed) in river.iter_mut().zip(beds) {
            point.bed = bed;
        }
    }
}

fn bucket(at: Vec2) -> IVec2 {
    (at / BUCKET).floor().as_ivec2()
}
