//! BSN scenes for saved games: the load screen from the main menu, and the
//! save and load windows opened from the game menu. `ui/saves.rs` fills
//! their rows. Manual slots can be renamed from the load screen and the save
//! window; the in-game load window, which lists the same slots as the save
//! window, has no Rename so only one row per slot can be renamed at a time.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::FocusedInput,
    prelude::*,
    ui_widgets::Activate,
};
use mrow_ui::{
    CarbonButtonTone, CarbonTextChanged, CarbonTheme, WindowSize, WindowSpec, action_button,
    muted_text, text_field,
};

use crate::{
    confirm::{ConfirmButton, confirm_activation, confirm_button},
    saves::{
        NoSavesText, SaveRenameControls, SaveRenameField, SaveRenameState, SaveSlotActions,
        SaveSlotButton, SaveSlotButtonKind, SaveSlotDetails, SaveSlotLabels, SaveSlotTitle,
        SaveSlotsViewModel,
    },
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    MAX_SAVE_NAME_CHARS, SaveAction, SaveRequest, SaveSlot, SaveSlots, ui_stack::UiLayer,
};

use super::window::{app_window, game_window};

/// The load screen, from the main menu's Load game: the autosave and every
/// manual slot.
pub(crate) fn load_screen() -> impl SceneList {
    let spec = WindowSpec::new("saves.load_title", WindowSize::Medium)
        .with_help("saves.load_title", "saves.load_help")
        .closable();
    let rows: Vec<_> = SaveSlot::all().map(|slot| load_row(slot, true)).collect();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Load)
        --
        @app_window(AppState::Load, AppState::MainMenu, spec, bsn_list! {
            @muted_text("saves.none", 13.0)
            NoSavesText
            --
            @slot_list(rows)
        })
    }
}

/// The in-game load window. It lists the manual slots only: loading saves
/// the current game to the autosave first, so loading the autosave from here
/// would change nothing.
pub(crate) fn load_panel() -> impl Scene {
    let spec = WindowSpec::new("saves.load_title", WindowSize::Medium)
        .with_help("saves.load_title", "saves.load_game_help")
        .closable();
    let rows: Vec<_> = SaveSlot::manual()
        .map(|slot| load_row(slot, false))
        .collect();
    bsn! {
        @game_window(32, UiLayer::LoadGame, spec, bsn_list! { @slot_list(rows) })
    }
}

/// The in-game save window: one row per manual slot.
pub(crate) fn save_panel() -> impl Scene {
    let spec = WindowSpec::new("saves.save_title", WindowSize::Medium)
        .with_help("saves.save_title", "saves.save_help")
        .closable();
    let rows: Vec<_> = SaveSlot::manual().map(save_row).collect();
    bsn! {
        @game_window(32, UiLayer::SaveGame, spec, bsn_list! { @slot_list(rows) })
    }
}

fn slot_list<S: Scene>(rows: Vec<S>) -> impl Scene {
    bsn! {
        Node { width: percent(100), flex_direction: FlexDirection::Column, row_gap: px(10) }
        Children [ {rows} ]
    }
}

/// The autosave is rewritten whenever the player leaves the game, so only
/// manual slots can be renamed.
fn load_row(slot: SaveSlot, renamable: bool) -> impl Scene {
    let renamable = renamable && slot != SaveSlot::Autosave;
    let mut buttons: Vec<Box<dyn Scene>> = vec![Box::new(load_button(slot))];
    if renamable {
        buttons.push(Box::new(rename_button(slot)));
    }
    buttons.push(Box::new(delete_button(slot)));
    slot_row(slot, buttons, renamable)
}

fn save_row(slot: SaveSlot) -> impl Scene {
    slot_row(
        slot,
        vec![Box::new(save_button(slot)), Box::new(rename_button(slot))],
        true,
    )
}

/// A slot's title and details, with its buttons on the right. A renamable
/// row also has a hidden name field that takes their place while renaming.
fn slot_row(slot: SaveSlot, buttons: Vec<Box<dyn Scene>>, renamable: bool) -> impl Scene {
    let rename: Vec<Box<dyn Scene>> = if renamable {
        vec![Box::new(rename_controls(slot))]
    } else {
        Vec::new()
    };
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(12),
            padding: UiRect::all(px(10)),
            border: UiRect::all(px(1)),
        }
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Node {
                flex_grow: 1.0,
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
            }
            SaveSlotLabels(slot)
            Children [
                Text("")
                SaveSlotTitle(slot)
                TextFont { font_size: px(14) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                --
                Text("")
                SaveSlotDetails(slot)
                TextFont { font_size: px(12) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            ]
            --
            // Shown in place of the labels and buttons while renaming. Rows
            // that cannot be renamed leave it empty.
            Node { display: Display::None, flex_grow: 1.0, min_width: px(0) }
            SaveRenameControls(slot)
            Children [ {rename} ]
            --
            Node { flex_direction: FlexDirection::Row, column_gap: px(8) }
            SaveSlotActions(slot)
            Children [ {buttons} ]
        ]
    }
}

