//! Designs a town's parks: a paved round with a bandstand, statue or fountain
//! in the middle, paths out to the streets lined with beds, benches and
//! lamps, a rim of planted trees behind railings, and a playground where
//! there is room.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    geometry::{Corner, area, centroid, depth, inside, segment_distance},
    houses::{Block, Building, Style},
    things::{Thing, run},
};
use crate::terrain::{SplitMix, fixtures::Fixture, vegetation::Species};

const PATH: f32 = 3.0;
/// Length of a piece of railing.
const RAILING: f32 = 2.4;
/// Smallest park with a playground, in square metres.
const PLAYGROUND: f32 = 2600.0;

/// What stands in the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Centre {
    Bandstand,
    Statue,
    Fountain,
}

impl Centre {
    pub const ALL: [Self; 3] = [Self::Bandstand, Self::Statue, Self::Fountain];
}

/// Where the middle of a park goes: the roomiest of a few spots.
fn heart(plot: &[Vec2]) -> Vec2 {
    let middle = centroid(plot);
    let reach = area(plot).sqrt() * 0.3;
    let around = (0..16).map(|i| middle + Vec2::from_angle(i as f32 / 16.0 * TAU) * reach);
    let room = |at: Vec2| {
        if inside(plot, at) {
            depth(plot, at)
        } else {
            0.0
        }
    };
    std::iter::once(middle)
        .chain(around)
        .max_by(|a, b| {
            // The centre itself unless elsewhere is clearly roomier.
            let score = |at: Vec2| room(at) - at.distance(middle) * 0.25;
            score(*a).total_cmp(&score(*b))
        })
        .unwrap_or(middle)
}

pub(super) fn design(block: &mut Block, corners: &[Corner], centre: Centre, rng: &mut SplitMix) {
    let plot = block.plot.clone();
    let middle = heart(&plot);
    let room = depth(&plot, middle);
    if room < 8.0 {
        return;
    }
    let round = (room * 0.42).clamp(5.5, 10.0);
    let ring = |radius: f32, count: usize| -> Vec<Vec2> {
        (0..count)
            .map(|i| middle + Vec2::from_angle(i as f32 / count as f32 * TAU) * radius)
            .collect()
    };
    block.paths.push(ring(round, 18));
    block.lawns.push(plot.clone());
    let core = match centre {
        Centre::Bandstand => {
            block.things.push(Thing::facing(
                Fixture::Bandstand,
                middle,
                way_out(&plot, corners, middle),
                0,
            ));
            4.2
        }
        Centre::Statue => {
            block.things.push(Thing::facing(
                Fixture::Statue,
                middle,
                way_out(&plot, corners, middle),
                0,
            ));
            2.2
        }
        Centre::Fountain => {
            block.buildings.push(Building::new(
                middle,
                Vec2::X,
                Vec2::splat(5.4),
                1.0,
                0.0,
                Style::Fountain,
            ));
            3.0
        }
    };
    // Paths: from the longest street sides straight to the middle.
    let n = corners.len();
    let mut gates: Vec<(Vec2, f32)> = (0..n)
        .filter(|&i| corners[i].street)
        .map(|i| (corners[i].at, corners[(i + 1) % n].at))
        .filter(|(a, b)| a.distance(*b) > 12.0)
        .map(|(a, b)| {
            // Across from the middle where that is on the side.
            let along = (b - a).normalize_or_zero();
            let t = (middle - a)
                .dot(along)
                .clamp(a.distance(b) * 0.25, a.distance(b) * 0.75);
            (a + along * t, a.distance(b))
        })
        .collect();
    gates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut paths: Vec<(Vec2, Vec2)> = Vec::new();
    for (gate, _) in gates {
        let way = (gate - middle).normalize_or(Vec2::X);
        let apart = |(from, to): &(Vec2, Vec2)| (*to - *from).normalize_or_zero().dot(way) < 0.6;
        let clear = (1..10).all(|i| inside(&plot, middle.lerp(gate, i as f32 / 10.0)));
        if paths.len() < 5 && clear && paths.iter().all(apart) {
            paths.push((middle, gate));
        }
    }
    for &(from, to) in &paths {
        let along = (to - from).normalize_or(Vec2::X);
        let (side, to) = (along.perp() * PATH / 2.0, to + along * 1.5);
        block
            .paths
            .push(vec![from - side, to - side, to + side, from + side]);
    }
    let off_paths = |at: Vec2| {
        (paths.iter())
            .map(|(a, b)| segment_distance(at, *a, *b))
            .fold(f32::INFINITY, f32::min)
            - PATH / 2.0
    };

    railings(block, corners, &paths);

    // Benches and lamps round the middle, looking in.
    let seats = (round * TAU / 3.6) as usize;
    for (i, at) in ring(round - 0.7, seats).into_iter().enumerate() {
        if off_paths(at) < 1.2 || round - core < 2.4 {
            continue;
        }
        let fixture = match i % 4 {
            0 | 2 => Fixture::TownBench,
            1 => Fixture::StreetLamp,
            _ => Fixture::Topiary,
        };
        block
            .things
            .push(Thing::facing(fixture, at, middle - at, 0));
    }
    // A hedge behind them, open to the paths.
    let hedges = (TAU * (round + 0.6) / 2.4) as usize;
    for at in ring(round + 0.6, hedges) {
        if off_paths(at) > 1.0 {
            block
                .things
                .push(Thing::facing(Fixture::Hedge, at, middle - at, 0));
        }
    }
    // Beds, benches and lamps along the paths.
    for &(from, to) in &paths {
        let along = (to - from).normalize_or(Vec2::X);
        let length = from.distance(to);
        let mut t = round + 3.2;
        let mut i = 0;
        while t < length - 2.5 {
            for side in [-1.0, 1.0] {
                let out = along.perp() * side;
                let beside = |off: f32| from + along * t + out * (PATH / 2.0 + off);
                match i % 3 {
                    0 => block.things.push(Thing::new(
                        Fixture::FlowerBed,
                        beside(1.0),
                        along,
                        rng.next() as u32,
                    )),
                    1 => block
                        .things
                        .push(Thing::facing(Fixture::TownBench, beside(0.6), -out, 0)),
                    _ if side > 0.0 => {
                        block
                            .things
                            .push(Thing::new(Fixture::StreetLamp, beside(0.5), along, 0));
                    }
                    _ => block
                        .things
                        .push(Thing::new(Fixture::LitterBin, beside(0.5), along, 0)),
                }
            }
            t += 4.2;
            i += 1;
        }
    }
    let mut play = None;
    if area(&plot) > PLAYGROUND {
        // The lawn with the most room to itself.
        let spot = (0..24)
            .map(|i| {
                let out = Vec2::from_angle(i as f32 / 24.0 * TAU);
                middle + out * (round + 9.0)
            })
            .filter(|at| inside(&plot, *at))
            .map(|at| (off_paths(at).min(depth(&plot, at)), at))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(room, _)| *room > 6.0);
        if let Some((_, at)) = spot {
            let toward = (middle - at).normalize_or(Vec2::X);
            let side = toward.perp();
            for (fixture, along, look) in [
                (Fixture::Swings, -3.2, toward),
                (Fixture::Slide, 2.6, toward),
            ] {
                let at = at + side * along;
                block.things.push(Thing::facing(fixture, at, look, 0));
            }
            let bench = at + toward * 5.0;
            block
                .things
                .push(Thing::facing(Fixture::TownBench, bench, -toward, 0));
            play = Some(at);
        }
    }
    // One kind of tree in a row inside the railings, and a few on the lawns.
    let species = if rng.unit() < 0.7 {
        Species::Broadleaf
    } else {
        Species::Pioneer
    };
    let look = species.mark(rng.next() as u32);
    let free = |block: &Block, at: Vec2, apart: f32| {
        inside(&plot, at)
            && off_paths(at) > 2.4
            && at.distance(middle) > round + 3.0
            && play.is_none_or(|play| play.distance(at) > 7.5)
            && block
                .trees
                .iter()
                .all(|(tree, _)| tree.distance(at) > apart)
    };
    for i in 0..n {
        let (a, b) = (corners[i].at, corners[(i + 1) % n].at);
        let along = (b - a).normalize_or_zero();
        let count = (a.distance(b) / 8.0) as usize;
        for k in 0..count {
            let at = a + (b - a) * ((k as f32 + 0.5) / count as f32) + along.perp() * 3.4;
            if free(block, at, 6.0) {
                block.trees.push((at, Some(look)));
            }
        }
    }
    let lawn = (area(&plot) / 420.0) as usize;
    for _ in 0..lawn * 3 {
        let out = Vec2::from_angle(rng.unit() * TAU) * (round + 4.0 + rng.unit() * room * 1.6);
        let at = middle + out;
        let kind = if rng.unit() < 0.5 {
            Species::Broadleaf
        } else {
            Species::Pioneer
        };
        if depth(&plot, at) > 6.0 && free(block, at, 10.0) {
            block.trees.push((at, Some(kind.mark(rng.next() as u32))));
        }
    }
}

