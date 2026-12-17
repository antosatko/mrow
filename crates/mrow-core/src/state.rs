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
    /// Choosing a game mode, the first step of starting a game.
    ModeSelect,
    /// Setting up a game: the vehicle and the mode's own choices.
    Garage,
    /// Choosing a race, or setting up one's own.
    RaceSelect,
    /// The world around the start point is generated before play begins.
    Loading,
    InGame,
}
