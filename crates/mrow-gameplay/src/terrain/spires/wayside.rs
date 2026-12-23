//! What people left along the sea road: lanterns that light the way through
//! the mist, on posts along the bank and on the viaducts' parapets; rune
//! stones at each end and where the land changes, cairns, shrines looking
//! over open water, and boats drawn up on the shore. Here and there
//! something hints at what lives in the deep.

use bevy::prelude::*;

use super::{
    Crossing,
    course::{Beat, Point, STEP},
    noise::between,
    pier::{self, Pier},
    viaduct::{PARAPET, ROADWAY},
};
use crate::terrain::{
    CHUNK_SIZE, ChunkCoord, PropKind, PropPlacement, SplitMix, TerrainHeight, WATER_LEVEL,
    fixtures::Fixture,
};

/// Metres between lanterns, in the open and between walls.
const LANTERNS: (f32, f32) = (36.0, 25.0);
/// How far from the middle of the road the posts stand.
const VERGE: f32 = 5.3;

/// One thing standing by the road, in the crossing's frame.
pub(super) struct Stand {
    fixture: Fixture,
    at: Vec2,
    /// Its height, where it does not stand on the ground.
    y: Option<f32>,
    /// The way its local X points.
    faces: Vec2,
    variant: u32,
}

/// Everything along the road of `crossing`.
pub(super) fn along(crossing: &Crossing) -> Vec<Stand> {
    let course = &crossing.course;
    let rng = &mut SplitMix::new(crossing.seed, IVec2::new(77, 3));
    let length = course.points.len() as f32 * STEP;
    let mut stands = Vec::new();
    let mut s = 12.0;
    let mut side = 1.0;
    while s < length - 8.0 {
        let point = course.at(s);
        let variant = rng.next() as u32;
        if point.bridge > 0.98 {
            for side in [-1.0, 1.0] {
                stands.push(Stand {
                    fixture: Fixture::ParapetLantern,
                    at: point.beside(side * (ROADWAY + 0.275)),
                    y: Some(point.y + PARAPET),
                    faces: point.ahead,
                    variant,
                });
            }
        } else if point.bridge < 0.02 {
            stands.push(beside(Fixture::SeaLantern, &point, side * VERGE, variant));
        }
        side = -side;
        s += LANTERNS.1 + (LANTERNS.0 - LANTERNS.1) * point.open;
    }
    // A pair of stones where the road leaves the land.
    for s in [70.0, length - 70.0] {
        for side in [-7.6, 7.6] {
            let variant = rng.next() as u32;
            stands.push(beside(Fixture::RuneStone, &course.at(s), side, variant));
        }
    }
    let mut put = |fixture: Fixture, from: f32, away: (f32, f32), dry: (f32, f32)| {
        let spot = (0..60).find_map(|i| {
            let point = course.at(from + (i / 2) as f32 * 4.0);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let away = side * between(rng, away.0, away.1);
            let at = point.beside(away);
            let above = crossing.ground_at(at) - WATER_LEVEL;
            let apart = |stand: &Stand| stand.at.distance(at) > 5.0;
            (point.bridge < 0.02
                && (dry.0..dry.1).contains(&above)
                && !crossing.in_rock(at, 1.8)
                && stands.iter().all(apart))
            .then_some((point, away))
        });
        if let Some((point, away)) = spot {
            let variant = rng.next() as u32;
            stands.push(beside(fixture, &point, away, variant));
        }
    };
    for stretch in &course.stretches {
        match stretch.beat {
            Beat::Shore => put(
                Fixture::Rowboat,
                stretch.from + 30.0,
                (12.0, 40.0),
                (0.1, 1.1),
            ),
            Beat::Lagoon | Beat::Falls => {
                put(
                    Fixture::WayShrine,
                    stretch.from + 10.0,
                    (7.6, 10.0),
                    (2.2, 9.0),
                );
                put(Fixture::Cairn, stretch.from + 30.0, (6.8, 9.0), (1.8, 9.0));
            }
            Beat::Slot | Beat::Gallery => {
                put(Fixture::Cairn, stretch.from, (6.4, 8.0), (1.8, 9.0));
            }
            Beat::Arch => put(Fixture::RuneStone, stretch.from, (6.8, 8.5), (1.8, 9.0)),
            Beat::Viaduct => put(
                Fixture::SerpentPillar,
                stretch.from - 24.0,
                (6.2, 7.6),
                (1.8, 14.0),
            ),
        }
    }
    let body = crossing.body();
    if let Some(pier) = &body.pier {
        at_the_pier(&mut stands, pier);
    }
    for spring in body.layout.springs.iter().filter(|spring| spring.cave) {
        if let Some(fall) = crossing.fall(spring) {
            stands.push(Stand {
                fixture: Fixture::SeaJaws,
                at: fall.foot - fall.out * 4.6,
                y: Some(WATER_LEVEL),
                faces: fall.out,
                variant: 0,
            });
        }
    }
    stands
}

/// The pier's halves, and lanterns and serpents where its deck begins.
fn at_the_pier(stands: &mut Vec<Stand>, pier: &Pier) {
    let mut stand = |fixture, along: f32, aside: f32, y, faces| {
        stands.push(Stand {
            fixture,
            at: pier.root + pier.way * along + pier.way.perp() * aside,
            y,
            faces,
            variant: 0,
        });
    };
    let deck = Some(pier::DECK);
    stand(Fixture::Pier, 0.0, 0.0, deck, pier.way);
    stand(Fixture::PierHead, pier::HALF, 0.0, deck, pier.way);
    for side in [-1.0, 1.0] {
        let inward = pier.way.perp() * -side;
        stand(Fixture::SerpentPillar, -5.5, side * 4.6, None, -pier.way);
        stand(Fixture::SeaLantern, -14.0, side * 5.0, None, inward);
    }
}

/// `fixture` standing `away` to the side of `point`, facing the road.
fn beside(fixture: Fixture, point: &Point, away: f32, variant: u32) -> Stand {
    Stand {
        fixture,
        at: point.beside(away),
        y: None,
        faces: point.ahead.perp() * -away.signum(),
        variant,
    }
}

/// What stands along a sea road on one chunk.
pub(in crate::terrain) fn placed(height: &TerrainHeight, coord: ChunkCoord) -> Vec<PropPlacement> {
    let Some(crossing) = height.biomes.crossing_near(coord.center(), CHUNK_SIZE) else {
        return Vec::new();
    };
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let (low, high) = (coord.center() - half, coord.center() + half);
    (crossing.wayside().iter())
        .filter_map(|stand| {
            let at = crossing.to_world(stand.at);
            if !(at.cmpge(low).all() && at.cmplt(high).all()) {
                return None;
            }
            let faces = crossing.turned(stand.faces);
            let y = stand.y.unwrap_or_else(|| height.height(at.x, at.y));
            Some(PropPlacement {
                kind: PropKind::Fixture(stand.fixture),
                position: (at - coord.center()).extend(y).xzy(),
                yaw: (-faces.y).atan2(faces.x),
                pitch: 0.0,
                scale: match stand.fixture {
                    // Big enough to fill the cave's mouth.
                    Fixture::SeaJaws => 1.4,
                    _ => 1.0,
                },
                variant: stand.variant,
            })
        })
        .collect()
}
