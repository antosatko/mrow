//! Keyboard navigation for Carbon windows.
//!
//! Every `window` is a modal `TabGroup`, so Bevy's tab navigation (Tab and
//! Shift+Tab, installed by Feathers) cycles through the controls of the window
//! that has focus. On top of that:
//!
//! - Arrow keys move focus to the nearest control in that direction inside
//!   the same window. They only act while a button, checkbox, or tip marker is
//!   focused, so number fields keep their own arrow keys.
//! - The topmost open window always holds focus: when a window opens, or the
//!   focused control disappears (its window closed), focus moves to the first
//!   control of the topmost visible window, or is cleared when none is open.
//!   This keeps Enter and Space from reaching hidden buttons. Such automatic
//!   focus is not outlined until the player navigates with the keyboard.
//! - Enter and Space activate the focused control (Bevy's widgets), and the
//!   focused control shows a focus outline (Feathers `FocusIndicator`).
//!
//! A game can switch navigation off, for example while capturing a key to
//! rebind, with `CarbonNavigation::enabled`.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{
        FocusCause, FocusedInput, InputFocus, InputFocusVisible, tab_navigation::TabIndex,
    },
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::{Button, Checkbox},
    window::PrimaryWindow,
};

use crate::{CarbonReferenceTrigger, layout::CarbonWindow};

/// Switches Carbon's keyboard navigation (arrow keys and automatic window
/// focus) on or off. Tab navigation is Bevy's and stays on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarbonNavigation {
    pub enabled: bool,
}

impl Default for CarbonNavigation {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Observes keyboard input on the primary window, where focused input bubbles
/// to, like Bevy's tab navigation.
pub(crate) fn setup_arrow_navigation(
    mut commands: Commands,
    windows: Query<Entity, With<PrimaryWindow>>,
) {
    for window in &windows {
        commands.entity(window).observe(navigate_with_arrows);
    }
}

type FocusableData = (
    Entity,
    &'static TabIndex,
    &'static InheritedVisibility,
    &'static UiGlobalTransform,
    &'static ComputedNode,
);

/// Moves focus with the arrow keys between controls of the focused window.
fn navigate_with_arrows(
    mut event: On<FocusedInput<KeyboardInput>>,
    settings: Res<CarbonNavigation>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    focusables: Query<FocusableData>,
    arrow_targets: Query<(), Or<(With<Button>, With<Checkbox>, With<CarbonReferenceTrigger>)>>,
    windows: Query<(), With<CarbonWindow>>,
    parents: Query<&ChildOf>,
) {
    let input = &event.input;
    if !settings.enabled || input.state != ButtonState::Pressed {
        return;
    }
    let direction = match input.key_code {
        KeyCode::ArrowUp => Vec2::NEG_Y,
        KeyCode::ArrowDown => Vec2::Y,
        KeyCode::ArrowLeft => Vec2::NEG_X,
        KeyCode::ArrowRight => Vec2::X,
        _ => return,
    };
    let Some(current) = focus.get() else {
        return;
    };
    if !arrow_targets.contains(current) {
        return;
    }
    let Some(window) = enclosing_window(current, &windows, &parents) else {
        return;
    };
    let Ok((_, _, _, transform, node)) = focusables.get(current) else {
        return;
    };
    let from = node_rect(transform, node);
    let candidates: Vec<(Entity, Rect)> = focusables
        .iter()
        .filter(|(entity, index, visibility, _, _)| {
            *entity != current
                && index.0 >= 0
                && visibility.get()
                && enclosing_window(*entity, &windows, &parents) == Some(window)
        })
        .map(|(entity, _, _, transform, node)| (entity, node_rect(transform, node)))
        .collect();

    if let Some(next) = nearest_in_direction(from, &candidates, direction) {
        focus.set(next, FocusCause::Navigated);
        visible.0 = true;
        event.propagate(false);
    }
}

/// Keeps focus inside the topmost visible window: focuses its first control
/// when focus is outside every visible window, and clears focus when no
/// window is open.
pub(crate) fn keep_focus_in_open_window(
    settings: Res<CarbonNavigation>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    windows: Query<(Entity, &InheritedVisibility, Option<&GlobalZIndex>), With<CarbonWindow>>,
    focusables: Query<(Entity, &TabIndex, &InheritedVisibility)>,
    visibility: Query<&InheritedVisibility>,
    window_markers: Query<(), With<CarbonWindow>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    primary: Query<(), With<PrimaryWindow>>,
) {
    if !settings.enabled {
        return;
    }
    let topmost = windows
        .iter()
        .filter(|(_, visibility, _)| visibility.get())
        .max_by_key(|(_, _, z)| z.map_or(0, |z| z.0))
        .map(|(entity, _, _)| entity);

    let current = focus.get().filter(|entity| !primary.contains(*entity));
    // Any visible part of the topmost window may hold focus, including the
    // text field inside a number input, which has no tab index of its own.
    let current_in_open_window = current.is_some_and(|entity| {
        visibility
            .get(entity)
            .is_ok_and(|visibility| visibility.get())
            && enclosing_window(entity, &window_markers, &parents) == topmost
    });
    if current_in_open_window {
        return;
    }

    match topmost.and_then(|window| first_focusable(window, &focusables, &children)) {
        Some(first) => {
            focus.set(first, FocusCause::Navigated);
            // Automatic focus is not outlined until the player navigates.
            visible.0 = false;
        }
        None if current.is_some() => {
            focus.clear();
            visible.0 = false;
        }
        None => {}
    }
}

/// The first visible control in `root`'s subtree, in tab order and then tree
/// order.
fn first_focusable(
    root: Entity,
    focusables: &Query<(Entity, &TabIndex, &InheritedVisibility)>,
    children: &Query<&Children>,
) -> Option<Entity> {
    children
        .iter_descendants_depth_first(root)
        .filter_map(|entity| focusables.get(entity).ok())
        .filter(|(_, index, visibility)| index.0 >= 0 && visibility.get())
        .min_by_key(|(_, index, _)| index.0)
        .map(|(entity, _, _)| entity)
}

fn enclosing_window(
    entity: Entity,
    windows: &Query<(), With<CarbonWindow>>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|ancestor| windows.contains(*ancestor))
}

fn node_rect(transform: &UiGlobalTransform, node: &ComputedNode) -> Rect {
    Rect::from_center_size(transform.translation, node.size)
}

/// The candidate nearest to `from` in `direction` (a unit axis in screen
/// space, +y down). Candidates behind or level with `from` are skipped;
/// sideways offset counts double so the choice stays in line.
fn nearest_in_direction(
    from: Rect,
    candidates: &[(Entity, Rect)],
    direction: Vec2,
) -> Option<Entity> {
    let origin = from.center();
    candidates
        .iter()
        .filter_map(|(entity, rect)| {
            let delta = rect.center() - origin;
            let along = delta.dot(direction);
            // Ignore controls on the same row (or column) for this direction.
            let extent = (from.size() + rect.size()).dot(direction.abs()) * 0.25;
            if along <= extent {
                return None;
            }
            let sideways = delta.perp_dot(direction).abs();
            Some((*entity, along + sideways * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(entity, _)| entity)
}
