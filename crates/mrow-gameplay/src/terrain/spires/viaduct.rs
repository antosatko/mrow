//! The stone viaducts that carry the sea road over gaps: arches between
//! piers that stand on the sea floor.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{
    course::{Course, Point, STEP},
    noise::lerp,
    surface::Shape,
};
use crate::terrain::WATER_LEVEL;

/// Half the width of the whole, and of the roadway between the parapets.
const HALF: f32 = 4.7;
pub(super) const ROADWAY: f32 = HALF - 0.55;
const BAY: f32 = 22.0;
const PIER: f32 = 3.4;
pub(super) const PARAPET: f32 = 0.85;
/// Half the width of the posts at the parapets' ends.
const POST: f32 = 0.42;
/// The foot of the piers.
const BED: f32 = WATER_LEVEL - 26.0;

/// The roadway and the masonry of one viaduct, textured in metres.
#[derive(Default)]
pub(crate) struct Viaduct {
    pub deck: Shape,
    pub stone: Shape,
}

/// The course between its points.
fn along(course: &Course, s: f32) -> Point {
    let i = ((s / STEP) as usize).min(course.points.len() - 2);
    let t = (s / STEP - i as f32).clamp(0.0, 1.0);
    let (a, b) = (course.points[i], course.points[i + 1]);
    Point {
        at: a.at.lerp(b.at, t),
        y: lerp(a.y, b.y, t),
        ahead: a.ahead.lerp(b.ahead, t).normalize_or(a.ahead),
        ..a
    }
}

/// The viaduct from point `first` to point `last` of the course.
pub(super) fn build(course: &Course, first: usize, last: usize) -> Viaduct {
    let Viaduct {
        mut deck,
        mut stone,
    } = default();
    let (from, to) = (first as f32 * STEP, last as f32 * STEP);
    let bays = ((to - from) / BAY).round().max(1.0);
    let bay = (to - from) / bays;
    let opening = (bay - PIER) / 2.0;
    // Cuts along it, and whether each is on a pier: close where the arch
    // springs, so it is round.
    let mut cuts = Vec::new();
    for k in 0..bays as usize {
        let start = from + k as f32 * bay;
        cuts.extend([(start, true), (start + PIER / 2.0, true)]);
        cuts.extend((0..=14).map(|j| {
            let angle = PI * j as f32 / 14.0;
            (start + bay / 2.0 - angle.cos() * opening, false)
        }));
        cuts.extend([(start + bay - PIER / 2.0, true), (start + bay, true)]);
    }
    // The underside, `y` being the roadway.
    let under = |s: f32, pier: bool, y: f32| {
        if pier {
            return BED;
        }
        let u = ((s - from).rem_euclid(bay) - bay / 2.0) / opening;
        let crown = y - 1.25;
        let rise = (crown - (WATER_LEVEL + 0.7)).clamp(0.4, opening);
        crown - rise * (1.0 - (1.0 - (u * u).min(1.0)).sqrt())
    };
    // The cobbles rise clear of the road they lie on at both ends.
    let lift = |s: f32| 0.08 * ((s - from).min(to - s) / 1.5).clamp(0.0, 1.0);
    let place = |p: &Point, side: f32, y: f32| p.beside(side).extend(y).xzy();
    for pair in cuts.windows(2) {
        let ((a, on_a), (b, on_b)) = (pair[0], pair[1]);
        let (p, q) = (along(course, a), along(course, b));
        if on_a != on_b {
            // The upright face of a pier, looking along the road.
            let spring = under(a, false, p.y).min(under(b, false, p.y));
            let face = if on_a { 1.0 } else { -1.0 };
            let (l, r) = (HALF * face, -HALF * face);
            stone.quad(
                [
                    place(&p, l, BED),
                    place(&p, r, BED),
                    place(&p, r, spring),
                    place(&p, l, spring),
                ],
                [
                    Vec2::new(0.0, -BED),
                    Vec2::new(HALF * 2.0, -BED),
                    Vec2::new(HALF * 2.0, -spring),
                    Vec2::new(0.0, -spring),
                ],
            );
            continue;
        }
        if b - a < 1e-3 {
            continue;
        }
        let (under_a, under_b) = (under(a, on_a, p.y), under(b, on_b, q.y));
        // A strip of the length between the cuts, across from one edge
        // (side, height at each end, texture) to the other.
        let strip = |shape: &mut Shape, from: [f32; 4], to: [f32; 4]| {
            shape.quad(
                [
                    place(&p, from[0], from[1]),
                    place(&p, to[0], to[1]),
                    place(&q, to[0], to[2]),
                    place(&q, from[0], from[2]),
                ],
                [
                    Vec2::new(a, from[3]),
                    Vec2::new(a, to[3]),
                    Vec2::new(b, to[3]),
                    Vec2::new(b, from[3]),
                ],
            );
        };
        strip(
            &mut deck,
            [-ROADWAY, p.y + lift(a), q.y + lift(b), -ROADWAY],
            [ROADWAY, p.y + lift(a), q.y + lift(b), ROADWAY],
        );
        let (top_a, top_b) = (p.y + PARAPET, q.y + PARAPET);
        // Around the masonry: up the inner face of the left parapet, over
        // it, down the side, underneath, and back up the other side.
        let left = [
            [-ROADWAY, p.y, q.y, 0.0],
            [-ROADWAY, top_a, top_b, PARAPET],
            [-HALF, top_a, top_b, PARAPET + 0.55],
            [-HALF, under_a, under_b, PARAPET + 0.55 + top_a - under_a],
        ];
        for edge in left.windows(2) {
            strip(&mut stone, edge[1], edge[0]);
            let mirrored = |e: [f32; 4]| [-e[0], e[1], e[2], e[3]];
            strip(&mut stone, mirrored(edge[0]), mirrored(edge[1]));
        }
        if !on_a {
            strip(
                &mut stone,
                [HALF, under_a, under_b, 0.0],
                [-HALF, under_a, under_b, HALF * 2.0],
            );
        }
    }
    for (end, inward) in [(from, 1.0), (to, -1.0)] {
        for side in [-1.0, 1.0] {
            end_post(&mut stone, &along(course, end), side, inward);
        }
    }
    Viaduct { deck, stone }
}

