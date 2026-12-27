//! The race against the swamps' ghost (`RaceKind::Duel`), which glides
//! straight to the finish over whatever lies between. Once it is beaten, it
//! drives the player's own best run instead, kept in `shadow.txt`: the race
//! on the first line, then a place per line, `EVERY` seconds apart.

use bevy::prelude::*;
use mrow_core::storage::{DataFile, Storage};

use super::{
    Challenge, Course, Race, RaceEntry, RaceKind, RaceNote, RacePhase, course::START_LINE,
};
use crate::{car::Car, swamp::GhostRun};

/// How long the ghost takes, as a multiple of a clean drive's time.
const PATIENT: f32 = 1.3;
/// Shares of that the medals allow.
const MEDALS: [f32; 3] = [0.8, 0.9, 1.0];
/// Seconds it takes to get up to speed.
const STARTING: f32 = 4.0;
/// How far beside the player it waits on the grid.
const BESIDE: f32 = 5.0;
const EVERY: f32 = 0.2;

/// The player's best run, and the one under way.
#[derive(Resource, Debug, Default)]
pub(super) struct Shadow {
    race: String,
    best: Vec<Vec2>,
    now: Vec<Vec2>,
    kept: bool,
}

fn key(race: &Challenge) -> String {
    format!("{}@{}", race.id, race.seed)
}

pub(super) fn load(storage: Res<Storage>, mut shadow: ResMut<Shadow>) {
    let text = match storage.read(DataFile::Shadow) {
        Ok(text) => text.unwrap_or_default(),
        Err(error) => {
            warn!("Could not read the best run: {error}");
            return;
        }
    };
    let mut lines = text.lines();
    shadow.race = lines.next().unwrap_or_default().to_owned();
    shadow.best = lines
        .filter_map(|line| {
            let (x, z) = line.split_once(' ')?;
            Some(Vec2::new(x.parse().ok()?, z.parse().ok()?)).filter(|at| at.is_finite())
        })
        .collect();
}

/// Seconds the ghost takes, and the medal times.
pub(super) fn times(par: f32) -> (f32, [f32; 3]) {
    (par * PATIENT, MEDALS.map(|share| par * PATIENT * share))
}

/// Where the ghost is `clock` seconds in, on its own way.
fn straight(course: &Course, clock: f32, takes: f32) -> Vec2 {
    let from = course.at(START_LINE).xz();
    let to = course.gates.last().map_or(from, |gate| gate.at.xz());
    // As far as at an even speed that it needs `STARTING` seconds to reach.
    let gone = if clock < STARTING {
        clock * clock / (2.0 * STARTING)
    } else {
        clock - STARTING * 0.5
    };
    from.lerp(to, (gone / (takes - STARTING * 0.5)).min(1.0))
}

fn along(run: &[Vec2], clock: f32) -> Option<Vec2> {
    let place = clock / EVERY;
    let index = (place as usize).min(run.len().checked_sub(1)?);
    let next = run[(index + 1).min(run.len() - 1)];
    Some(run[index].lerp(next, (place - index as f32).min(1.0)))
}

/// Sends the ghost on its way, and notes the player's.
pub(super) fn run(
    entry: Res<RaceEntry>,
    storage: Res<Storage>,
    mut race: ResMut<Race>,
    mut shadow: ResMut<Shadow>,
    mut ghost: ResMut<GhostRun>,
    cars: Query<&Transform, With<Car>>,
) {
    if entry.0.kind != RaceKind::Duel {
        ghost.0 = None;
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let here = car.translation.xz();
    let own = shadow.race == key(&entry.0) && !shadow.best.is_empty();
    match race.phase {
        RacePhase::Grid(_) => {
            shadow.now.clear();
            shadow.kept = false;
            let way = race.course.direction(START_LINE).xz();
            ghost.0 = Some((here + way.perp() * BESIDE, way * 0.01));
        }
        RacePhase::Running => {
            if race.clock >= shadow.now.len() as f32 * EVERY {
                shadow.now.push(here);
            }
            let takes = race.targets.map_or(60.0, |targets| targets[2]);
            let place = |clock: f32| {
                own.then(|| along(&shadow.best, clock))
                    .flatten()
                    .unwrap_or_else(|| straight(&race.course, clock, takes))
            };
            let at = place(race.clock);
            let velocity = (place(race.clock + 0.5) - at) * 2.0;
            ghost.0 = Some((at, velocity));
            let left = race.remaining(here, race.along) - race.remaining(at, race.along);
            race.trains.clear();
            race.trains.push(at);
            race.note = Some(if left > 0.0 {
                RaceNote::GhostAhead(left)
            } else {
                RaceNote::GhostBehind(-left)
            });
        }
        RacePhase::Over(outcome) => {
            if shadow.kept {
                return;
            }
            shadow.kept = true;
            if !outcome.record || entry.0.is_custom() {
                return;
            }
            shadow.now.push(here);
            shadow.best = std::mem::take(&mut shadow.now);
            shadow.race = key(&entry.0);
            let places = (shadow.best.iter()).map(|at| format!("{:.1} {:.1}\n", at.x, at.y));
            let text = format!("{}\n{}", shadow.race, places.collect::<String>());
            if let Err(error) = storage.write(DataFile::Shadow, &text) {
                warn!("Could not save the best run: {error}");
            }
        }
    }
}
