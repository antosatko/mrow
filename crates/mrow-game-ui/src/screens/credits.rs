//! BSN scene for the credits screen, from the main menu.

use bevy::prelude::*;
use mrow_ui::{WindowSize, WindowSpec, eyebrow_text, muted_text, section_header};

use mrow_core::state::AppState;

use super::window::app_window;

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("credits.title", WindowSize::Medium).closable();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Credits)
        --
        @app_window(AppState::Credits, AppState::MainMenu, spec, bsn_list! {
            @eyebrow_text("menu.title")
            --
            @muted_text("credits.about", 13.0)
            --
            @section_header("credits.built_with_title")
            --
            @muted_text("credits.built_with", 13.0)
            --
            @section_header("credits.art_title")
            --
            @muted_text("credits.art", 13.0)
        })
    }
}
