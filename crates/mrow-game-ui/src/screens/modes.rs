//! BSN scene for choosing a game mode, the first step of starting a game:
//! a tall card for each, over what it is about. A mode leads to its own setup.

use bevy::{
    feathers::focus::FocusIndicator,
    input_focus::{InputFocus, tab_navigation::TabIndex},
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::{Activate, Button},
    window::SystemCursorIcon,
};
use mrow_ui::{
    CarbonText, CarbonTextTone, CarbonTheme, WindowSize, WindowSpec, heading, rich_label,
};

use crate::{
    hud_look::{HudIcon, INK, hud_icon},
    races::mode_name,
};
use mrow_core::state::AppState;
use mrow_gameplay::GameMode;

use super::window::{app_window, land_part};

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ModeCard;

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("mode.title", WindowSize::Sheet).closable();
    let modes: Vec<_> = GameMode::ALL.into_iter().map(mode_card).collect();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::ModeSelect)
        --
        @app_window(AppState::ModeSelect, AppState::MainMenu, spec, bsn_list! {
            Node { width: percent(100), flex_grow: 1.0, column_gap: px(16) }
            Children [ {modes} ]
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

const fn icon(mode: GameMode) -> HudIcon {
    match mode {
        GameMode::Adventure => HudIcon::Raider,
        GameMode::Race => HudIcon::Engine,
        GameMode::Zen => HudIcon::Clear,
    }
}

/// The cards share one picture of the land, a third each.
fn view(mode: GameMode) -> Rect {
    let place = GameMode::ALL.iter().position(|other| *other == mode);
    let left = place.unwrap_or(0) as f32 * 640.0;
    Rect::new(left, 330.0, left + 640.0, 1000.0)
}

/// The whole card is the button.
fn mode_card(mode: GameMode) -> impl Scene {
    let name = mode_name(mode);
    let next = if mode.is_race() {
        AppState::RaceSelect
    } else {
        AppState::Garage
    };
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(220),
            flex_direction: FlexDirection::Column,
            border: UiRect::bottom(px(4)),
        }
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        ModeCard
        BorderColor
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        on(move |_activate: On<Activate>,
            mut chosen: ResMut<GameMode>,
            mut next_state: ResMut<NextState<AppState>>| {
            *chosen = mode;
            next_state.set(next);
        })
        Children [
            Node { width: percent(100), flex_grow: 1.0, flex_basis: px(0), min_height: px(80) }
            @land_part(view(mode))
            --
            Node {
                width: percent(100),
                padding: UiRect::all(px(26)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
            }
            Pickable::IGNORE
            Children [
                Node { align_items: AlignItems::Center, column_gap: px(16) }
                Pickable::IGNORE
                Children [
                    @hud_icon(icon(mode), 56.0, INK)
                    --
                    Text("")
                    CarbonText(name)
                    Pickable::IGNORE
                    @heading(38.0)
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                ]
                --
                // Room for four lines, so the names stand level.
                Node {
                    width: percent(100),
                    height: px(84),
                    flex_direction: FlexDirection::Column,
                }
                Pickable::IGNORE
                Children [ @rich_label(description(mode), 32, 16.0, CarbonTextTone::Muted) ]
            ]
        ]
    }
}

/// Lights the card pointed at or focused.
pub(crate) fn update_mode_cards(
    theme: Res<CarbonTheme>,
    focus: Res<InputFocus>,
    mut cards: Query<(Entity, &Hovered, &mut BorderColor, &mut BackgroundColor), With<ModeCard>>,
) {
    for (entity, hovered, mut border, mut background) in &mut cards {
        let marked = hovered.get() || focus.get() == Some(entity);
        let (line, ground) = if marked {
            (theme.accent, theme.panel_raised)
        } else {
            (theme.line_strong, theme.panel_alt)
        };
        border.set_if_neq(BorderColor::all(line));
        background.set_if_neq(BackgroundColor(ground));
    }
}