/// Puts the row into renaming, starting from its current name.
fn rename_button(slot: SaveSlot) -> impl Scene {
    bsn! {
        @action_button("saves.rename", CarbonButtonTone::Secondary)
        SaveSlotButton { slot, kind: SaveSlotButtonKind::Rename }
        on(move |_activate: On<Activate>,
            slots: Res<SaveSlots>,
            mut rename: ResMut<SaveRenameState>| {
            let name = slots.get(slot).and_then(|summary| summary.name.clone());
            rename.start(slot, name.unwrap_or_default());
        })
    }
}

/// The name field with OK and Cancel. Enter in the field also confirms; a
/// blank name gives the slot back its number.
fn rename_controls(slot: SaveSlot) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            @text_field("saves.rename_placeholder", MAX_SAVE_NAME_CHARS)
            SaveRenameField(slot)
            Node { flex_grow: 1.0, min_width: px(120) }
            on(|change: On<CarbonTextChanged>, mut rename: ResMut<SaveRenameState>| {
                rename.text.clone_from(&change.value);
            })
            on(move |mut input: On<FocusedInput<KeyboardInput>>,
                mut rename: ResMut<SaveRenameState>,
                mut request: ResMut<SaveRequest>| {
                let key = &input.input;
                if key.key_code == KeyCode::Enter && key.state == ButtonState::Pressed && !key.repeat {
                    input.propagate(false);
                    confirm_rename(slot, &mut rename, &mut request);
                }
            })
            --
            @action_button("saves.rename_ok", CarbonButtonTone::Primary)
            on(move |_activate: On<Activate>,
                mut rename: ResMut<SaveRenameState>,
                mut request: ResMut<SaveRequest>| {
                confirm_rename(slot, &mut rename, &mut request);
            })
            --
            @action_button("saves.rename_cancel", CarbonButtonTone::Secondary)
            on(|_activate: On<Activate>, mut rename: ResMut<SaveRenameState>| {
                rename.stop();
            })
        ]
    }
}

fn confirm_rename(slot: SaveSlot, rename: &mut SaveRenameState, request: &mut SaveRequest) {
    if rename.editing == Some(slot) {
        request.0 = Some(SaveAction::Rename(slot, rename.text.clone()));
        rename.stop();
    }
}

fn load_button(slot: SaveSlot) -> impl Scene {
    bsn! {
        @action_button("saves.load", CarbonButtonTone::Primary)
        SaveSlotButton { slot, kind: SaveSlotButtonKind::Load }
        on(move |_activate: On<Activate>, mut request: ResMut<SaveRequest>| {
            request.0 = Some(SaveAction::Load(slot));
        })
    }
}

/// Deleting cannot be undone, so it asks for a second click.
fn delete_button(slot: SaveSlot) -> impl Scene {
    bsn! {
        @confirm_button("saves.delete", "saves.delete_confirm", CarbonButtonTone::Danger)
        SaveSlotButton { slot, kind: SaveSlotButtonKind::Delete }
        on(move |activate: On<Activate>,
            mut confirms: Query<&mut ConfirmButton>,
            mut request: ResMut<SaveRequest>| {
            if confirm_activation(&mut confirms, activate.entity) {
                request.0 = Some(SaveAction::Delete(slot));
            }
        })
    }
}

/// Saving into an empty slot happens at once; overwriting a saved game asks
/// for a second click.
fn save_button(slot: SaveSlot) -> impl Scene {
    bsn! {
        @confirm_button("saves.save", "saves.overwrite_confirm", CarbonButtonTone::Primary)
        SaveSlotButton { slot, kind: SaveSlotButtonKind::Save }
        on(move |activate: On<Activate>,
            view_model: Res<SaveSlotsViewModel>,
            mut confirms: Query<&mut ConfirmButton>,
            mut request: ResMut<SaveRequest>| {
            let filled = view_model.row(slot).is_some_and(|row| row.filled);
            if !filled || confirm_activation(&mut confirms, activate.entity) {
                request.0 = Some(SaveAction::Save(slot));
            }
        })
    }
}
