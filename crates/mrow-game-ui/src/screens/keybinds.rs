//! The keybinds window (in game) and screen (from the main menu's Settings).

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::caption,
    },
    prelude::*,
};
use mrow_ui::{
    CarbonButtonTone, CarbonText, CarbonTheme, WindowSize, WindowSpec, eyebrow_text,
    section_header, window_actions,
};

use crate::{
    confirm::confirm_button,
    keybinds::{
        KeybindSlot, KeybindSlotLabel, KeybindsStatusText, KeybindsWarningText, PAD_SLOT,
        capture_key_binding, record_slot_press, reset_keybinds, start_capture,
    },
    strings::action_key,
};
use mrow_core::state::AppState;
use mrow_gameplay::{controls::InputAction, ui_stack::UiLayer};

use super::window::{app_window, game_window};

/// Width of the button of each binding.
const SLOT_WIDTH: f32 = 128.0;

fn spec() -> WindowSpec {
    WindowSpec::new("keybinds.title", WindowSize::Medium)
        .with_help("keybinds.title", "keybinds.help")
        .closable()
}

/// In-game keybinds window, opened from the Settings panel.
pub(crate) fn keybinds_panel() -> impl Scene {
    bsn! {
        @game_window(34, UiLayer::Keybinds, spec(), keybinds_contents())
    }
}

/// Keybinds screen reached from the main menu's Settings; Close returns there.
pub(crate) fn scene() -> impl SceneList {
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Keybinds)
        --
        @app_window(AppState::Keybinds, AppState::Settings, spec(), keybinds_contents())
    }
}

fn keybinds_contents() -> impl SceneList {
    let rows: Vec<_> = InputAction::ALL.into_iter().map(binding_row).collect();
    bsn_list! {
        Text("")
        KeybindsStatusText
        TextFont { font_size: px(13) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
        --
        Text("")
        KeybindsWarningText
        Node { display: Display::None }
        TextFont { font_size: px(13) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().warning)))
        --
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
        }
        Children [
            Node { flex_grow: 1.0 }
            Children [ @eyebrow_text("keybinds.action") ]
            --
            Node { width: px(SLOT_WIDTH) }
            Children [ @eyebrow_text("keybinds.primary") ]
            --
            Node { width: px(SLOT_WIDTH) }
            Children [ @eyebrow_text("keybinds.secondary") ]
            --
            Node { width: px(SLOT_WIDTH) }
            Children [ @eyebrow_text("keybinds.controller") ]
        ]
        --
        {rows}
        --
        @section_header("keybinds.fixed")
        --
        @fixed_row("keybinds.fixed_menu", "keybinds.fixed_menu_input")
        --
        @fixed_row("keybinds.fixed_click", "keybinds.fixed_click_input")
        --
        @section_header("keybinds.experimental")
        --
        Text("")
        CarbonText("keybinds.experimental_note")
        TextFont { font_size: px(13) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().warning)))
        --
        @fixed_row("keybinds.fixed_menu_pad", "keybinds.fixed_menu_pad_input")
        --
        @fixed_row("keybinds.fixed_click_pad", "keybinds.fixed_click_pad_input")
        --
        @window_actions(bsn_list! {
            @confirm_button("keybinds.reset", "keybinds.reset_confirm", CarbonButtonTone::Ghost)
            on(reset_keybinds)

        })
    }
}

fn binding_row(action: InputAction) -> impl Scene {
    let label = action_key(action);
    bsn! {
        Node {
            width: percent(100),
            min_height: px(32),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            Text("")
            CarbonText(label)
            Node { flex_grow: 1.0, min_width: px(0) }
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            @slot_button(KeybindSlot { action, slot: 0 })
            --
            @slot_button(KeybindSlot { action, slot: 1 })
            --
            @slot_button(KeybindSlot { action, slot: PAD_SLOT })
        ]
    }
}

/// A binding slot: shows the bound input and captures a new one when
/// activated.
fn slot_button(slot: KeybindSlot) -> impl Scene {
    bsn! {
        @FeathersButton {
            @variant: ButtonVariant::Normal,
            @caption: bsn! { @caption("") KeybindSlotLabel(slot) }
        }
        template(move |_| Ok(slot))
        Node { width: px(SLOT_WIDTH) }
        on(record_slot_press)
        on(start_capture)
        on(capture_key_binding)
    }
}

fn fixed_row(action: &'static str, input: &'static str) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_height: px(28),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            Text("")
            CarbonText(action)
            Node { flex_grow: 1.0, min_width: px(0) }
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            --
            Text("")
            CarbonText(input)
            Node { width: px(280) }
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
        ]
    }
}
