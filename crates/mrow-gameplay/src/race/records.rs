//! The player's best time and medal in each race, kept in `records.txt`:
//! one `<race>@<world> <seconds> <medal>` line per race, so a race moved to
//! another world starts afresh.

use std::collections::BTreeMap;

use bevy::prelude::*;
use mrow_core::storage::{DataFile, Storage};

use super::{Challenge, Medal};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceRecord {
    /// Best time, in seconds.
    pub time: f32,
    /// Best medal, which may be from another attempt.
    pub medal: Option<Medal>,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RaceRecords(BTreeMap<String, RaceRecord>);

impl RaceRecords {
    pub fn get(&self, race: &Challenge) -> Option<RaceRecord> {
        self.0.get(&key(race)).copied()
    }

    /// Takes in a finished race and saves what it improved. Returns whether
    /// its time is the best so far.
    pub(super) fn enter(
        &mut self,
        storage: &Storage,
        race: &Challenge,
        time: f32,
        medal: Option<Medal>,
    ) -> bool {
        let before = self.get(race);
        let lasting = race.kind.lasting();
        let better = |a: f32, b: f32| if lasting { a > b } else { a < b };
        let next = RaceRecord {
            time: (before.map(|record| record.time))
                .filter(|old| better(*old, time))
                .unwrap_or(time),
            medal: before.and_then(|record| record.medal).max(medal),
        };
        if before != Some(next) {
            self.0.insert(key(race), next);
            if let Err(error) = storage.write(DataFile::Records, &self.to_text()) {
                warn!("Could not save the race records: {error}");
            }
        }
        before.is_none_or(|record| better(time, record.time))
    }

    fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|(id, record)| {
                let medal = record.medal.map_or("-", Medal::key);
                format!("{id} {} {medal}\n", record.time)
            })
            .collect()
    }

    fn from_text(text: &str) -> Self {
        let line = |line: &str| {
            let mut parts = line.split_whitespace();
            let id = parts.next()?.to_owned();
            let time = parts
                .next()?
                .parse()
                .ok()
                .filter(|time: &f32| time.is_finite())?;
            let medal = parts.next().and_then(Medal::from_key);
            Some((id, RaceRecord { time, medal }))
        };
        Self(text.lines().filter_map(line).collect())
    }
}

fn key(race: &Challenge) -> String {
    format!("{}@{}", race.id, race.seed)
}

pub(super) fn load_records(storage: Res<Storage>, mut records: ResMut<RaceRecords>) {
    match storage.read(DataFile::Records) {
        Ok(Some(text)) => *records = RaceRecords::from_text(&text),
        Ok(None) => {}
        Err(error) => warn!("Could not read the race records: {error}"),
    }
}
