//! Save slot rows of the load screen and the game's save and load windows:
//! the view model of what each row says, the projection that keeps the
//! rows, their buttons, and the "no saves" line in step with it, and the
//! state of renaming a slot in place.

use std::{
    collections::HashMap,
    time::{Duration, SystemTime},
};

use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::{EditableText, TextEdit},
    ui::InteractionDisabled,
};
use mrow_ui::{CarbonInline, CarbonStrings};

use crate::{races::mode_name, strings::number};
use mrow_gameplay::{SaveSlot, SaveSlots, SaveSummary, ui_stack::UiStack};

/// What one save slot row says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct SaveRowView {
    pub(super) title: String,
    /// Distance driven and when it was saved; or that it is empty.
    pub(super) details: String,
    pub(super) filled: bool,
}

/// Display-only state of the save slot rows.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub(super) struct SaveSlotsViewModel {
    pub(super) rows: HashMap<SaveSlot, SaveRowView>,
    /// Whether any slot, the autosave included, holds a game.
    pub(super) any: bool,
}

impl SaveSlotsViewModel {
    fn update(&mut self, slots: &SaveSlots, strings: &CarbonStrings, now: SystemTime) {
        let rows = SaveSlot::all()
            .map(|slot| {
                let summary = slots.get(slot);
                let view = SaveRowView {
                    title: summary
                        .and_then(|summary| summary.name.clone())
                        .unwrap_or_else(|| slot_title(slot, strings)),
                    details: summary.map_or_else(
                        || strings.plain("saves.empty", &[]),
                        |summary| slot_details(summary, strings, now),
                    ),
                    filled: summary.is_some(),
                };
                (slot, view)
            })
            .collect();
        let next = Self {
            rows,
            any: !slots.is_empty(),
        };
        if *self != next {
            *self = next;
        }
    }

    pub(super) fn row(&self, slot: SaveSlot) -> Option<&SaveRowView> {
        self.rows.get(&slot)
    }
}

fn slot_title(slot: SaveSlot, strings: &CarbonStrings) -> String {
    match slot {
        SaveSlot::Autosave => strings.plain("saves.autosave", &[]),
        SaveSlot::Manual(n) => strings.plain("saves.slot", &[("number", number(u32::from(n)))]),
    }
}

fn slot_details(summary: &SaveSummary, strings: &CarbonStrings, now: SystemTime) -> String {
    let mode = strings.text(mode_name(summary.mode));
    let km = format!("{:.1}", summary.odometer / 1000.0);
    strings.plain(
        "saves.details",
        &[
            ("mode", CarbonInline::text(mode)),
            ("distance", CarbonInline::text(km)),
            (
                "when",
                CarbonInline::text(saved_ago(summary.saved_at, now, strings)),
            ),
        ],
    )
}

/// How long ago a slot was saved, in the largest whole unit.
fn saved_ago(saved_at: Option<SystemTime>, now: SystemTime, strings: &CarbonStrings) -> String {
    let Some(age) = saved_at.map(|at| now.duration_since(at).unwrap_or(Duration::ZERO)) else {
        return strings.plain("saves.unknown_time", &[]);
    };
    let minutes = age.as_secs() / 60;
    let (key, count) = match minutes {
        0 => return strings.plain("saves.just_now", &[]),
        1..60 => ("saves.minutes_ago", minutes),
        60..1440 => ("saves.hours_ago", minutes / 60),
        _ => ("saves.days_ago", minutes / 1440),
    };
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    strings.plain(key, &[("count", number(count))])
}

/// A save slot row's title line.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveSlotTitle(pub(super) SaveSlot);

/// A save slot row's details line.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveSlotDetails(pub(super) SaveSlot);

/// What a save slot row's button does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SaveSlotButtonKind {
    #[default]
    Save,
    Load,
    Delete,
    Rename,
}

/// A save slot row's button. Load is disabled, and Delete and Rename hidden,
/// while the slot is empty.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveSlotButton {
    pub(super) slot: SaveSlot,
    pub(super) kind: SaveSlotButtonKind,
}

/// The line shown on the load screen while there is no save at all.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct NoSavesText;

/// Rebuilds the view model when the slots or the language change, and when
/// a window opens, so "saved … ago" is current whenever the list is shown.
pub(super) fn sync_save_slots_view_model(
    slots: Res<SaveSlots>,
    strings: Res<CarbonStrings>,
    ui: Option<Res<UiStack>>,
    added: Query<(), Added<SaveSlotTitle>>,
    mut view_model: ResMut<SaveSlotsViewModel>,
) {
    let ui_changed = ui.is_some_and(|ui| ui.is_changed());
    if !slots.is_changed() && !strings.is_changed() && !ui_changed && added.is_empty() {
        return;
    }
    view_model.update(&slots, &strings, SystemTime::now());
}

type TitleFilter = (With<SaveSlotTitle>, Without<SaveSlotDetails>);
type DetailsFilter = (With<SaveSlotDetails>, Without<SaveSlotTitle>);
type EmptyFilter = (With<NoSavesText>, Without<SaveSlotButton>);

