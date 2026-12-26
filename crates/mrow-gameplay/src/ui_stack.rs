//! UI overlay navigation stack.

use bevy::prelude::*;

/// Overlay navigation is the single source of truth for in-game UI state.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum UiLayer {
    #[default]
    Pause,
    GameMenu,
    Settings,
    Keybinds,
    /// The save window, from the game menu.
    SaveGame,
    /// The load window, from the game menu.
    LoadGame,
    /// The game-over screen after the car is wrecked. Only its buttons
    /// close it.
    Wrecked,
    /// How a race ended. Only its buttons close it.
    RaceResult,
    /// Fitting upgrades into the turrets.
    GunBuilding,
    /// The stock of the farm or town the car is in.
    Shop,
    /// The weather ahead, at a forecast station.
    Forecast,
    /// The photo journal.
    Journal,
    /// The developer console.
    Console,
}

/// Open overlays, bottom first. Any open overlay pauses the simulation.
#[derive(Resource, Debug, Default)]
pub struct UiStack {
    layers: Vec<UiLayer>,
}

impl UiStack {
    pub fn contains(&self, layer: UiLayer) -> bool {
        self.layers.contains(&layer)
    }

    pub fn wrecked(&self) -> bool {
        self.contains(UiLayer::Wrecked)
    }

    /// The game is over, and only the buttons of the window that says so
    /// lead on.
    pub fn over(&self) -> bool {
        self.wrecked() || self.contains(UiLayer::RaceResult)
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn game_menu_open(&self) -> bool {
        self.contains(UiLayer::GameMenu)
    }

    /// Opens `layer` if it is closed and closes it if it is open, wherever it
    /// is in the stack.
    pub fn toggle(&mut self, layer: UiLayer) {
        if !self.remove(layer) {
            self.push(layer);
        }
    }

    pub fn paused(&self) -> bool {
        self.contains(UiLayer::Pause)
    }

    pub fn push(&mut self, layer: UiLayer) {
        if !self.contains(layer) {
            self.layers.push(layer);
        }
    }

    pub fn pop_top(&mut self) -> Option<UiLayer> {
        self.layers.pop()
    }

    pub fn remove(&mut self, layer: UiLayer) -> bool {
        let Some(index) = self.layers.iter().rposition(|current| *current == layer) else {
            return false;
        };
        self.layers.remove(index);
        true
    }

    pub fn reset(&mut self) {
        self.layers.clear();
    }

    pub fn toggle_pause(&mut self) {
        self.toggle(UiLayer::Pause);
    }
}
