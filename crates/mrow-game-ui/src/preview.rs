//! Which car the menus' 3D preview shows: the one being set up in the
//! garage, or the player's while the vehicle designer is open. Dragging the
//! picture or its arrows turn it. The scene lives in `screens/preview.rs`.

use bevy::{picking::events::PointerDrag, prelude::*, ui_widgets::Activate};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameSetup,
    car::preview::{CarPreview, PreviewCar},
    race::{RaceCar, RaceEntry},
    ui_stack::{UiLayer, UiStack},
    utilities::{StarterUtility, Utilities, UtilitySlot},
    vehicle::VehicleBuild,
    weapons::Loadout,
};

/// Radians the car turns per pixel dragged, and per press of an arrow.
const DRAG_TURN: f32 = 0.01;
const PRESS_TURN: f32 = std::f32::consts::FRAC_PI_6;

/// Turns the car a step, clockwise or back.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct TurnButton(pub f32);

#[allow(clippy::too_many_arguments)]
pub(crate) fn choose_previewed_car(
    state: Res<State<AppState>>,
    ui: Res<UiStack>,
    mode: Res<GameMode>,
    setup: Res<GameSetup>,
    race: Res<RaceEntry>,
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
            let carries = !mode.is_race() || race.0.car == RaceCar::Own { utility: true };
            let utility = carries.then(|| starter.for_mode(*mode));
            Some(PreviewCar {
                model: setup.build(*mode).model,
                custom: setup.build(*mode).custom,
                gun,
                utilities: UtilitySlot::ALL
                    .map(|slot| utility.filter(|utility| utility.slot() == slot)),
            })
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
