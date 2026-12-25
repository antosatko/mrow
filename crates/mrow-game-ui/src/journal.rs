//! The journal window: which page and entry it shows, its ViewModel (names,
//! hints and pictures) and projection. The scene lives in
//! `screens/journal.rs`.

use bevy::{input_focus::InputFocus, prelude::*, ui_widgets::ScrollIntoView};
use mrow_gameplay::{
    journal::{Category, Journal, Subject},
    ui_stack::{UiLayer, UiStack},
};
use mrow_ui::{CarbonStrings, CarbonTab, CarbonTheme};

/// The page shown and the entry shown large. Kept while the game runs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShownEntry {
    category: Category,
    subject: Subject,
}

impl ShownEntry {
    pub(crate) fn turn_to(&mut self, category: Category) {
        if let Some(subject) = category.subjects().next()
            && self.category != category
        {
            *self = Self { category, subject };
        }
    }
}

/// A picture or a text of the window, of the entry shown large or of one on
/// the pages.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryPart {
    Shown,
    Of(Subject),
}

/// The texts of an entry: its name, what stands in place of a picture, and
/// the hint under the one shown large.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryText {
    Name(EntryPart),
    Blank(EntryPart),
    Hint,
}

/// The button of an entry, which shows it large.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct EntryCard(pub(crate) Subject);

/// The entries of a category, and the tab that shows them.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct JournalPage(pub(crate) Category);
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct JournalTab(pub(crate) Category);

#[derive(Clone, Debug, Default, PartialEq)]
struct EntryView {
    name: String,
    hint: String,
    /// Instead of a picture.
    blank: String,
    picture: Option<Handle<Image>>,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct JournalViewModel {
    shown: ShownEntry,
    /// One per subject, in the order of `Subject::ALL`.
    entries: Vec<EntryView>,
}

impl JournalViewModel {
    fn entry(&self, part: EntryPart) -> Option<&EntryView> {
        let subject = match part {
            EntryPart::Shown => self.shown.subject,
            EntryPart::Of(subject) => subject,
        };
        self.entries.get(subject as usize)
    }
}

pub(crate) fn subject_name(strings: &CarbonStrings, subject: Subject) -> String {
    strings.text(&format!("journal.subject.{}.name", subject.key()))
}

/// Shows the entry large whose card has focus, and scrolls to it, so that
/// moving over the pages by keyboard is enough to look at them.
pub(crate) fn show_focused_entry(
    focus: Res<InputFocus>,
    cards: Query<&EntryCard>,
    mut shown: ResMut<ShownEntry>,
    mut commands: Commands,
) {
    if !focus.is_changed() {
        return;
    }
    if let Some(entity) = focus.get()
        && let Ok(EntryCard(subject)) = cards.get(entity)
    {
        shown.set_if_neq(ShownEntry {
            category: subject.category(),
            subject: *subject,
        });
        commands.trigger(ScrollIntoView { entity });
    }
}

pub(crate) fn sync_journal_view_model(
    ui: Res<UiStack>,
    journal: Res<Journal>,
    shown: Res<ShownEntry>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<JournalViewModel>,
) {
    let changed =
        ui.is_changed() || journal.is_changed() || shown.is_changed() || strings.is_changed();
    if !changed || !ui.contains(UiLayer::Journal) {
        return;
    }
    let entries = Subject::ALL
        .into_iter()
        .map(|subject| {
            let hint = strings.text(&format!("journal.subject.{}.hint", subject.key()));
            let picture = journal.picture(subject).cloned();
            let blank = match (journal.has(subject), &picture) {
                (_, Some(_)) => String::new(),
                (true, None) => strings.text("journal.no_picture"),
                (false, None) => strings.text("journal.not_found"),
            };
            EntryView {
                name: subject_name(&strings, subject),
                hint,
                blank,
                picture,
            }
        })
        .collect();
    view_model.set_if_neq(JournalViewModel {
        shown: *shown,
        entries,
    });
}

pub(crate) fn journal_projection(
    view_model: Res<JournalViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<(), Added<JournalPage>>,
    mut texts: Query<(&EntryText, &mut Text)>,
    mut pictures: Query<(&EntryPart, &mut ImageNode)>,
    mut cards: Query<(&EntryCard, &mut BorderColor)>,
    mut tabs: Query<(&JournalTab, &mut CarbonTab)>,
    mut pages: Query<(&JournalPage, &mut Node, &mut Visibility)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut text) in &mut texts {
        let next = match *part {
            EntryText::Name(part) => view_model.entry(part).map(|entry| &entry.name),
            EntryText::Blank(part) => view_model.entry(part).map(|entry| &entry.blank),
            EntryText::Hint => (view_model.entry(EntryPart::Shown)).map(|entry| &entry.hint),
        };
        if let Some(next) = next
            && text.0 != *next
        {
            text.0.clone_from(next);
        }
    }
    for (part, mut node) in &mut pictures {
        let picture = view_model
            .entry(*part)
            .and_then(|entry| entry.picture.clone());
        let color = if picture.is_some() {
            Color::WHITE
        } else {
            Color::NONE
        };
        let picture = picture.unwrap_or_default();
        if node.image != picture || node.color != color {
            node.image = picture;
            node.color = color;
        }
    }
    for (card, mut border) in &mut cards {
        let color = if card.0 == view_model.shown.subject {
            theme.accent
        } else {
            theme.line
        };
        border.set_if_neq(BorderColor::all(color));
    }
    for (tab, mut state) in &mut tabs {
        state.set_if_neq(CarbonTab {
            selected: tab.0 == view_model.shown.category,
        });
    }
    for (page, mut node, mut visibility) in &mut pages {
        // Hidden as well, so that the keyboard skips it.
        let (display, visible) = if page.0 == view_model.shown.category {
            (Display::Grid, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(visible);
    }
}
