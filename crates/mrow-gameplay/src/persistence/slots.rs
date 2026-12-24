//! Save slots: the autosave and the manual slots, the summaries the load and
//! save windows show, and `SaveRequest`, through which the UI saves, loads,
//! or deletes a slot.

use std::{collections::HashMap, time::SystemTime};

use bevy::prelude::*;

use crate::{
    GameMode, GameStartMode,
    notifications::{GameNotice, SaveOutcome},
};
use mrow_core::{
    state::AppState,
    storage::{DataFile, Storage},
};

use super::{GameSnapshot, clean_save_name, load_game, rename_save};

/// How many manual save slots there are.
pub const MANUAL_SLOTS: u8 = 5;

/// Where a game is saved: the autosave, written as it is played (`autosave.rs`) and whenever the player leaves
/// the game, or a manual slot the player saves to from the game menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SaveSlot {
    #[default]
    Autosave,
    /// Manual slot `n`, from 1 to `MANUAL_SLOTS`.
    Manual(u8),
}

impl SaveSlot {
    /// The manual slots, in order.
    pub fn manual() -> impl Iterator<Item = Self> {
        (1..=MANUAL_SLOTS).map(Self::Manual)
    }

    /// The autosave, then the manual slots.
    pub fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::Autosave).chain(Self::manual())
    }

    pub const fn file(self) -> DataFile {
        match self {
            Self::Autosave => DataFile::QuickSave,
            Self::Manual(number) => DataFile::SaveSlot(number),
        }
    }
}

/// What the load and save windows show about a filled slot.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveSummary {
    /// The name the player gave it, if any.
    pub name: Option<String>,
    /// Distance driven, in metres.
    pub odometer: f32,
    /// When the slot was last written; unknown if the file system does not
    /// say.
    pub saved_at: Option<SystemTime>,
    pub mode: GameMode,
}

/// The filled save slots, read from disk when the load screen or the game
/// opens and after every save request.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct SaveSlots(HashMap<SaveSlot, SaveSummary>);

impl SaveSlots {
    pub fn read(storage: &Storage) -> Self {
        Self(
            SaveSlot::all()
                .filter_map(|slot| {
                    let save = load_game(storage, slot)?;
                    Some((
                        slot,
                        SaveSummary {
                            name: save.name,
                            odometer: save.odometer,
                            saved_at: storage.modified(slot.file()),
                            mode: save.mode,
                        },
                    ))
                })
                .collect(),
        )
    }

    pub fn get(&self, slot: SaveSlot) -> Option<&SaveSummary> {
        self.0.get(&slot)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What the UI asks of a save slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveAction {
    /// Save the running game into a slot (in game only).
    Save(SaveSlot),
    /// Start the game saved in a slot. In game, the current game is
    /// autosaved first, since leaving the game always saves.
    Load(SaveSlot),
    Delete(SaveSlot),
    /// Name a filled slot; a blank name removes the name.
    Rename(SaveSlot, String),
}

/// A save action for `apply_save_request` to carry out.
#[derive(Resource, Debug, Default)]
pub struct SaveRequest(pub Option<SaveAction>);

pub fn refresh_save_slots(storage: Res<Storage>, mut slots: ResMut<SaveSlots>) {
    slots.set_if_neq(SaveSlots::read(&storage));
}

pub fn apply_save_request(
    mut request: ResMut<SaveRequest>,
    storage: Res<Storage>,
    snapshot: GameSnapshot,
    state: Res<State<AppState>>,
    mut start_mode: ResMut<GameStartMode>,
    mut next_state: ResMut<NextState<AppState>>,
    mut slots: ResMut<SaveSlots>,
    mut notices: MessageWriter<GameNotice>,
) {
    let Some(action) = request.0.take() else {
        return;
    };
    let in_game = *state.get() == AppState::InGame;
    match action {
        SaveAction::Save(slot) => {
            let outcome = match snapshot.save(slot) {
                Ok(()) => SaveOutcome::Saved(slot),
                Err(error) => {
                    warn!("Could not save to {slot:?}: {error}");
                    SaveOutcome::Failed
                }
            };
            notices.write(GameNotice::Save(outcome));
        }
        SaveAction::Load(slot) => {
            if load_game(&storage, slot).is_none() {
                warn!("{slot:?} has no game to load");
            } else {
                if in_game
                    && snapshot.can_save()
                    && let Err(error) = snapshot.save(SaveSlot::Autosave)
                {
                    warn!("Could not save the current game: {error}");
                }
                info!("Loading the saved game in {slot:?}");
                *start_mode = GameStartMode::Load(slot);
                next_state.set(AppState::Loading);
            }
        }
        SaveAction::Delete(slot) => match storage.remove(slot.file()) {
            Ok(()) => info!("Deleted the saved game in {slot:?}"),
            Err(error) => warn!("Could not delete {slot:?}: {error}"),
        },
        SaveAction::Rename(slot, raw) => {
            let name = clean_save_name(&raw);
            match rename_save(&storage, slot, name.clone()) {
                Ok(()) => info!("Renamed the saved game in {slot:?} to {name:?}"),
                Err(error) => warn!("Could not rename {slot:?}: {error}"),
            }
        }
    }
    slots.set_if_neq(SaveSlots::read(&storage));
}
