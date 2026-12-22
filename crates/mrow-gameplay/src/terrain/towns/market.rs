//! The market place's stalls, the church in its yard beside it, and the walls
//! along the quays.

use bevy::prelude::*;

use super::{
    Layout,
    gardens::Strip,
    geometry::{OrientedBox, centroid, crossing, inside, segment_distance},
    houses::{Block, Building, Style},
    things::Thing,
};
use crate::terrain::{SplitMix, fixtures::Fixture};

pub(super) fn church(block: &mut Block) {
    let Some(bounds) = OrientedBox::around(&block.plot) else {
        return;
    };
    let along = bounds.along;
    let length = (bounds.size.x * 0.6).min(36.0);
    let width = (length * 0.4).min(bounds.size.y * 0.42);
    let middle = centroid(&block.plot);
    let tower = middle - along * (length / 2.0 + width * 0.3);
    let nave = Vec2::new(length, width);
    let buildings = [
        Building::new(middle, along, nave, 13.0, 1.3, Style::Church),
        Building::new(
            tower,
            along,
            Vec2::splat(width * 0.7),
            32.0,
            2.6,
            Style::Tower,
        ),
    ];
    block
        .buildings
        .extend(buildings.into_iter().filter(|b| b.within(&block.plot)));
    // A churchyard under trees, and a path from the door to the street.
    block.paved = false;
    block.paths.clear();
    block.lawns.push(block.plot.clone());
    let plot = &block.plot;
    let gate = (0..plot.len())
        .filter_map(|i| {
            let far = tower - along * 200.0;
            let (t, _) = crossing(tower, far, plot[i], plot[(i + 1) % plot.len()])?;
            Some(tower.lerp(far, t))
        })
        .min_by(|a, b| a.distance(tower).total_cmp(&b.distance(tower)));
    if let Some(gate) = gate {
        block.strips.push(Strip {
            from: gate,
            to: tower - along * (width * 0.35 + 0.6),
            half: 1.6,
        });
        let side = along.perp() * 2.4;
        let mut at = gate + along * 2.0;
        while at.distance(tower) > width * 0.35 + 3.0 {
            for (side, look) in [(side, -side), (-side, side)] {
                let bench = Thing::facing(Fixture::TownBench, at + side, look, 0);
                block.things.push(bench);
            }
            at += along * 6.0;
        }
    }
}

/// Rows of stalls over the market place, clear of its fountain and edges.
pub(super) fn market_stalls(block: &mut Block, fountain: Vec2, most: usize, rng: &mut SplitMix) {
    const STALL: Vec2 = Vec2::new(3.4, 2.2);
    const SPACING: Vec2 = Vec2::new(5.0, 8.0);
    let Some(bounds) = OrientedBox::around(&block.plot) else {
        return;
    };
    let (columns, rows) = ((bounds.size / SPACING).floor().as_uvec2()).into();
    let mut placed = 0;
    for row in 1..rows {
        for column in 1..columns {
            let share = Vec2::new(column as f32, row as f32) * SPACING / bounds.size;
            let at = bounds.at(share.x, share.y);
            if placed == most || at.distance(fountain) < 9.0 || rng.unit() > 0.75 {
                continue;
            }
            // Facing one way or the other down the row.
            let along = if rng.unit() < 0.5 {
                bounds.along
            } else {
                -bounds.along
            };
            let stall = Building::new(at, along, STALL, 2.3, 0.35, Style::Stall);
            let room = block.plot.iter().all(|corner| corner.distance(at) > 4.0);
            if room && inset_within(&stall, &block.plot, 3.0) {
                block.buildings.push(stall);
                placed += 1;
            }
        }
    }
}

/// Whether `building` stands at least `margin` inside `outline`.
fn inset_within(building: &Building, outline: &[Vec2], margin: f32) -> bool {
    let center = building.center();
    building.corners.iter().all(|corner| {
        let out = (*corner - center).normalize_or_zero() * margin;
        inside(outline, *corner + out)
    })
}

/// The low walls along the top of the embankments, one piece per stretch
/// of bank so neighbours meet end to end, open where a bridge leaves.
pub(super) fn parapets(layout: &Layout, bridges: &[(Vec2, Vec2, f32)]) -> Block {
    let mut buildings = Vec::new();
    let runs = (layout.river.as_ref()).map_or_else(Vec::new, |r| r.embankments(&layout.outline));
    for run in runs {
        for pair in run.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let length = from.distance(to);
            if length < 0.5 {
                continue;
            }
            let middle = (from + to) / 2.0;
            let onto_bridge = (bridges.iter())
                .any(|&(a, b, half)| segment_distance(middle, a, b) < half + length / 2.0 + 0.5);
            if onto_bridge {
                continue;
            }
            // A little longer than the stretch, so bends close up.
            let size = Vec2::new(length + 0.5, 0.5);
            let along = (to - from) / length;
            buildings.push(Building::new(middle, along, size, 0.9, 0.0, Style::Parapet));
        }
    }
    Block {
        buildings,
        ..Block::new(Vec::new(), false)
    }
}
