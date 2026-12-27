//! What the person at the machine can do to this run: a scripted one ignores
//! them, so that working beside it does not disturb it.

use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerPresence {
    /// Keyboard, mouse, controllers and wheels reach the game. Without it
    /// only the window's own buttons work.
    pub input: bool,
    /// Controllers work menus while the window has no focus too, for one that
    /// a script plays.
    pub pads_unfocused: bool,
    /// The drive pauses when the window loses focus.
    pub pauses_unfocused: bool,
}

impl Default for PlayerPresence {
    fn default() -> Self {
        Self {
            input: true,
            pads_unfocused: false,
            pauses_unfocused: true,
        }
    }
}

/// Whether the player's devices are read.
pub(crate) fn player_has_input(presence: Res<PlayerPresence>) -> bool {
    presence.input
}
