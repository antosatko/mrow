//! Visibility, cursor, and settings projection.

use bevy::{
    prelude::*,
    ui_widgets::SliderValue,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    components::{HudRoot, OverlayRoot, ToastRoot, UiScaleSlider},
    screens::settings,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    camera::Freecam, controls::PlayerPresence, journal::Shutter, settings::PlayerSettings,
    ui_stack::UiStack,
};

/// Projection systems run every frame; writing only on change keeps Bevy from
/// re-propagating visibility and re-running layout for unchanged UI.
fn shown(visible: bool) -> Visibility {
    if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    }
}

/// Shows each window exactly while its layer is on the UiStack.
pub fn overlay_visibility_projection(
    ui: Res<UiStack>,
    mut roots: Query<(&OverlayRoot, &mut Visibility)>,
    added: Query<(), Added<OverlayRoot>>,
) {
    if !ui.is_changed() && added.is_empty() {
        return;
    }
    for (root, mut visibility) in &mut roots {
        visibility.set_if_neq(shown(ui.contains(root.0)));
    }
}

/// Hides the HUD if the player has it off, and while the camera flies free of
/// the car. A photo shows neither the HUD nor toasts.
pub fn hud_visibility_projection(
    freecam: Res<Freecam>,
    settings: Res<PlayerSettings>,
    shutter: Res<Shutter>,
    mut roots: Query<&mut Visibility, With<HudRoot>>,
    mut toasts: Query<&mut Visibility, (With<ToastRoot>, Without<HudRoot>)>,
) {
    let shown = |visible: bool| {
        if visible && !shutter.open() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for mut visibility in &mut roots {
        visibility.set_if_neq(shown(!freecam.flying() && settings.show_hud));
    }
    for mut visibility in &mut toasts {
        visibility.set_if_neq(shown(true));
    }
}

/// Applies the UI scale setting, but not while the left mouse button is
/// held: dragging the UI scale slider would otherwise resize the slider
/// under the pointer on every step.
pub fn apply_ui_scale(
    settings: Res<PlayerSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut scale: ResMut<UiScale>,
) {
    if mouse.pressed(MouseButton::Left) {
        return;
    }
    if scale.0 != settings.ui_scale {
        scale.0 = settings.ui_scale;
    }
}

pub fn ui_scale_slider_projection(
    settings: Res<PlayerSettings>,
    sliders: Query<(Entity, &SliderValue), With<UiScaleSlider>>,
    added: Query<(), Added<UiScaleSlider>>,
    mut commands: Commands,
) {
    if !settings.is_changed() && added.is_empty() {
        return;
    }
    let percent = settings::displayed_ui_scale_percent(settings.ui_scale);
    for (entity, value) in &sliders {
        if value.0 != percent {
            commands.entity(entity).insert(SliderValue(percent));
        }
    }
}

/// Captures and hides the cursor while driving, so the mouse looks around;
/// frees it whenever a window is open, outside play, or in a run that takes no
/// input from the player, who would otherwise lose the pointer to it.
pub fn cursor_projection(
    state: Res<State<AppState>>,
    ui: Res<UiStack>,
    presence: Res<PlayerPresence>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let driving = *state.get() == AppState::InGame && ui.is_empty();
    let (visible, grab_mode) = if driving && presence.input {
        (false, CursorGrabMode::Locked)
    } else {
        (true, CursorGrabMode::None)
    };
    if cursor.visible != visible {
        cursor.visible = visible;
    }
    if cursor.grab_mode != grab_mode {
        cursor.grab_mode = grab_mode;
    }
}
