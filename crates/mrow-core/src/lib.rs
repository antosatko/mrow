//! Shared foundation of the game crates: top-level app state, data storage, UI system sets, and the performance benchmark (feature `benchmark`).

#[cfg(feature = "benchmark")]
pub mod benchmark;
pub mod state;
pub mod storage;

use bevy::ecs::schedule::SystemSet;

/// Orders UI work around gameplay: input observers run before simulation,
/// projection to the view runs after it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiSet {
    Input,
    Projection,
}
