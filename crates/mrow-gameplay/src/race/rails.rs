//! Races with a train in them: to beat it to the next town, to run from it
//! on its own track, or to ride in on its roof. The course is taken from the
//! line between two towns, and the train keeps the race's time, not the
//! world's clock (`railways::Timetable`).

use std::sync::Arc;

use bevy::prelude::*;

use super::{
    Course, Loss, Race, RaceEntry, RaceKind, RaceNote, RacePhase, Verdict, course::START_LINE,
};
use crate::{
    car::Car,
    railways::{HALT, NOSE, Special, Timetable, on_roof, trip},
    terrain::{Line, SiteKind, TerrainHeight},
};

/// How far around the world's start a line is looked for.
const REACH: f32 = 2600.0;
/// Where on the line the course starts, so that the grid is just ahead of
/// the train in the station when it is behind, or beside its engine.
const RUN_FROM: f32 = 110.0;
const BOARD_FROM: f32 = 70.0;
/// How far from the line a car still counts as on it.
const TRACKSIDE: f32 = 7.0;
/// The train behind: how hard it pulls, and its speeds when close and far.
const CHASE_PULL: f32 = 2.8;
const CHASE: (f32, f32) = (39.0, 46.0);
const CHASE_GAP: f32 = 160.0;
/// Shares of the trip the medals of a ride allow off the roof.
const OFF_ROOF: [f32; 3] = [0.35, 0.5, 0.75];
/// The same of the trip for beating the train.
const AHEAD_OF_TRAIN: [f32; 3] = [0.86, 0.93, 1.0];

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
        RaceKind::Chased => [
            Some(Special {
                pull: CHASE_PULL,
                most: CHASE.0,
                ..ordinary
            }),
            Some(Special::new(end, HALT)),
        ],
        _ => [None, Some(ordinary)],
    };
    Timetable::of(line, trains)
}

/// Seconds the train takes, for the clock and the medals.
pub(super) fn times(kind: RaceKind, course: &Course) -> Option<(Option<f32>, [f32; 3])> {
    let line = course.line.as_ref()?;
    let trip = trip(line.length() - 2.0 * HALT);
    match kind {
        RaceKind::Train => Some((Some(trip), AHEAD_OF_TRAIN.map(|share| trip * share))),
        RaceKind::Stowaway => Some((None, OFF_ROOF.map(|share| trip * share))),
        _ => None,
    }
}

/// Lets the trains go, and tells the race how it stands with them.
pub(super) fn watch(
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
    race.trains.clear();
    for train in timetable.trains.iter_mut().flatten() {
        train.go = running;
        race.trains.push(line.at(train.x).xz());
    }
    if !running {
        return;
    }
    match entry.0.kind {
        RaceKind::Chased => {
            let Some(train) = &mut timetable.trains[0] else {
                return;
            };
            let along = race.along() + RUN_FROM - START_LINE;
            let gap = along - (train.x + NOSE);
            let far = (gap / CHASE_GAP).clamp(0.0, 1.0);
            train.most = CHASE.0 + (CHASE.1 - CHASE.0) * far;
            let off = at.xz().distance(line.at(along).xz());
            race.note = Some(if off > TRACKSIDE {
                RaceNote::OffTrack
            } else {
                RaceNote::TrainBehind(gap.max(0.0))
            });
            if gap < 0.0 {
                race.verdict = Some(Verdict::Lost(Loss::Caught));
            }
        }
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
