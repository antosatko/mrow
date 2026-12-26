//! BSN scene for choosing a game mode, the first step of starting a game:
//! each mode's name over what it is about. A mode leads to its own setup.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_ui::{
    CarbonButtonTone, CarbonText, CarbonTextTone, CarbonTheme, WindowSize, WindowSpec,
    action_button, rich_label, window_section,
};

use crate::races::mode_name;
use mrow_core::state::AppState;
use mrow_gameplay::GameMode;

use super::window::app_window;

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("mode.title", WindowSize::Medium).closable();
    let modes: Vec<_> = GameMode::ALL.into_iter().map(mode_card).collect();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::ModeSelect)
        --
        @app_window(AppState::ModeSelect, AppState::MainMenu, spec, bsn_list! {
            @window_section(bsn_list! { {modes} })
        })
    }
}

const fn description(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Adventure => "mode.adventure.description",
        GameMode::Race => "mode.race.description",
        GameMode::Zen => "mode.zen.description",
    }
}

fn mode_card(mode: GameMode) -> impl Scene {
    let name = mode_name(mode);
    let next = if mode.is_race() {
        AppState::RaceSelect
    } else {
        AppState::Garage
    };
    bsn! {
        Node {
            width: percent(100),
            padding: UiRect::all(px(14)),
            column_gap: px(16),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
            }
            Children [
                Text("")
                CarbonText(name)
                TextFont { font_size: px(20) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                --
                @rich_label(description(mode), 32, 14.0, CarbonTextTone::Muted)
            ]
            --
            @action_button("mode.choose", CarbonButtonTone::Primary)
            Node { width: px(120), flex_shrink: 0.0 }
            on(move |_activate: On<Activate>,
                mut chosen: ResMut<GameMode>,
                mut next_state: ResMut<NextState<AppState>>| {
                *chosen = mode;
                next_state.set(next);
            })
        ]
    }
}
