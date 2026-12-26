//! Leaving the game (`ExitRequest`: save, then go to the main menu or quit),
//! and pausing physics while an overlay is open.

use avian3d::prelude::*;
use bevy::{prelude::*, window::WindowCloseRequested};

use crate::{
    controls::{ActionInput, InputAction},
    persistence::{GameSnapshot, SaveSlot},
    ui_stack::UiStack,
};
use mrow_core::state::AppState;

/// Where leaving the current game goes. Leaving saves first
/// if the mode has saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitTarget {
    MainMenu,
    /// The garage, to start a new drive.
    Garage,
    /// The list of races, to pick another.
    Races,
    /// Out of the game, when its window is closed.
    Desktop,
}

/// Asks gameplay to save and leave the current game; `exit_game` carries it
/// out. The game menu writes it, as do the Save and quit key and closing the
/// game window.
#[derive(Resource, Debug, Default)]
pub struct ExitRequest(pub Option<ExitTarget>);

/// The Save and quit key (unbound by default) saves and returns to the main
/// menu. With a window open it closes that window instead, so the key is
/// never pressed by accident while reading a window.
pub(super) fn save_and_quit_key(
    input: ActionInput,
    mut ui_state: ResMut<UiStack>,
    mut exit: ResMut<ExitRequest>,
) {
    // The wreck screen is closed only by its own buttons.
    if !input.just_pressed(InputAction::SaveAndQuit) || ui_state.wrecked() {
        return;
    }
    if ui_state.pop_top().is_none() {
        exit.0 = Some(ExitTarget::MainMenu);
    }
}

/// Closing the game window during play saves first (`ExitTarget::Desktop`);
/// on any other screen it quits at once. The window plugin leaves closing to
/// this system (`close_when_requested` is off).
pub fn exit_on_window_close(
    mut requests: MessageReader<WindowCloseRequested>,
    state: Res<State<AppState>>,
    mut exit: ResMut<ExitRequest>,
    mut app_exit: MessageWriter<AppExit>,
) {
    if requests.read().count() == 0 {
        return;
    }
    if *state.get() == AppState::InGame {
        exit.0 = Some(ExitTarget::Desktop);
    } else {
        app_exit.write(AppExit::Success);
    }
}

/// Saves the game and leaves it as `ExitRequest` asks. A failed save is
/// logged and does not keep the player in the game.
pub(super) fn exit_game(
    mut request: ResMut<ExitRequest>,
    snapshot: GameSnapshot,
    mut ui_state: ResMut<UiStack>,
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
) {
    let Some(target) = request.0.take() else {
        return;
    };
    if snapshot.can_save()
        && let Err(error) = snapshot.save(SaveSlot::Autosave)
    {
        warn!("Could not save the current game: {error}");
    }
    match target {
        ExitTarget::MainMenu => {
            ui_state.reset();
            next_state.set(AppState::MainMenu);
        }
        ExitTarget::Garage => {
            ui_state.reset();
            next_state.set(AppState::Garage);
        }
        ExitTarget::Races => {
            ui_state.reset();
            next_state.set(AppState::RaceSelect);
        }
        ExitTarget::Desktop => {
            app_exit.write(AppExit::Success);
        }
    }
}

/// Physics runs only in play with no overlay open.
pub(super) fn sync_physics_pause(
    ui: Res<UiStack>,
    state: Res<State<AppState>>,
    mut time: ResMut<Time<Physics>>,
) {
    let run = *state.get() == AppState::InGame && ui.is_empty();
    if run == time.is_paused() {
        if run {
            time.unpause();
        } else {
            time.pause();
        }
    }
}
