//! Menus on a controller or wheel: its D-pad (or left stick), confirm, back
//! and menu buttons press the arrow keys, Enter and Escape, so everything
//! made for the keyboard works with them. Fields that keep the arrow keys to
//! themselves are left by moving up and down, and numbers change by moving
//! left and right. The right stick scrolls.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    input_focus::{
        FocusCause, InputFocus, InputFocusVisible,
        tab_navigation::{NavAction, TabNavigation},
    },
    prelude::*,
    window::PrimaryWindow,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    controls::{Pads, PlayerPresence},
    settings::PlayerSettings,
    ui_stack::UiStack,
};
use mrow_ui::{KeepsArrows, ScrollWindow};

use crate::{keybinds::KeybindCapture, screens::setting_controls::NumberSetting};

/// Seconds a direction is held before it repeats, and between repeats.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT: f32 = 0.12;
/// Pixels a second the stick scrolls.
const SCROLL: f32 = 1100.0;

/// The direction held, and the time until it repeats.
#[derive(Default)]
pub(super) struct Repeat(IVec2, f32);

/// Runs before Bevy reads the keyboard, so these presses are like any other.
pub(super) fn press_menu_keys(
    time: Res<Time<Real>>,
    (state, ui, capture, presence): (
        Res<State<AppState>>,
        Res<UiStack>,
        Res<KeybindCapture>,
        Res<PlayerPresence>,
    ),
    mut pads: ResMut<Pads>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut keys: MessageWriter<KeyboardInput>,
    navigation: TabNavigation,
    (mut focus, mut visible): (ResMut<InputFocus>, ResMut<InputFocusVisible>),
    keeps_arrows: Query<(), With<KeepsArrows>>,
    mut scroll: MessageWriter<ScrollWindow>,
    numbers: Query<&NumberSetting>,
    parents: Query<&ChildOf>,
    mut settings: ResMut<PlayerSettings>,
    mut repeat: Local<Repeat>,
) {
    let menu = pads.take_menu();
    let Ok((window, shown)) = windows.single() else {
        return;
    };
    if !(shown.focused || presence.pads_unfocused)
        || capture.0.is_some()
        || *state.get() == AppState::Loading
    {
        return;
    }
    let mut press = |key_code, logical_key: Key| {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            keys.write(KeyboardInput {
                key_code,
                logical_key: logical_key.clone(),
                state,
                text: None,
                repeat: false,
                window,
            });
        }
        pads.types_keys();
    };
    let driving = *state.get() == AppState::InGame && ui.is_empty();
    if menu.start || (menu.back && !driving) {
        press(KeyCode::Escape, Key::Escape);
        return;
    }
    if driving {
        *repeat = Repeat::default();
        return;
    }
    if menu.scroll != 0.0 {
        scroll.write(ScrollWindow(menu.scroll * SCROLL * time.delta_secs()));
    }
    if menu.confirm {
        visible.0 = true;
        press(KeyCode::Enter, Key::Enter);
    }

    repeat.1 -= time.delta_secs();
    if menu.way != repeat.0 {
        *repeat = Repeat(menu.way, REPEAT_AFTER);
    } else if repeat.1 > 0.0 {
        return;
    } else {
        repeat.1 = REPEAT;
    }
    if menu.way == IVec2::ZERO {
        return;
    }
    let focused = focus.get();
    if let Some(focused) = focused {
        let mut around = std::iter::once(focused).chain(parents.iter_ancestors(focused));
        if menu.way.y != 0 && around.any(|entity| keeps_arrows.contains(entity)) {
            let way = if menu.way.y > 0 {
                NavAction::Next
            } else {
                NavAction::Previous
            };
            if let Ok(next) = navigation.navigate(&focus, way) {
                focus.set(next, FocusCause::Navigated);
                visible.0 = true;
            }
            return;
        }
        let number = std::iter::once(focused)
            .chain(parents.iter_ancestors(focused))
            .find_map(|entity| numbers.get(entity).ok());
        if let Some(number) = number.filter(|_| menu.way.x != 0) {
            number.step(&mut settings, menu.way.x > 0);
            return;
        }
    }
    let (code, key) = match (menu.way.x, menu.way.y) {
        (_, 1..) => (KeyCode::ArrowDown, Key::ArrowDown),
        (_, ..=-1) => (KeyCode::ArrowUp, Key::ArrowUp),
        (..=-1, _) => (KeyCode::ArrowLeft, Key::ArrowLeft),
        _ => (KeyCode::ArrowRight, Key::ArrowRight),
    };
    press(code, key);
}
