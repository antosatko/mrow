//! When the game saves itself while it is played: a new drive once its car is
//! there, every minute of driving, and as a fight begins and ends.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{GameSnapshot, SaveSlot, SaveSlots};
use crate::{
    GameStartMode,
    audio::{Movement, Score},
};

/// Seconds of driving between two saves, and how long one may wait for the
/// car to stand on its wheels.
const EVERY: f32 = 60.0;
const PATIENCE: f32 = 20.0;

/// How the autosave of the running game stands.
#[derive(Resource, Debug, Default)]
pub(crate) struct Autosave {
    /// Whether a new drive has been saved since it entered play.
    begun: bool,
    /// Seconds played since the last save.
    since: f32,
    fighting: bool,
}

pub(crate) fn reset(mut autosave: ResMut<Autosave>) {
    *autosave = default();
}

/// Saves a new drive at once, so the autosave (Continue, and the wreck
/// screen's Try again) always belongs to the current world, and any drive as
/// it goes on. During a fight it leaves the save from the fight's start alone,
/// so that Try again never starts from the middle of a losing one.
pub(crate) fn autosave(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut autosave: ResMut<Autosave>,
    start_mode: Res<GameStartMode>,
    score: Res<Score>,
    snapshot: GameSnapshot,
    mut slots: ResMut<SaveSlots>,
) {
    if !snapshot.can_save() || snapshot.car.is_empty() {
        return;
    }
    let new = !autosave.begun && *start_mode == GameStartMode::NewGame;
    autosave.begun = true;
    let fighting = !matches!(score.0, Movement::Calm | Movement::Watch);
    let turned = fighting != autosave.fighting;
    autosave.fighting = fighting;
    if !physics.is_paused() && !fighting {
        autosave.since += time.delta_secs();
    }
    let stands = snapshot.telemetry.grounded_wheels > 0;
    let due = autosave.since > if stands { EVERY } else { EVERY + PATIENCE };
    if !(new || turned || due) || snapshot.damage.wrecked() {
        return;
    }
    autosave.since = 0.0;
    if let Err(error) = snapshot.save(SaveSlot::Autosave) {
        warn!("Could not autosave the drive: {error}");
    }
    slots.set_if_neq(SaveSlots::read(&snapshot.storage));
}
