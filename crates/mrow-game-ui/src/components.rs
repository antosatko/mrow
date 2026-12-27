//! UI marker components.

use bevy::{
    input_focus::{InputFocus, InputFocusVisible},
    prelude::*,
};

use mrow_gameplay::ui_stack::UiLayer;

/// Root of a window that is shown exactly while its `UiLayer` is on the
/// UiStack. `game_window` attaches it; `overlay_visibility_projection` reads it.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct OverlayRoot(pub(super) UiLayer);

/// Root of the HUD, hidden while the camera flies free.
#[derive(Component, Default, Clone)]
pub(super) struct HudRoot;

/// Holds the toasts, hidden while a photo is taken.
#[derive(Component, Default, Clone)]
pub(super) struct ToastRoot;

/// The UI scale slider in Settings, in percent.
#[derive(Component, Default, Clone)]
pub(super) struct UiScaleSlider;

/// The Language dropdown in Settings.
#[derive(Component, Default, Clone)]
pub(super) struct LanguageDropdown;

/// What the player points at: what the pointer is over, or else what the
/// keyboard or a controller moved to.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Pointed<'w> {
    focus: Res<'w, InputFocus>,
    visible: Res<'w, InputFocusVisible>,
}

impl Pointed<'_> {
    pub(super) fn find<T>(
        &self,
        controls: impl IntoIterator<Item = (Entity, T, bool)>,
    ) -> Option<T> {
        let focused = self.focus.get().filter(|_| self.visible.0);
        let mut moved_to = None;
        for (entity, control, hovered) in controls {
            if hovered {
                return Some(control);
            }
            if focused == Some(entity) {
                moved_to = Some(control);
            }
        }
        moved_to
    }
}

/// Text of an action's current key, kept in step with the keybinds.
#[derive(Component, Clone, Copy)]
pub(super) struct ActionKeyText(pub(super) mrow_gameplay::controls::InputAction);

impl Default for ActionKeyText {
    fn default() -> Self {
        Self(mrow_gameplay::controls::InputAction::ResetCar)
    }
}
