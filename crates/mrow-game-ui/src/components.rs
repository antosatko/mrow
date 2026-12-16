//! UI marker components.

use bevy::prelude::*;

use mrow_gameplay::ui_stack::UiLayer;

/// Root of a window that is shown exactly while its `UiLayer` is on the
/// UiStack. `game_window` attaches it; `overlay_visibility_projection` reads it.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct OverlayRoot(pub(super) UiLayer);

/// The UI scale slider in Settings, in percent.
#[derive(Component, Default, Clone)]
pub(super) struct UiScaleSlider;

/// The Language dropdown in Settings.
#[derive(Component, Default, Clone)]
pub(super) struct LanguageDropdown;

/// The Pronouns dropdown in Settings.
#[derive(Component, Default, Clone)]
pub(super) struct PronounsDropdown;

/// A number input bound to one `PlayerSettings` field.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayerSettingControl {
    #[default]
    CameraDistance,
    MouseSensitivity,
    ViewDistance,
    Volume,
}

/// A checkbox bound to one boolean view of `PlayerSettings`.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayerSettingToggle {
    #[default]
    MilesPerHour,
    CameraFollow,
}

/// Text of an action's current key, kept in step with the keybinds.
#[derive(Component, Clone, Copy)]
pub(super) struct ActionKeyText(pub(super) mrow_gameplay::controls::InputAction);

impl Default for ActionKeyText {
    fn default() -> Self {
        Self(mrow_gameplay::controls::InputAction::ResetCar)
    }
}
