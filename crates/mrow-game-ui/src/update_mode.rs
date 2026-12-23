//! How often the app updates per `AppState`. Menu screens only change on
//! input, so they update on window and keyboard events plus a slow tick for
//! UI timers (tooltip delays, armed confirm buttons, toasts) instead of every
//! refresh, or steadily while a controller is connected, as its input wakes
//! nothing. Loading and play update continuously.

use std::time::Duration;

use bevy::{
    prelude::*,
    window::RequestRedraw,
    winit::{UpdateMode, WinitSettings},
};
use mrow_core::state::AppState;

/// The longest a focused menu waits without input. Short enough for UI
/// timers to feel on time.
const MENU_TICK: Duration = Duration::from_millis(100);
/// The same while a controller is connected.
const PAD_TICK: Duration = Duration::from_millis(16);
/// The longest an unfocused menu waits.
const MENU_TICK_UNFOCUSED: Duration = Duration::from_secs(1);

/// Updates again at once when a screen change is waiting, as it only happens
/// on the next update, which a menu would otherwise put off by a tick.
pub(crate) fn hurry_state_change(
    next: Res<NextState<AppState>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if !matches!(*next, NextState::Unchanged) {
        redraw.write(RequestRedraw);
    }
}

/// Whether the screen changed, the first controller was connected or the last
/// one went since the last run.
pub(crate) fn rate_changed(
    state: Res<State<AppState>>,
    pads: Query<(), With<Gamepad>>,
    mut before: Local<bool>,
) -> bool {
    let connected = !pads.is_empty();
    std::mem::replace(&mut *before, connected) != connected || state.is_changed()
}

pub(crate) fn apply_update_mode(
    state: Res<State<AppState>>,
    pads: Query<(), With<Gamepad>>,
    mut settings: ResMut<WinitSettings>,
) {
    let tick = if pads.is_empty() { MENU_TICK } else { PAD_TICK };
    let wanted = match state.get() {
        AppState::Loading | AppState::InGame => WinitSettings::game(),
        AppState::MainMenu
        | AppState::Welcome
        | AppState::Load
        | AppState::Settings
        | AppState::Keybinds
        | AppState::Credits
        | AppState::ModeSelect
        | AppState::RaceSelect
        | AppState::Garage => WinitSettings {
            // Low power: window events (cursor, keys, resize) wake the app,
            // raw device events such as mouse motion at the sensor's polling
            // rate do not.
            focused_mode: UpdateMode::reactive_low_power(tick),
            unfocused_mode: UpdateMode::reactive_low_power(MENU_TICK_UNFOCUSED),
        },
    };
    *settings = wanted;
}
