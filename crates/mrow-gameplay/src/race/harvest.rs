//! The race to ruin a harvest (`RaceKind::Harvest`): what the car knocks down
//! in the fields counts toward it, more in a quick row, and so does what the
//! raiders who guard it (`race/hounds.rs`) crash through or blow up in. It is
//! won once all is ruined, unless they wreck the car first.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict, hounds::Hound, wreck::Burnt};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    terrain::{Biome, Fixture, Knocked, PropKind, TerrainHeight, lies_on},
};

/// How whole the car must be at the end for gold and silver.
pub(super) const WHOLE: [f32; 2] = [0.7, 0.35];
/// What has to be ruined, in the measure of `worth`.
const HARVEST: f32 = 220.0;
/// Seconds between two hits that still belong to one row, what each adds to
/// what the next is worth, and the most that comes to.
const ROW: f32 = 2.5;
const EACH: f32 = 0.2;
const MOST: f32 = 3.0;
/// What a raider that wrecks itself counts for.
const RAIDER: f32 = 6.0;
/// Things further from every car than this were not their doing.
const REACH: f32 = 12.0;

/// The row of hits the player is on.
#[derive(Default)]
pub(super) struct Row {
    hits: u32,
    /// Seconds left to go on with it.
    left: f32,
    /// What is ruined so far.
    ruined: f32,
}

/// How much of the harvest a thing is, on its own.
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
    cars: Query<&Transform, Or<(With<Car>, With<Hound>)>>,
    burnt: Query<(), (With<Hound>, Added<Burnt>)>,
) {
    if entry.0.kind != RaceKind::Harvest || race.phase != RacePhase::Running {
        knocked.clear();
        *row = Row::default();
        return;
    }
    let dt = time.delta_secs();
    row.left -= dt;
    if row.left <= 0.0 {
        row.hits = 0;
    }
    let mut gained = RAIDER * burnt.iter().count() as f32;
    for hit in knocked.read() {
        let worth = worth(hit.kind);
        if worth <= 0.0
            || cars
                .iter()
                .all(|car| hit.at.distance(car.translation) > REACH)
        {
            continue;
        }
        let more = (1.0 + EACH * row.hits as f32).min(MOST);
        gained += worth * more;
        row.hits += 1;
        row.left = ROW;
    }
    if gained > 0.0 {
        row.ruined += gained;
        let gain = 0.2 + 0.03 * row.hits.min(12) as f32;
        commands.write_message(SoundCue::flat(Sfx::Checkpoint).gain(gain));
    }
    race.note = Some(RaceNote::Ruined {
        share: (row.ruined / HARVEST).min(1.0),
        hits: row.hits,
    });
    if row.ruined >= HARVEST && race.verdict.is_none() {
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
