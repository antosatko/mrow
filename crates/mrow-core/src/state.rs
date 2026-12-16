//! Top-level application states, including the Loading transition.

use bevy::state::state::States;

#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    /// First launch only: asks for the player's pronouns.
    Welcome,
    Load,
    Settings,
    /// Keybinds menu reached from the main menu's Settings.
    Keybinds,
    Credits,
    /// Picking and upgrading the vehicle before a new drive.
    Garage,
    /// The world around the start point is generated before play begins.
    Loading,
    InGame,
}
