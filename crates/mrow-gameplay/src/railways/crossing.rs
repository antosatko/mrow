//! What marks a level crossing: concrete panels between and beside the
//! rails, and the paint on the road before them.

use bevy::prelude::*;

use crate::{
    sheet::Sheet,
    terrain::{Crossing, ROAD_HALF_WIDTH, TerrainHeight},
};

/// The panels across the line, from the middle of it: clear of each rail.
const PANELS: [[f32; 2]; 5] = [
    [-3.85, -2.93],
    [-2.77, -1.43],
    [-1.27, 1.27],
    [1.43, 2.77],
    [2.93, 3.85],
];
/// Length of a panel along the rails, the joint to the next, how far the deck
/// reaches past the asphalt, and its thickness.
const PANEL: f32 = 1.5;
const JOINT: f32 = 0.035;
const PAST: f32 = 0.7;
const THICK: f32 = 0.26;
/// How far the panels and the paint lie over the road.
const DECK: f32 = 0.015;
const PAINT: f32 = 0.012;
const TILE: f32 = 2.2;
/// The stop line: from the middle of the line, across the rails.
const STOP: [f32; 2] = [5.3, 5.75];
/// The cross on the lane: how far before the rails along the road, across
/// the lane, and the width of its strokes.
const CROSS: [f32; 2] = [12.0, 16.5];
const LANE: [f32; 2] = [0.55, 3.0];
const STROKE: f32 = 0.36;
/// The solid line down the middle of the road.
const MIDDLE: f32 = 20.0;

/// The panels and the paint of `crossing`, around `origin`.
pub(super) fn lay(crossing: &Crossing, origin: Vec3, height: &TerrainHeight) -> [Sheet; 2] {
    let [mut deck, mut paint] = [Sheet::default(), Sheet::default()];
    let across = crossing.rails.perp();
    let across = across * across.dot(crossing.road).signum();
    let slant = across.dot(crossing.road).max(0.3);
    let middle = height.height(crossing.at.x, crossing.at.y);
    // `x` metres from the middle of the line, `along` the rails from the
    // middle of the road, climbing as they do.
    let on_deck = |x: f32, along: f32| {
        let from = crossing.road * (x / slant) + crossing.rails * along;
        let rise = crossing.climb * from.dot(crossing.rails);
        (crossing.at + from).extend(middle + rise + DECK).xzy() - origin
    };
    let half = (ROAD_HALF_WIDTH + PAST) / slant;
    let count = (half * 2.0 / PANEL).ceil().max(1.0);
    let long = half * 2.0 / count;
    let axes = [Vec3::X, Vec3::Z];
    for i in 0..count as i32 {
        let from = -half + i as f32 * long + JOINT / 2.0;
        let to = from + long - JOINT;
        for [left, right] in PANELS {
            let corners = [(left, from), (right, from), (left, to), (right, to)];
            square(
                &mut deck,
                corners.map(|(x, along)| on_deck(x, along)),
                Vec3::Y,
                axes,
            );
        }
    }
    // Its sides, down to the ballast and the road.
    let mut side = |[from, to]: [Vec3; 2], out: Vec2| {
        let foot = Vec3::Y * THICK;
        let axes = [(to - from).normalize_or(Vec3::X), Vec3::Y];
        let corners = [from, to, from - foot, to - foot];
        square(&mut deck, corners, out.extend(0.0).xzy(), axes);
    };
    let end = half - JOINT / 2.0;
    for (along, out) in [(-end, -crossing.rails), (end, crossing.rails)] {
        for panel in PANELS {
            side(panel.map(|x| on_deck(x, along)), out);
        }
    }
    let [first, last] = [PANELS[0][0], PANELS[PANELS.len() - 1][1]];
    for (x, out) in [(first, -across), (last, across)] {
        side([-end, end].map(|along| on_deck(x, along)), out);
    }

    let ground = |at: Vec2| at.extend(height.height(at.x, at.y) + PAINT).xzy() - origin;
    for ahead in [crossing.road, -crossing.road] {
        let right = ahead.perp();
        let across = across * across.dot(ahead).signum();
        // `before` the rails along the road, `beside` its middle.
        let on_road = |before: f32, beside: f32| crossing.at - ahead * before + right * beside;
        // The same, but `before` them straight across the rails.
        let level = |before: f32, beside: f32| {
            on_road((before + beside * right.dot(across)) / slant, beside)
        };
        let mut stroke = |from: Vec2, to: Vec2, wide: Vec2| {
            // A road that bends away before the mark has none.
            let middle = from.midpoint(to);
            if (height.road(middle)).is_none_or(|road| road.distance > ROAD_HALF_WIDTH - 0.2) {
                return;
            }
            let steps = from.distance(to).ceil().max(1.0) as i32;
            for i in 0..steps {
                let [a, b] = [i, i + 1].map(|i| from.lerp(to, i as f32 / steps as f32));
                let half = wide / 2.0;
                let corners = [a - half, a + half, b - half, b + half];
                square(&mut paint, corners.map(ground), Vec3::Y, axes);
            }
        };
        let edge = ROAD_HALF_WIDTH - 0.35;
        let line = (STOP[0] + STOP[1]) / 2.0;
        let thick = level(STOP[0], 0.0) - level(STOP[1], 0.0);
        stroke(level(line, 0.15), level(line, edge), thick);
        let wide = right * 0.14;
        let mut before = STOP[1] / slant;
        while before < MIDDLE {
            let next = (before + 2.0).min(MIDDLE);
            stroke(on_road(before, 0.0), on_road(next, 0.0), wide);
            before = next;
        }
        for [near, far] in [LANE, [LANE[1], LANE[0]]] {
            stroke(
                on_road(CROSS[0], near),
                on_road(CROSS[1], far),
                right * STROKE,
            );
        }
    }
    [deck, paint]
}

/// The square between `corners`, listed in rows, seen from the side `out`
/// points to.
fn square(sheet: &mut Sheet, corners: [Vec3; 4], out: Vec3, axes: [Vec3; 2]) {
    let [a, b, c, _] = corners;
    let normal = (b - a).cross(c - a).normalize_or(out);
    sheet.flat(corners, normal * normal.dot(out).signum(), axes, TILE);
}
