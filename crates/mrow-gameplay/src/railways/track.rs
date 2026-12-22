//! What track looks like: a bank of ballast with two pairs of rails on
//! concrete sleepers, and buffers where a line ends.

use bevy::prelude::*;

use crate::{
    sheet::{Frame, Sheet, daylight},
    terrain::{Line, RAIL_TOP, TRACK_SIDE},
};

/// Top of the rails over the bed: a hair above the road at a crossing.
pub(super) const HEAD: f32 = RAIL_TOP + 0.02;
/// The ballast from its foot to its middle: across and up. Its foot is
/// under the ground, or on a bridge's deck.
const BALLAST: [(f32, f32); 2] = [(4.8, -0.17), (3.75, 0.3)];
const BALLAST_TILE: f32 = 2.6;
/// Distance between sleepers, their size, and the height of their tops.
const SLEEPERS: f32 = 0.65;
const SLEEPER: Vec3 = Vec3::new(2.6, 0.24, 0.26);
const SLEEPER_TOP: f32 = 0.36;
/// From the middle of a track to the middle of each rail.
const GAUGE: f32 = 0.7535;
/// Half a rail's outline, from the edge of its foot to that of its head.
const RAIL: [(f32, f32); 7] = [
    (0.07, SLEEPER_TOP - 0.01),
    (0.07, SLEEPER_TOP + 0.015),
    (0.012, SLEEPER_TOP + 0.03),
    (0.012, HEAD - 0.05),
    (0.036, HEAD - 0.04),
    (0.036, HEAD - 0.006),
    (0.03, HEAD),
];

/// The meshes of a stretch of track, by material.
#[derive(Default)]
pub(super) struct Parts {
    pub ballast: Sheet,
    pub sleepers: Sheet,
    pub rails: Sheet,
    pub heads: Sheet,
    pub buffers: Sheet,
}

/// The track of `line` from point `first` to point `last`, around `origin`.
pub(super) fn lay(line: &Line, first: usize, last: usize, origin: Vec3) -> Parts {
    let mut parts = Parts::default();
    let points = line.points();
    let place = |i: usize| points[i].position.extend(points[i].height).xzy() - origin;
    let frames: Vec<(Frame, f32)> = (first..=last)
        .map(|i| {
            let ahead = place((i + 1).min(points.len() - 1)) - place(i.saturating_sub(1));
            let frame = Frame::new(place(i), ahead, line.along(i));
            (frame, daylight(points[i].tunnel))
        })
        .collect();

    let [foot, top] = BALLAST.map(|(x, y)| Vec2::new(x, y));
    let outline = [
        Vec2::new(-foot.x, foot.y),
        Vec2::new(-top.x, top.y),
        top,
        foot,
    ];
    sweep(&mut parts.ballast, &frames, &outline, BALLAST_TILE);
    for track in [-TRACK_SIDE, TRACK_SIDE] {
        for middle in [track - GAUGE, track + GAUGE] {
            let left = RAIL.map(|(x, y)| Vec2::new(middle - x, y));
            let mut right = RAIL.map(|(x, y)| Vec2::new(middle + x, y));
            right.reverse();
            sweep(&mut parts.rails, &frames, &left, 0.8);
            sweep(&mut parts.rails, &frames, &right, 0.8);
            sweep(&mut parts.heads, &frames, &[left[6], right[0]], 1.0);
        }
    }

    // Counted from the line's start, so that they go on over chunks.
    let from = (line.along(first) / SLEEPERS).ceil() as i32;
    let to = (line.along(last) / SLEEPERS).ceil() as i32;
    let mut next = 1;
    for sleeper in from..to {
        let along = sleeper as f32 * SLEEPERS;
        while next + 1 < frames.len() && frames[next].0.along < along {
            next += 1;
        }
        let ((a, light), (b, dark)) = (frames[next - 1], frames[next]);
        let t = (along - a.along) / (b.along - a.along).max(1e-3);
        let frame = Frame::new(a.at.lerp(b.at, t), a.ahead.lerp(b.ahead, t), along);
        let start = parts.sleepers.positions.len();
        for track in [-TRACK_SIDE, TRACK_SIDE] {
            let center = Vec3::new(track, SLEEPER_TOP - SLEEPER.y / 2.0, 0.0);
            parts.sleepers.block(&frame, center, SLEEPER, 2.2);
        }
        parts.sleepers.shade(start, light + (dark - light) * t);
    }

    for (at, end, inward) in [(first, 0, 1.0), (last, points.len() - 1, -1.0)] {
        // A line that goes on starts in the middle of a station.
        let beyond = if inward > 0.0 {
            -line.along(0)
        } else {
            line.along(end) - line.length()
        };
        if at == end && beyond > 1.0 {
            let frame = frames[at - first].0;
            buffers(&mut parts.buffers, &frame, inward);
        }
    }
    parts
}

/// Draws `outline`, from left to right over the top, along `frames`.
fn sweep(sheet: &mut Sheet, frames: &[(Frame, f32)], outline: &[Vec2], tile: f32) {
    let mut around = 0.0;
    for pair in outline.windows(2) {
        let normal = (pair[1] - pair[0]).perp().normalize_or(Vec2::Y);
        let next = around + pair[0].distance(pair[1]);
        for (index, (frame, sky)) in frames.iter().enumerate() {
            for (corner, across) in [(pair[0], around), (pair[1], next)] {
                let uv = Vec2::new(across, frame.along) / tile;
                let at = frame.point(corner.extend(0.0));
                sheet.vertex(at, frame.way(normal.extend(0.0)), uv, *sky);
            }
            if index > 0 {
                sheet.join(2);
            }
        }
        around = next;
    }
}

/// A stop across each track at `frame`, the line lying `inward` of it: ahead
/// if positive.
fn buffers(sheet: &mut Sheet, frame: &Frame, inward: f32) {
    for track in [-TRACK_SIDE, TRACK_SIDE] {
        let mut block = |x: f32, y: f32, z: f32, size: Vec3| {
            let center = Vec3::new(track + x, y, -inward * z);
            sheet.block(frame, center, size, 1.4);
        };
        block(0.0, HEAD + 1.0, 1.0, Vec3::new(2.5, 0.4, 0.3));
        for side in [-0.9, 0.9] {
            block(side, 0.75, 0.8, Vec3::new(0.24, 1.6, 0.24));
            block(side, 0.5, 0.4, Vec3::new(0.24, 0.3, 1.0));
            block(side, HEAD + 1.0, 1.25, Vec3::new(0.36, 0.3, 0.24));
        }
    }
}