pub(super) fn save_slots_projection(
    view_model: Res<SaveSlotsViewModel>,
    mut titles: Query<(&SaveSlotTitle, &mut Text), TitleFilter>,
    mut details: Query<(&SaveSlotDetails, &mut Text), DetailsFilter>,
    mut buttons: Query<(Entity, &SaveSlotButton, &mut Node, Has<InteractionDisabled>)>,
    mut empty_lines: Query<&mut Node, EmptyFilter>,
    added: Query<
        (),
        Or<(
            Added<SaveSlotTitle>,
            Added<SaveSlotButton>,
            Added<NoSavesText>,
        )>,
    >,
    mut commands: Commands,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (title, mut text) in &mut titles {
        if let Some(row) = view_model.row(title.0)
            && text.0 != row.title
        {
            text.0.clone_from(&row.title);
        }
    }
    for (line, mut text) in &mut details {
        if let Some(row) = view_model.row(line.0)
            && text.0 != row.details
        {
            text.0.clone_from(&row.details);
        }
    }
    for (entity, button, mut node, disabled) in &mut buttons {
        let filled = view_model.row(button.slot).is_some_and(|row| row.filled);
        let (shown, enabled) = match button.kind {
            SaveSlotButtonKind::Save => (true, true),
            SaveSlotButtonKind::Load => (true, filled),
            SaveSlotButtonKind::Delete | SaveSlotButtonKind::Rename => (filled, filled),
        };
        set_display(&mut node, shown);
        if enabled && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !enabled && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
    }
    for mut node in &mut empty_lines {
        set_display(&mut node, !view_model.any);
    }
}

/// Renaming a slot in place: which slot's row shows its name field, and the
/// text typed so far. Input state of the UI, not a saved value; gameplay
/// gets the name through `SaveAction::Rename`.
#[derive(Resource, Debug, Default)]
pub(super) struct SaveRenameState {
    pub(super) editing: Option<SaveSlot>,
    pub(super) text: String,
    /// The field still has to be filled with the current name and focused.
    pub(super) focus_pending: bool,
}

impl SaveRenameState {
    pub(super) fn start(&mut self, slot: SaveSlot, current_name: String) {
        self.editing = Some(slot);
        self.text = current_name;
        self.focus_pending = true;
    }

    pub(super) fn stop(&mut self) {
        self.editing = None;
        self.focus_pending = false;
    }
}

/// A row's title and details, hidden while it is being renamed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveSlotLabels(pub(super) SaveSlot);

/// A row's buttons, hidden while it is being renamed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveSlotActions(pub(super) SaveSlot);

/// Holds a row's name field with its OK and Cancel buttons; shown only while
/// the row is being renamed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveRenameControls(pub(super) SaveSlot);

/// A row's name field (the Carbon `text_field` frame).
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct SaveRenameField(pub(super) SaveSlot);

type LabelsFilter = (
    With<SaveSlotLabels>,
    Without<SaveSlotActions>,
    Without<SaveRenameControls>,
);
type ActionsFilter = (
    With<SaveSlotActions>,
    Without<SaveSlotLabels>,
    Without<SaveRenameControls>,
);
type ControlsFilter = (
    With<SaveRenameControls>,
    Without<SaveSlotLabels>,
    Without<SaveSlotActions>,
);

/// Swaps the row being renamed between its labels and buttons and its name
/// field.
pub(super) fn save_rename_projection(
    rename: Res<SaveRenameState>,
    mut labels: Query<(&SaveSlotLabels, &mut Node), LabelsFilter>,
    mut actions: Query<(&SaveSlotActions, &mut Node), ActionsFilter>,
    mut controls: Query<(&SaveRenameControls, &mut Node), ControlsFilter>,
    added: Query<(), Added<SaveRenameControls>>,
) {
    if !rename.is_changed() && added.is_empty() {
        return;
    }
    let editing = |slot: SaveSlot| rename.editing == Some(slot);
    for (row, mut node) in &mut labels {
        set_display(&mut node, !editing(row.0));
    }
    for (row, mut node) in &mut actions {
        set_display(&mut node, !editing(row.0));
    }
    for (row, mut node) in &mut controls {
        set_display(&mut node, editing(row.0));
    }
}

/// Fills the name field of the row just put into renaming with its current
/// name and gives it keyboard focus.
pub(super) fn focus_save_rename_field(
    mut rename: ResMut<SaveRenameState>,
    fields: Query<(&SaveRenameField, &Children)>,
    mut texts: Query<&mut EditableText>,
    mut focus: ResMut<InputFocus>,
) {
    if !rename.focus_pending {
        return;
    }
    rename.focus_pending = false;
    let Some(slot) = rename.editing else {
        return;
    };
    for (field, children) in &fields {
        if field.0 != slot {
            continue;
        }
        for child in children.iter() {
            if let Ok(mut text) = texts.get_mut(child) {
                text.clear();
                if !rename.text.is_empty() {
                    text.queue_edit(TextEdit::Insert(rename.text.as_str().into()));
                }
                focus.set(child, FocusCause::Navigated);
            }
        }
    }
}

/// Stops renaming when a window opens or closes over the game, as when
/// Escape closes the save window while the name field has focus.
pub(super) fn stop_save_rename_on_window_change(
    ui: Res<UiStack>,
    mut rename: ResMut<SaveRenameState>,
) {
    if ui.is_changed() && rename.editing.is_some() {
        rename.stop();
    }
}

pub(super) fn reset_save_rename(mut rename: ResMut<SaveRenameState>) {
    rename.stop();
}

fn set_display(node: &mut Node, shown: bool) {
    let display = if shown { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
}
