//! Where a town's railway station stands: on level, dry ground just outside
//! the town, away from the roads into it, its track running past the town
//! the way its lines go.

use bevy::prelude::*;

use super::{
    land::{Lattice, Lie, STEP, View, point_of},
    route::HEADINGS,
};
use crate::terrain::{TerrainHeight, Town, WATER_LEVEL, smoothstep};

/// Half the length of a station's level track, and of its platforms. The
/// track runs on straight to `Stop::gate`.
pub(super) const LEVEL: f32 = 90.0;
pub const PLATFORM: f32 = 70.0;
/// Height of the platforms over the bed.
pub const PLATFORM_TOP: f32 = 1.15;
/// How far past the town's edge no yard may lie ahead of a way out, in
/// metres: the driveway and the first steps after it are straight, and the
/// road then needs room to bend past the platforms (`roads/route.rs`).
const AHEAD: f32 = 100.0;
/// How far from the yard that way keeps: half a road, its shoulder and some
/// room.
const WAY_CLEAR: f32 = 8.0;
/// Metres between the points of it that are looked at.
const PACE: f32 = 6.0;
/// The most the land along a station may rise and fall.
const UNEVEN: f32 = 14.0;

/// A town's railway station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// The middle of its track, at the height of the bed.
    pub middle: Vec3,
    /// Unit vector along the track, on toward the next town.
    pub along: Vec2,
    /// Unit vector from the track toward the town.
    pub town: Vec2,
    /// `along` as one of the `HEADINGS`, and the middle on the lattice.
    pub(super) heading: usize,
    pub(super) cell: IVec2,
}

impl Stop {
    /// Half the length of its yard, and how far that reaches across the
    /// track, away from the town and toward it.
    pub const HALF_LENGTH: f32 = 78.0;
    pub const YARD: (f32, f32) = (-10.0, 27.0);

    /// The lattice point where the station's straight track ends, before it
    /// or after.
    pub(super) fn gate(&self, after: bool) -> IVec2 {
        self.cell + HEADINGS[self.heading] * if after { 2 } else { -2 }
    }
}

/// The best place for the station of `town`, whose lines lead to the towns
/// at `ends`.
pub(super) fn place(
    town: &Town,
    ends: [Option<Vec2>; 2],
    lattice: &Lattice,
    height: &TerrainHeight,
) -> Option<Stop> {
    let center = town.site.center;
    let ways = ends.map(|end| end.map(|end| (end - center).normalize_or(Vec2::X)));
    // The way trains go through, and the side of the town they pass on.
    let through = ways[1].unwrap_or_default() - ways[0].unwrap_or_default();
    let through = through.try_normalize()?;
    let side = ways[1].unwrap_or_default() + ways[0].unwrap_or_default();
    let entrances = town.entrances();
    let ways_out: Vec<Vec2> = (entrances.iter())
        .flat_map(|entrance| {
            let end = town.site.edge(entrance) + entrance.out * AHEAD;
            let paces = (entrance.inner.distance(end) / PACE).ceil().max(1.0);
            (0..=paces as u32).map(move |i| entrance.inner.lerp(end, i as f32 / paces))
        })
        .collect();
    let middle = (center / STEP).round().as_ivec2();
    let mut land = View::new(lattice, height, middle - 40, middle + 40);
    let mut best: Option<(f32, Stop)> = None;
    for (heading, step) in HEADINGS.into_iter().enumerate() {
        let along = step.as_vec2().normalize();
        let turned = 1.0 - along.dot(through);
        if turned > 1.0 {
            continue;
        }
        for out in [along.perp(), -along.perp()] {
            for slide in [-240.0, -120.0, 0.0, 120.0, 240.0] {
                let spots = |away: f32| {
                    let cell = ((center + out * away + along * slide) / STEP)
                        .round()
                        .as_ivec2();
                    (cell, [-2, -1, 0, 1, 2].map(|i| point_of(cell + step * i)))
                };
                // As near as the town's own ground lets it.
                let Some((cell, line)) = (6..20)
                    .map(|away| spots(away as f32 * STEP))
                    .find(|(_, line)| line.iter().all(|&at| !town.reaches(at - out * 28.0)))
                else {
                    continue;
                };
                let mut stop = Stop {
                    middle: line[2].extend(0.0).xzy(),
                    along,
                    town: -out,
                    heading,
                    cell,
                };
                if (ways_out.iter()).any(|&at| stop.covers(at, WAY_CLEAR)) {
                    continue;
                }
                let beside_road = entrances
                    .iter()
                    .filter(|entrance| {
                        // Where the road out would cross the track.
                        let to = line[2] - entrance.inner;
                        let across = entrance.out.dot(out);
                        across > 0.1 && {
                            let at = entrance.out * (to.dot(out) / across) - to;
                            at.dot(along).abs() < PLATFORM + 30.0
                        }
                    })
                    .count() as f32;
                let mut cost = 220.0 * turned
                    + 260.0 * beside_road
                    + line[2].distance(center) * 0.25
                    + 60.0 * (1.0 - side.dot(out))
                    + 120.0 * smoothstep(0.0, 1.0, turned);
                if best.as_ref().is_some_and(|(least, _)| cost >= *least) {
                    continue;
                }
                let ground = line.map(|at| height.raw(at.x, at.y));
                let low = ground.into_iter().fold(f32::INFINITY, f32::min);
                let high = ground.into_iter().fold(f32::NEG_INFINITY, f32::max);
                let wet = |at: &Vec2| height.near_water(*at, 40.0);
                cost += (high - low) * 8.0;
                if low < WATER_LEVEL + 3.0
                    || high - low > UNEVEN
                    || best.as_ref().is_some_and(|(least, _)| cost >= *least)
                    || line.iter().any(wet)
                    || (-2..=2).any(|i| land.at(cell + step * i).lie != Lie::Open)
                    // Its lines must be able to get away.
                    || ends.iter().zip([-1, 1]).any(|(end, way)| {
                        let blocked = |i: i32| {
                            matches!(land.at(cell + step * way * i).lie, Lie::Water | Lie::Built)
                        };
                        end.is_some() && (3..=5).any(blocked)
                    })
                {
                    continue;
                }
                stop.middle.y = ground[1..4].iter().sum::<f32>() / 3.0;
                best = Some((cost, stop));
            }
        }
    }
    best.map(|(_, stop)| stop)
}
