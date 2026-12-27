//! Races with a train in them: to beat it to the next town, to run from it
//! on its own track, or to ride in on its roof. The course is taken from the
//! line between two towns (`race/chase.rs` has more on the one behind), and the train keeps the race's time, not the
//! world's clock (`railways::Timetable`).

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict,
    chase::{self, RUN_FROM},
    course::START_LINE,
};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    railways::{HALT, NOSE, Special, Timetable, on_roof},
    terrain::{Line, SiteKind, TerrainHeight},
};

/// How far around the world's start a line is looked for.
const REACH: f32 = 2600.0;
/// Where on the line the grid is, so that it is beside the engine.
const BOARD_FROM: f32 = 70.0;
/// Shares of the trip the medals of a ride allow off the roof.
const OFF_ROOF: [f32; 3] = [0.35, 0.5, 0.75];
/// The same of the trip for beating the train.
const AHEAD_OF_TRAIN: [f32; 3] = [0.88, 0.94, 1.0];
/// The train to beat is in a hurry: its speed, and how hard it pulls.
const HURRY: (f32, f32) = (36.0, 1.2);

/// The train with a stowaway: how fast it goes (m/s) from which share of the
/// way on, and how hard it pulls. Slow at first, to get aboard.
const PACES: [(f32, f32); 9] = [
    (0.0, 18.0),
    (0.09, 32.0),
    (0.27, 20.0),
    (0.36, 42.0),
    (0.5, 17.0),
    (0.57, 36.0),
    (0.7, 25.0),
    (0.78, 46.0),
    (0.9, 28.0),
];
const LIVELY: f32 = 3.2;
/// What it goes at on the whole, to time it.
const OVERALL: f32 = 26.0;

/// The course of such a race, on the line nearest `wanted` metres long.
pub(super) fn course(height: &TerrainHeight, kind: RaceKind, wanted: f32) -> Option<Course> {
    let mut lines = (height.railways).lines_near(Vec2::splat(-REACH), Vec2::splat(REACH), height);
    let off = |line: &Arc<Line>| (line.length() - wanted).abs();
    lines.sort_by(|a, b| off(a).total_cmp(&off(b)));
    lines
        .into_iter()
        .find_map(|line| along_line(height, kind, line))
}

fn along_line(height: &TerrainHeight, kind: RaceKind, line: Arc<Line>) -> Option<Course> {
    let [from, to] = line.stops;
    let end = line.length() - HALT;
    let on_line = |first: f32| {
        let count = ((end - first) / 4.0) as usize;
        (0..=count)
            .map(|index| line.at(first + index as f32 * 4.0))
            .collect::<Vec<_>>()
    };
    let mut course = match kind {
        RaceKind::Train => {
            let there = to.middle.xz();
            let mut way = height.roads.way(
                from.middle.xz(),
                false,
                |_, site| site.kind == SiteKind::Town && site.center.distance(there) < 700.0,
                height,
            )?;
            let nearest = (0..way.len()).min_by(|a, b| {
                let off = |index: usize| way[index].xz().distance(there);
                off(*a).total_cmp(&off(*b))
            })?;
            way.truncate(nearest + 1);
            Course::by_road(&way)?
        }
        RaceKind::Chased => Course::by_line(on_line(RUN_FROM - START_LINE), true)?,
        _ => Course::by_line(on_line(BOARD_FROM - START_LINE), false)?,
    };
    course.line = Some(line);
    Some(course)
}

/// The trains such a race sets off with, by track: the left and the right.
pub(super) fn timetable(kind: RaceKind, course: &Course) -> Timetable {
    let Some(line) = &course.line else {
        return Timetable::default();
    };
    let end = line.length() - HALT;
    let ordinary = Special::new(HALT, end);
    let trains = match kind {
        RaceKind::Chased => chase::trains(ordinary, end),
        RaceKind::Train => {
            let hurried = Special {
                most: HURRY.0,
                pull: HURRY.1,
                ..ordinary
            };
            [None, Some(hurried)]
        }
        _ => {
            let lively = Special {
                most: OVERALL,
                pull: LIVELY,
                ..ordinary
            };
            [None, Some(lively)]
        }
    };
    Timetable::of(line, trains)
}

/// Seconds the train takes, for the clock and the medals.
pub(super) fn times(kind: RaceKind, course: &Course) -> Option<(Option<f32>, [f32; 3])> {
    let trip = timetable(kind, course).trains[1]?.trip();
    match kind {
        RaceKind::Train => Some((Some(trip), AHEAD_OF_TRAIN.map(|share| trip * share))),
        RaceKind::Stowaway => Some((None, OFF_ROOF.map(|share| trip * share))),
        _ => None,
    }
}

/// Lets the trains go, and tells the race how it stands with them.
pub(super) fn watch(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    mut race: ResMut<Race>,
    mut timetable: ResMut<Timetable>,
    cars: Query<&Transform, With<Car>>,
) {
    let Some(line) = race.course.line.clone() else {
        return;
    };
    let Ok(car) = cars.single() else {
        return;
    };
    let running = race.phase == RacePhase::Running;
    let at = car.translation;
    if entry.0.kind == RaceKind::Stowaway
        && let Some(train) = &mut timetable.trains[1]
    {
        let share = (train.x - HALT) / (train.end - HALT).max(1.0);
        let pace = PACES.iter().rev().find(|(from, _)| share >= *from);
        let speed = pace.map_or(PACES[0].1, |(_, speed)| *speed);
        if running && (speed - train.most).abs() > 0.5 && race.clock > 1.0 {
            // It says so.
            let engine = line.at(train.x + NOSE) + Vec3::Y * 4.0;
            commands.write_message(SoundCue::at(Sfx::TrainWhistle, engine).gain(0.7));
        }
        train.most = speed;
    }
    race.trains.clear();
    for train in timetable.trains.iter_mut().flatten() {
        train.go = running;
        race.trains.push(line.at(train.x).xz());
    }
    if !running {
        return;
    }
    match entry.0.kind {
        RaceKind::Stowaway => {
            let Some(train) = &timetable.trains[1] else {
                return;
            };
            let aboard = on_roof(&line, 1.0, train.x, at);
            if aboard {
                race.aboard += time.delta_secs();
            }
            race.note = Some(if aboard {
                RaceNote::OnRoof(race.aboard)
            } else {
                RaceNote::OffRoof
            });
            if train.arrived() {
                race.verdict = Some(if aboard {
                    Verdict::Won((race.clock - race.aboard).max(0.0))
                } else {
                    Verdict::Lost(Loss::LeftBehind)
                });
            }
        }
        _ => {}
    }
}
