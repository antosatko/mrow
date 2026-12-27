//! Which car the menus' 3D preview shows: the one the chosen race is driven
//! with, the one being set up in the garage, or the player's while the vehicle
//! designer is open. Dragging the picture or its arrows turn it, and beside
//! the races it turns by itself. The scene lives in `screens/preview.rs`.

use bevy::{picking::events::PointerDrag, prelude::*, ui_widgets::Activate};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameSetup,
    car::preview::{CarPreview, PreviewCar},
    race::{RaceCar, RaceEntry, RacePick},
    ui_stack::{UiLayer, UiStack},
    utilities::{StarterUtility, Utilities, UtilitySlot},
    vehicle::VehicleBuild,
    weapons::Loadout,
};

/// Radians the car turns per pixel dragged, and per press of an arrow.
const DRAG_TURN: f32 = 0.01;
const PRESS_TURN: f32 = std::f32::consts::FRAC_PI_6;

/// Radians a second it turns by itself, and seconds it is left as the player
/// turned it.
const OWN_TURN: f32 = 0.45;
const REST: f32 = 4.0;

/// Turns the car a step, clockwise or back.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct TurnButton(pub f32);

#[allow(clippy::too_many_arguments)]
pub(crate) fn choose_previewed_car(
    state: Res<State<AppState>>,
    ui: Res<UiStack>,
    mode: Res<GameMode>,
    setup: Res<GameSetup>,
    (race, pick): (Res<RaceEntry>, Res<RacePick>),
    starter: Res<StarterUtility>,
    build: Res<VehicleBuild>,
    loadout: Res<Loadout>,
    utilities: Res<Utilities>,
    mut preview: ResMut<CarPreview>,
) {
    let gun = mode.has_weapons().then_some(loadout.gun.kind);
    let car = match state.get() {
        // Ahead of the garage, so the model is loaded by the time it opens.
        AppState::ModeSelect | AppState::RaceSelect | AppState::Garage => {
            // A race may bring its own car.
            let given = if *state.get() == AppState::RaceSelect {
                match race.0.car {
                    RaceCar::Given { build, utilities } => {
                        Some((build.model, build.custom, utilities))
                    }
                    RaceCar::Picked => Some((pick.0, None, &[][..])),
                    RaceCar::Own { .. } => None,
                }
            } else {
                None
            };
            let carries = !mode.is_race() || race.0.car == RaceCar::Own { utility: true };
            let utility = carries.then(|| starter.for_mode(*mode));
            let own = PreviewCar {
                model: setup.build(*mode).model,
                custom: setup.build(*mode).custom,
                gun,
                utilities: UtilitySlot::ALL
                    .map(|slot| utility.filter(|utility| utility.slot() == slot)),
            };
            Some(given.map_or(own, |(model, custom, utilities)| PreviewCar {
                model,
                custom,
                gun: None,
                utilities: UtilitySlot::ALL.map(|slot| {
                    let mut fitting = utilities.iter().copied();
                    fitting.find(|utility| utility.slot() == slot)
                }),
            }))
        }
        AppState::InGame if ui.contains(UiLayer::GunBuilding) => Some(PreviewCar {
            model: build.model,
            custom: build.custom,
            gun,
            utilities: UtilitySlot::ALL.map(|slot| utilities.fitted(slot)),
        }),
        _ => None,
    };
    if preview.car != car {
        preview.car = car;
    }
}

/// Turns the car slowly beside the races, but not for a while after the
/// player has turned it.
pub(crate) fn turn_by_itself(
    time: Res<Time>,
    mut preview: ResMut<CarPreview>,
    mut last: Local<Option<f32>>,
    mut rest: Local<f32>,
) {
    if last.is_some_and(|last| last != preview.yaw) {
        *rest = REST;
    }
    *rest = (*rest - time.delta_secs()).max(0.0);
    if *rest == 0.0 {
        preview.yaw += OWN_TURN * time.delta_secs();
    }
    *last = Some(preview.yaw);
}

pub(crate) fn drag_preview(drag: On<PointerDrag>, mut preview: ResMut<CarPreview>) {
    preview.yaw += drag.delta.x * DRAG_TURN;
}

pub(crate) fn turn_preview(
    activate: On<Activate>,
    buttons: Query<&TurnButton>,
    mut preview: ResMut<CarPreview>,
) {
    if let Ok(button) = buttons.get(activate.entity) {
        preview.yaw += button.0 * PRESS_TURN;
    }
}