/// The way from the middle to the nearest street side.
fn way_out(plot: &[Vec2], corners: &[Corner], middle: Vec2) -> Vec2 {
    let n = corners.len();
    (0..n)
        .filter(|&i| corners[i].street)
        .map(|i| plot[i].midpoint(plot[(i + 1) % n]) - middle)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .unwrap_or(Vec2::Y)
        .normalize_or(Vec2::Y)
}

/// Iron railings round the edge, open at each path between stone gate posts.
fn railings(block: &mut Block, corners: &[Corner], paths: &[(Vec2, Vec2)]) {
    let n = corners.len();
    for i in 0..n {
        let (a, b) = (corners[i].at, corners[(i + 1) % n].at);
        let length = a.distance(b);
        let along = (b - a).normalize_or_zero();
        let inward = along.perp() * 0.25;
        let mut gaps: Vec<f32> = (paths.iter())
            .filter(|(_, gate)| segment_distance(*gate, a, b) < 0.5)
            .map(|(_, gate)| (*gate - a).dot(along))
            .collect();
        gaps.sort_by(f32::total_cmp);
        let half = PATH / 2.0 + 0.5;
        let mut from = 0.0;
        for gap in gaps {
            for side in [-half, half] {
                let at = a + along * (gap + side) + inward;
                block
                    .things
                    .push(Thing::new(Fixture::GatePost, at, along, 0));
            }
            let (start, end) = (a + along * from, a + along * (gap - half));
            if gap - half > from {
                let pieces = run(Fixture::ParkFence, start + inward, end + inward, RAILING, 0);
                block.things.extend(pieces);
            }
            from = gap + half;
        }
        if length > from {
            let start = a + along * from;
            let pieces = run(Fixture::ParkFence, start + inward, b + inward, RAILING, 0);
            block.things.extend(pieces);
        }
    }
}
