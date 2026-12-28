//! Keeps how every car did in every race that was driven to its end, in
//! `drives.txt`, to balance the cars by. `tools/car_stats.py` sums it up.
//! One line per car: `<race>@<world> <who> <car> <levels> <seconds>
//! <place>/<field> <result> <metres left>`.

use std::fmt::Write as _;

use bevy::prelude::*;
use mrow_core::storage::{DataFile, Storage};

use super::{Medal, Race, RaceEntry, RacePhase, rivals::Rival};
use crate::{car::Car, vehicle::VehicleBuild};

pub(super) fn keep(
    entry: Res<RaceEntry>,
    race: Res<Race>,
    build: Res<VehicleBuild>,
    storage: Res<Storage>,
    rivals: Query<&Rival>,
    players: Query<&Transform, With<Car>>,
    mut kept: Local<bool>,
) {
    let RacePhase::Over(outcome) = race.phase else {
        *kept = false;
        return;
    };
    if std::mem::replace(&mut *kept, true) {
        return;
    }
    let world = format!("{}@{}", entry.0.id, entry.0.seed);
    let model = if build.custom.is_some() {
        "designed"
    } else {
        build.model.key()
    };
    let levels = build.levels.map(|level| level.to_string()).join(",");
    let result = match (outcome.time, outcome.medal) {
        (_, Some(medal)) => Medal::key(medal).to_owned(),
        (Some(_), None) => "none".to_owned(),
        (None, None) => format!("{:?}", outcome.loss).to_lowercase(),
    };
    let left = (players.single())
        .map_or(0.0, |car| race.remaining(car.translation.xz(), race.along))
        .max(0.0);
    let (clock, place, field) = (race.clock, outcome.place, outcome.field);
    let mut text =
        format!("{world} player {model} {levels} {clock:.1} {place}/{field} {result} {left:.0}\n");
    if race.ranked {
        for rival in &rivals {
            let (car, left) = (rival.model().key(), rival.left().max(0.0));
            let result = match (rival.out, rival.finished) {
                (true, _) => "out",
                (_, true) => "ahead",
                _ => "behind",
            };
            let _ = writeln!(
                text,
                "{world} rival {car} - {clock:.1} -/{field} {result} {left:.0}"
            );
        }
    }
    if let Err(error) = storage.append(DataFile::Drives, &text) {
        warn!("Could not keep how the cars did: {error}");
    }
}
