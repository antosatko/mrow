//! Form controls: a dropdown and a single-line text field.
//!
//! Both wrap Feathers controls, so they keep Feathers' keyboard handling,
//! focus outline, and popup placement. Carbon adds a data-driven surface:
//!
//! - A dropdown is spawned with a fixed number of option slots. The owning
//!   screen's projection writes the options and the selected index to its
//!   [`CarbonDropdown`] component; Carbon fills the rows, hides unused slots,
//!   and keeps the caption and selection in step. When the player picks an
//!   option, the dropdown triggers [`CarbonDropdownChanged`].
//! - A text field triggers [`CarbonTextChanged`] with its whole text after
//!   every edit, and shows a localized placeholder while empty.
//!
//! Neither control stores the game's value: the observer writes it into the
//! owning model, and projection writes it back.

use bevy::{
    ecs::system::SystemParam,
    feathers::controls::{
        FeathersListRow, FeathersMenuButton, FeathersSelect, FeathersTextInput,
        FeathersTextInputContainer,
    },
    feathers::display::caption,
    prelude::*,
    text::{EditableText, TextCursorStyle, TextEditChange},
    ui::{InteractionDisabled, Selected},
    ui_widgets::{MenuFocusState, MenuPopup, SetSelected, ValueChange},
};

use crate::{CarbonTheme, display::show_node, strings::CarbonText};

/// Options and selection of a [`dropdown`]. Written by the owning screen's
/// projection; options beyond the dropdown's slot count are not shown.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct CarbonDropdown {
    pub options: Vec<String>,
    pub selected: Option<usize>,
}

/// The player picked option `index` of `dropdown`. Not triggered when the
/// selection only follows a projection change.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct CarbonDropdownChanged {
    #[event_target]
    pub dropdown: Entity,
    pub index: usize,
}

/// The text of `field`, a [`text_field`]'s root entity, changed to `value`.
#[derive(EntityEvent, Clone, Debug)]
pub struct CarbonTextChanged {
    #[event_target]
    pub field: Entity,
    pub value: String,
}

/// A dropdown's list row for the option at this index.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct DropdownRow(usize);

/// Caption of the list row for the option at this index.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct DropdownRowLabel(usize);

/// The editable part of a [`text_field`], with the text last reported.
#[derive(Component, Clone, Debug, Default)]
pub struct CarbonTextField {
    reported: String,
}

/// Placeholder shown in a [`text_field`] while it is empty.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct TextFieldPlaceholder;

/// A dropdown with room for `slots` options. Put the owning screen's
/// observer for [`CarbonDropdownChanged`] on it, and a marker its projection
/// can find to write [`CarbonDropdown`].
pub fn dropdown(slots: usize) -> impl Scene {
    let rows: Vec<Box<dyn SceneList>> = (0..slots)
        .map(|slot| -> Box<dyn SceneList> {
            bsn! {
                @FeathersListRow
                DropdownRow(slot)
                Children [ @caption("") DropdownRowLabel(slot) ]
            }
            .into()
        })
        .collect();
    let rows: Box<dyn SceneList> = Box::new(rows);
    bsn! {
        @FeathersSelect { @options: rows }
        Node { min_width: px(160) }
        CarbonDropdown
        on(report_dropdown_choice)
    }
}

