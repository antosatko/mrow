//! Visibility, cursor, and settings projection.

use bevy::{
    feathers::controls::{FeathersCheckbox, FeathersNumberInput, NumberInputValue},
    prelude::*,
    ui::Checked,
    ui_widgets::SliderValue,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    components::{OverlayRoot, PlayerSettingControl, PlayerSettingToggle, UiScaleSlider},
    screens::settings,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    settings::{PlayerSettings, SpeedUnit},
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

pub fn player_settings_projection(
    settings: Res<PlayerSettings>,
    controls: Query<(Entity, &PlayerSettingControl, &NumberInputValue), With<FeathersNumberInput>>,
    toggles: Query<(Entity, &PlayerSettingToggle, Has<Checked>), With<FeathersCheckbox>>,
    sliders: Query<(Entity, &SliderValue), With<UiScaleSlider>>,
    added: Query<(), Or<(Added<PlayerSettingControl>, Added<UiScaleSlider>)>>,
    added_toggles: Query<(), Added<PlayerSettingToggle>>,
    mut commands: Commands,
) {
    if !settings.is_changed() && added.is_empty() && added_toggles.is_empty() {
        return;
    }
    let percent = settings::displayed_ui_scale_percent(settings.ui_scale);
    for (entity, value) in &sliders {
        if value.0 != percent {
            commands.entity(entity).insert(SliderValue(percent));
        }
    }
    for (entity, control, current) in &controls {
        let value = match control {
            PlayerSettingControl::CameraDistance => {
                settings::displayed_camera_distance(settings.camera_distance)
            }
            PlayerSettingControl::MouseSensitivity => {
                settings::displayed_camera_distance(settings.mouse_sensitivity)
            }
            PlayerSettingControl::ViewDistance => settings.view_distance as f32,
            PlayerSettingControl::Volume => settings.volume.round(),
        };
        let next = NumberInputValue::F32(value);
        if *current != next {
            commands.entity(entity).insert(next);
        }
    }

    for (entity, control, is_checked) in &toggles {
        let should_be_checked = match control {
            PlayerSettingToggle::MilesPerHour => settings.speed_unit == SpeedUnit::MilesPerHour,
            PlayerSettingToggle::CameraFollow => settings.camera_follow,
        };
        if is_checked != should_be_checked {
            if should_be_checked {
                commands.entity(entity).insert(Checked);
            } else {
                commands.entity(entity).remove::<Checked>();
            }
        }
    }
}

/// Captures and hides the cursor while driving, so the mouse looks around;
/// frees it whenever a window is open or outside play.
pub fn cursor_projection(
    state: Res<State<AppState>>,
    ui: Res<UiStack>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let driving = *state.get() == AppState::InGame && ui.is_empty();
    let (visible, grab_mode) = if driving {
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
