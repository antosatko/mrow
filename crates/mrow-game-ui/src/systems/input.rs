//! UI input and navigation actions.

use bevy::{prelude::*, window::WindowFocused};
use mrow_ui::{CarbonReferenceCard, CarbonWindow, OpenDropdown, TurnPage, WindowCloseRequested};

use mrow_gameplay::{
    GameMode,
    car::CarWrecked,
    controls::{ActionInput, InputAction, PlayerPresence},
    race::RaceEnded,
    shops::NearbyPlace,
    terrain::SiteKind,
    ui_stack::{UiLayer, UiStack},
};

pub fn handle_ui_input(
    keys: Res<ButtonInput<KeyCode>>,
    input: ActionInput,
    mut ui: ResMut<UiStack>,
    reference_card: Res<CarbonReferenceCard>,
    dropdown: OpenDropdown,
    nearby: Res<NearbyPlace>,
    mode: Res<GameMode>,
) {
    // The wreck screen and a race's result are closed only by their buttons.
    if ui.over() {
        return;
    }
    // Escape is fixed (not rebindable). An open reference card takes Escape
    // and Back first; it handles them after this system. So does the list of
    // a dropdown.
    let card_open = reference_card.is_open() || dropdown.is_open();

    if keys.just_pressed(KeyCode::Escape) && !card_open {
        if ui.is_empty() {
            ui.push(UiLayer::GameMenu);
        } else {
            ui.pop_top();
        }
    }

    // Back closes the topmost window.
    if input.just_pressed(InputAction::Back) && !card_open {
        ui.pop_top();
    }

    // The gun-building key opens the window over the drive and closes it
    // again.
    if input.just_pressed(InputAction::GunBuilding) && mode.refits() {
        if ui.contains(UiLayer::GunBuilding) {
            ui.remove(UiLayer::GunBuilding);
        } else if ui.is_empty() {
            ui.push(UiLayer::GunBuilding);
        }
    }

    // The journal key does the same with the journal.
    if input.just_pressed(InputAction::Journal) && mode.has_journal() {
        if ui.contains(UiLayer::Journal) {
            ui.remove(UiLayer::Journal);
        } else if ui.is_empty() {
            ui.push(UiLayer::Journal);
        }
    }

    // At a farm or town, the interact key opens its shop, and at a forecast
    // station the forecast, and closes it again. (At a gas station it repairs
    // the car, which needs no window.)
    if input.just_pressed(InputAction::Interact) {
        let window = nearby.0.as_ref().and_then(|place| match place.kind {
            SiteKind::Station => Some(UiLayer::Forecast),
            _ if place.stock.is_empty() => None,
            _ => Some(UiLayer::Shop),
        });
        if ui.contains(UiLayer::Shop) || ui.contains(UiLayer::Forecast) {
            ui.remove(UiLayer::Shop);
            ui.remove(UiLayer::Forecast);
        } else if ui.is_empty()
            && let Some(window) = window
        {
            ui.push(window);
        }
    }

    // The console key opens the developer console over the drive. While
    // its field has focus the key types instead, so Escape closes it.
    if input.just_pressed(InputAction::Console) {
        if ui.contains(UiLayer::Console) {
            ui.remove(UiLayer::Console);
        } else if ui.is_empty() {
            ui.push(UiLayer::Console);
        }
    }

    if input.just_pressed(InputAction::Pause) && !ui.game_menu_open() {
        ui.toggle_pause();
    }
}

/// Turns the pages of the open window. While a key is caught for a rebind it
/// does nothing else.
pub fn turn_pages(
    input: ActionInput,
    capture: Res<crate::keybinds::KeybindCapture>,
    mut turns: MessageWriter<TurnPage>,
) {
    if capture.0.is_some() {
        return;
    }
    for (action, forward) in [
        (InputAction::PreviousPage, false),
        (InputAction::NextPage, true),
    ] {
        if input.just_pressed(action) {
            turns.write(TurnPage { forward });
        }
    }
}

/// Opens the pause window when the game window loses focus during play, so
/// the car does not drive on while the player is away. Any open window
/// already pauses, so it is left as it is. A scripted run drives on.
pub fn pause_on_focus_loss(
    mut focus: MessageReader<WindowFocused>,
    presence: Res<PlayerPresence>,
    mut ui: ResMut<UiStack>,
) {
    let lost = focus.read().any(|event| !event.focused);
    if lost && presence.pauses_unfocused && ui.is_empty() {
        ui.push(UiLayer::Pause);
    }
}

/// Opens the game-over screen when the car is wrecked.
pub fn open_wreck_screen(mut wrecked: MessageReader<CarWrecked>, mut ui: ResMut<UiStack>) {
    if wrecked.read().last().is_some() {
        ui.push(UiLayer::Wrecked);
    }
}

/// Opens the result once a race is over.
pub fn open_race_result(mut ended: MessageReader<RaceEnded>, mut ui: ResMut<UiStack>) {
    if ended.read().last().is_some() {
        ui.push(UiLayer::RaceResult);
    }
}

/// On screens outside gameplay (Settings, Keybinds, Load, Credits), Escape or
/// the Back key (right mouse by default) goes back: it requests the window's
/// Close, so each screen's own close handler decides where back leads. An
/// open reference card or a keybind capture takes them first.
pub fn go_back_from_app_screen(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    input: ActionInput,
    reference_card: Res<CarbonReferenceCard>,
    dropdown: OpenDropdown,
    capture: Res<crate::keybinds::KeybindCapture>,
    windows: Query<(Entity, &InheritedVisibility), With<CarbonWindow>>,
) {
    let back = keys.just_pressed(KeyCode::Escape) || input.just_pressed(InputAction::Back);

    if !back || reference_card.is_open() || dropdown.is_open() || capture.0.is_some() {
        return;
    }
    for (entity, visibility) in &windows {
        if visibility.get() {
            commands.trigger(WindowCloseRequested { entity });
        }
    }
}