/// Whether the list of a dropdown is open, which then takes Escape.
#[derive(SystemParam)]
pub struct OpenDropdown<'w, 's>(Query<'w, 's, &'static MenuFocusState, With<MenuPopup>>);

impl OpenDropdown<'_, '_> {
    pub fn is_open(&self) -> bool {
        self.0.iter().any(|state| *state != MenuFocusState::Closed)
    }
}

/// Text cursor width as a fraction of the font size.
const TEXT_CURSOR_WIDTH_EM: f32 = 0.1;

/// A single-line text field. `placeholder` is a strings key shown while the
/// field is empty; `max_characters` caps the length. Put the observer for
/// [`CarbonTextChanged`] on it.
pub fn text_field(placeholder: &'static str, max_characters: usize) -> impl Scene {
    bsn! {
        @FeathersTextInputContainer
        Node { min_width: px(120) }
        Children [
            @FeathersTextInput { @max_characters: {Some(max_characters)} }
            // Feathers draws a 0.3 em cursor; a thin caret reads better.
            EditableText { cursor_width: TEXT_CURSOR_WIDTH_EM }
            CarbonTextField
            on(report_text_change)
            --
            Text("")
            CarbonText(placeholder)
            TextFieldPlaceholder
            Node { position_type: PositionType::Absolute, left: px(6) }
            Pickable::IGNORE
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
        ]
    }
}

fn report_dropdown_choice(
    change: On<ValueChange<Entity>>,
    dropdowns: Query<&CarbonDropdown>,
    rows: Query<&DropdownRow>,
    mut commands: Commands,
) {
    let (Ok(dropdown), Ok(row)) = (dropdowns.get(change.source), rows.get(change.value)) else {
        return;
    };
    if dropdown.selected != Some(row.0) {
        commands.trigger(CarbonDropdownChanged {
            dropdown: change.source,
            index: row.0,
        });
    }
}

fn report_text_change(
    edit: On<TextEditChange>,
    mut fields: Query<(&EditableText, &mut CarbonTextField, &ChildOf)>,
    mut commands: Commands,
) {
    let Ok((text, mut state, parent)) = fields.get_mut(edit.event_target()) else {
        return;
    };
    // The editable text sits inside the field's frame, which is the entity
    // the owning screen observes.
    let field = parent.parent();
    let value = text.value().to_string();
    // Cursor moves also trigger `TextEditChange`; report text changes only.
    if state.reported != value {
        state.reported.clone_from(&value);
        commands.trigger(CarbonTextChanged { field, value });
    }
}

pub(crate) type RowParts = (
    &'static DropdownRow,
    &'static mut Node,
    Has<Selected>,
    Has<InteractionDisabled>,
);

/// Fills a dropdown's rows and caption from its [`CarbonDropdown`], and
/// selects the row it names.
pub(crate) fn sync_dropdowns(
    dropdowns: Query<(Entity, &CarbonDropdown), Changed<CarbonDropdown>>,
    children: Query<&Children>,
    mut rows: Query<RowParts>,
    row_labels: Query<&DropdownRowLabel>,
    menu_buttons: Query<(), With<FeathersMenuButton>>,
    mut texts: Query<&mut Text>,
    mut commands: Commands,
) {
    for (dropdown, model) in &dropdowns {
        let option = |slot: usize| model.options.get(slot).map_or("", String::as_str);
        for descendant in children.iter_descendants(dropdown) {
            if let Ok((row, mut node, selected, disabled)) = rows.get_mut(descendant) {
                let used = row.0 < model.options.len();
                show_node(&mut node, used);
                if used == disabled {
                    if used {
                        commands.entity(descendant).remove::<InteractionDisabled>();
                    } else {
                        commands.entity(descendant).insert(InteractionDisabled);
                    }
                }
                if model.selected == Some(row.0) && used && !selected {
                    commands.trigger(SetSelected {
                        entity: dropdown,
                        row: descendant,
                    });
                }
            } else if let Ok(label) = row_labels.get(descendant) {
                set_text(&mut texts, descendant, option(label.0));
            } else if menu_buttons.contains(descendant) {
                // The button's caption is its first text.
                let caption = children
                    .iter_descendants(descendant)
                    .find(|entity| texts.contains(*entity));
                if let Some(caption) = caption {
                    set_text(&mut texts, caption, model.selected.map_or("", option));
                }
            }
        }
    }
}

fn set_text(texts: &mut Query<&mut Text>, entity: Entity, value: &str) {
    if let Ok(mut text) = texts.get_mut(entity)
        && text.0 != value
    {
        value.clone_into(&mut text.0);
    }
}

/// Colours text field cursors and selections from the Carbon palette: the
/// cursor in `ink`, the selection in translucent `accent`. Feathers only
/// sets these when its own theme changes, so a field spawned later would
/// keep Bevy's dim default.
pub(crate) fn style_text_field_cursors(
    theme: Res<CarbonTheme>,
    mut fields: Query<&mut TextCursorStyle, With<CarbonTextField>>,
    added: Query<(), Added<CarbonTextField>>,
) {
    if !theme.is_changed() && added.is_empty() {
        return;
    }
    for mut style in &mut fields {
        style.color = theme.ink;
        style.selection_color = theme.accent.with_alpha(0.45);
        style.unfocused_selection_color = theme.accent.with_alpha(0.2);
    }
}

/// Shows a text field's placeholder only while the field is empty.
pub(crate) fn sync_text_field_placeholders(
    fields: Query<(&EditableText, &ChildOf), (With<CarbonTextField>, Changed<EditableText>)>,
    children: Query<&Children>,
    mut placeholders: Query<&mut Node, With<TextFieldPlaceholder>>,
) {
    for (text, parent) in &fields {
        let display = if text.value().to_string().is_empty() {
            Display::Flex
        } else {
            Display::None
        };
        let Ok(siblings) = children.get(parent.parent()) else {
            continue;
        };
        for sibling in siblings.iter() {
            if let Ok(mut node) = placeholders.get_mut(sibling)
                && node.display != display
            {
                node.display = display;
            }
        }
    }
}
