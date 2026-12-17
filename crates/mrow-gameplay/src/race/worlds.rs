//! The worlds the player's own races were last run in, kept in `worlds.txt`
//! (one seed per line, the latest first) so they can be raced again.

use bevy::prelude::*;
use mrow_core::storage::{DataFile, Storage};

use super::CustomRace;

#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct RaceWorlds(Vec<u32>);

impl RaceWorlds {
    /// How many are kept.
    pub const KEPT: usize = 5;

    pub fn get(&self, index: usize) -> Option<u32> {
        self.0.get(index).copied()
    }

    /// Puts `seed` first.
    pub(super) fn enter(&mut self, storage: &Storage, seed: u32) {
        if self.0.first() == Some(&seed) {
            return;
        }
        self.0.retain(|kept| *kept != seed);
        self.0.insert(0, seed);
        self.0.truncate(Self::KEPT);
        let text: String = self.0.iter().map(|seed| format!("{seed}\n")).collect();
        if let Err(error) = storage.write(DataFile::Worlds, &text) {
            warn!("Could not save the worlds raced: {error}");
        }
    }
}

/// The latest world is offered first.
pub(super) fn load_worlds(
    storage: Res<Storage>,
    mut worlds: ResMut<RaceWorlds>,
    mut custom: ResMut<CustomRace>,
) {
    match storage.read(DataFile::Worlds) {
        Ok(Some(text)) => {
            worlds.0 = (text.lines())
                .filter_map(|line| line.trim().parse().ok())
                .filter(|seed| *seed != 0)
                .take(RaceWorlds::KEPT)
                .collect();
            custom.0.seed = worlds.get(0).unwrap_or(custom.0.seed);
        }
        Ok(None) => {}
        Err(error) => warn!("Could not read the worlds raced: {error}"),
    }
}
