//! BSN scene for the first-launch welcome: asks how the game should refer
//! to the player, then opens the main menu. It shows once, while the
//! pronouns setting is unset.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_ui::{CarbonButtonTone, WindowSize, WindowSpec, action_button, muted_text};

use super::{setting_controls::pronouns_label, window::app_window};
use mrow_core::state::AppState;
use mrow_gameplay::settings::{PlayerSettings, Pronouns};

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("welcome.title", WindowSize::Compact);
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Welcome)
        --
        @app_window(AppState::Welcome, AppState::Welcome, spec, bsn_list! {
            @muted_text("welcome.body", 14.0)
            --
            @pronouns_button(Pronouns::He)
            --
            @pronouns_button(Pronouns::She)
            --
            @pronouns_button(Pronouns::They)
        })
    }
}

fn pronouns_button(pronouns: Pronouns) -> impl Scene {
    bsn! {
        @action_button(pronouns_label(pronouns), CarbonButtonTone::Secondary)
        on(move |_activate: On<Activate>,
            mut settings: ResMut<PlayerSettings>,
            mut next_state: ResMut<NextState<AppState>>| {
            settings.pronouns = Some(pronouns);
            next_state.set(AppState::MainMenu);
        })
    }
}

/// Sends a player who has never chosen pronouns to the welcome screen.
pub(crate) fn ask_on_first_launch(
    settings: Res<PlayerSettings>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if settings.pronouns.is_none() {
        next_state.set(AppState::Welcome);
    }
}