/// The post that closes a parapet at the end `p` of a viaduct, on one `side`
/// of the road, `inward` being the way along the course onto the viaduct.
fn end_post(stone: &mut Shape, p: &Point, side: f32, inward: f32) {
    let across = p.beside(side) - p.at;
    let along = p.ahead * inward;
    let middle = p.at + across * (HALF - 0.275) + along * (POST - 0.1);
    let (foot, top) = (p.y - 1.5, p.y + PARAPET + 0.4);
    let corner = |x: f32, z: f32, y: f32| {
        let at = middle + Vec2::new(x, z) * POST;
        at.extend(y).xzy()
    };
    // Its corners in turn, anticlockwise from above.
    let ring = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)].map(|(u, v): (f32, f32)| {
        let turned = Vec2::new(p.ahead.x * u - p.ahead.y * v, p.ahead.y * u + p.ahead.x * v);
        (turned.x, turned.y)
    });
    for i in 0..4 {
        let (a, b) = (ring[i], ring[(i + 1) % 4]);
        let u = i as f32 * POST * 2.0;
        stone.quad(
            [
                corner(a.0, a.1, foot),
                corner(b.0, b.1, foot),
                corner(b.0, b.1, top),
                corner(a.0, a.1, top),
            ],
            [
                Vec2::new(u, 0.0),
                Vec2::new(u + POST * 2.0, 0.0),
                Vec2::new(u + POST * 2.0, foot - top),
                Vec2::new(u, foot - top),
            ],
        );
    }
    let flat = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    stone.quad(
        ring.map(|(x, z)| corner(x, z, top)),
        flat.map(|(u, v)| Vec2::new(u, v) * POST * 2.0),
    );
}
