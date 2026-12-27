//! The race against a clock that only smashing things keeps going
//! (`RaceKind::Harvest`): what the car knocks down in the fields adds time,
//! more in a quick row, and ever less as the race goes on.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    terrain::{Biome, Fixture, Knocked, PropKind, TerrainHeight, lies_on},
};

/// Seconds on the clock at the start, which is also the most it holds, and
/// how long to last for each medal.
pub(super) const CLOCK: f32 = 60.0;
pub(super) const MEDALS: [f32; 3] = [200.0, 130.0, 80.0];
/// Seconds after which things are worth half.
const HALVED: f32 = 60.0;
/// Seconds between two hits that still belong to one row, what each adds to
/// what the next is worth, and the most that comes to.
const ROW: f32 = 2.5;
const EACH: f32 = 0.2;
const MOST: f32 = 3.0;
/// Things further from the car than this were not its doing.
const REACH: f32 = 12.0;
/// Seconds a gain stays on the screen.
const SHOWN: f32 = 1.4;

/// The row of hits the player is on.
#[derive(Default)]
pub(super) struct Row {
    hits: u32,
    /// Seconds left to go on with it, and to show what it gained.
    left: f32,
    shown: f32,
    gained: f32,
}

/// Seconds a thing is worth at the start, on its own.
fn worth(kind: PropKind) -> f32 {
    match kind {
        PropKind::Haystack => 2.0,
        PropKind::Bale => 1.5,
        PropKind::Potatoes => 1.2,
        PropKind::Tree => 0.8,
        PropKind::Fence => 0.4,
        PropKind::Bush | PropKind::Reeds => 0.2,
        PropKind::Table | PropKind::Rail | PropKind::Rock => 0.8,
        PropKind::Structure(_) => 4.0,
        PropKind::Fixture(fixture) => match fixture {
            Fixture::Tractor => 10.0,
            Fixture::HayWagon | Fixture::Trailer => 7.0,
            Fixture::FarmStand | Fixture::HuntingStand => 5.0,
            Fixture::Fern
            | Fixture::Weeds
            | Fixture::Flowers
            | Fixture::Branches
            | Fixture::MossRock => 0.0,
            _ => 1.0,
        },
    }
}

pub(super) fn run(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut knocked: MessageReader<Knocked>,
    mut row: Local<Row>,
    cars: Query<&Transform, With<Car>>,
) {
    if entry.0.kind != RaceKind::Harvest || race.phase != RacePhase::Running {
        knocked.clear();
        *row = Row::default();
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let dt = time.delta_secs();
    row.left -= dt;
    row.shown -= dt;
    if row.left <= 0.0 {
        row.hits = 0;
    }
    let mut left = race.left.unwrap_or(CLOCK) - dt;
    let tired = HALVED / (HALVED + race.clock);
    let mut gained = 0.0;
    for hit in knocked.read() {
        let worth = worth(hit.kind);
        if worth <= 0.0 || hit.at.distance(car.translation) > REACH {
            continue;
        }
        let more = (1.0 + EACH * row.hits as f32).min(MOST);
        gained += worth * more * tired;
        row.hits += 1;
        row.left = ROW;
    }
    if gained > 0.0 {
        // What is gained in one go is told in one sum.
        row.gained = if row.shown > 0.0 {
            row.gained + gained
        } else {
            gained
        };
        row.shown = SHOWN;
        left = (left + gained).min(CLOCK);
        let gain = 0.2 + 0.03 * row.hits.min(12) as f32;
        commands.write_message(SoundCue::flat(Sfx::Checkpoint).gain(gain));
    }
    race.left = Some(left);
    race.note = Some(if row.shown > 0.0 {
        RaceNote::Gained {
            seconds: row.gained,
            hits: row.hits,
        }
    } else {
        RaceNote::SmashOn
    });
    if left <= 0.0 && race.verdict.is_none() {
        race.verdict = Some(Verdict::Won(race.clock));
    }
}

/// A line through the middle of the fields with the most on them, near the
/// world's start.
pub(super) fn fields(height: &TerrainHeight) -> Option<[Vec2; 2]> {
    const CELL: f32 = 200.0;
    const CELLS: i32 = 25;
    const HALF: f32 = 250.0;
    /// Squares to each side of the middle that are looked at, and how wide.
    const SIDE: i32 = 7;
    const SQUARE: f32 = 60.0;
    let farmed = |at: Vec2| height.biome_weights(at)[Biome::FARMLAND] > 0.6;
    let mut best: Option<(f32, Vec2)> = None;
    for x in -CELLS..=CELLS {
        for z in -CELLS..=CELLS {
            let middle = IVec2::new(x, z).as_vec2() * CELL;
            if !farmed(middle) {
                continue;
            }
            let score: f32 = (-SIDE..=SIDE)
                .flat_map(|x| (-SIDE..=SIDE).map(move |z| IVec2::new(x, z)))
                .map(|step| middle + step.as_vec2() * SQUARE)
                .filter_map(|at| {
                    let (_, share) = lies_on(&height.farmland.field(at))?;
                    farmed(at).then_some(share)
                })
                .sum();
            if best.is_none_or(|(most, _)| score > most) {
                best = Some((score, middle));
            }
        }
    }
    let (_, middle) = best?;
    let way = height.farmland.field(middle).rows * HALF;
    Some([middle - way, middle + way])
}
