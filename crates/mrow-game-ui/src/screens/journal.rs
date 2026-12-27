//! BSN scene for the journal window: a tab per category, the pictures of its
//! entries as cards, and beside them the chosen one large with where to find
//! it. `ui/journal.rs` fills it.

use bevy::{
    feathers::focus::FocusIndicator,
    input_focus::tab_navigation::TabIndex,
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::{Activate, Button},
    window::SystemCursorIcon,
};
use mrow_gameplay::{
    journal::{Category, Subject},
    ui_stack::UiLayer,
};
use mrow_ui::{
    CarbonTheme, Chooser, WindowSize, WindowSpec, chooser, chooser_row, muted_text,
    window_columns_scrolling,
};

use super::window::game_window;
use crate::journal::{EntryCard, EntryPart, EntryText, JournalPage, JournalTab, ShownEntry};

/// Width of the entry shown large, and the cards in a row beside it.
const LARGE: f32 = 460.0;
const COLUMNS: u16 = 3;

const fn label(category: Category) -> &'static str {
    match category {
        Category::Places => "journal.category.places",
        Category::Ways => "journal.category.ways",
        Category::Sky => "journal.category.sky",
        Category::Land => "journal.category.land",
        Category::Coast => "journal.category.coast",
    }
}

pub(crate) fn journal_panel() -> impl Scene {
    let spec = WindowSpec::new("journal.title", WindowSize::Sheet)
        .with_help("journal.title", "journal.help")
        .closable();
    let tabs: Vec<_> = Category::ALL.into_iter().map(tab).collect();
    let pages: Vec<_> = Category::ALL.into_iter().map(page).collect();
    bsn! {
        @game_window(32, UiLayer::Journal, spec, bsn_list! {
            @chooser_row(Chooser::Page)
            Children [ {tabs} ]
            --
            @window_columns_scrolling(LARGE, shown_entry(), pages)
        })
    }
}

fn tab(category: Category) -> impl Scene {
    bsn! {
        @chooser(Chooser::Page, label(category))
        template(move |_| Ok(JournalTab(category)))
        on(move |_activate: On<Activate>, mut shown: ResMut<ShownEntry>| {
            shown.turn_to(category);
        })
    }
}

fn shown_entry() -> impl SceneList {
    bsn_list! {
        @picture(EntryPart::Shown, 14.0)
        --
        @entry_text(EntryText::Name(EntryPart::Shown), 20.0, false)
        --
        @entry_text(EntryText::Hint, 14.0, true)
        --
        @muted_text("journal.how", 12.0)
        Node { margin: UiRect::top(px(8)) }
    }
}

fn page(category: Category) -> impl Scene {
    let cards: Vec<_> = category.subjects().map(card).collect();
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            display: Display::Grid,
            grid_template_columns: {vec![RepeatedGridTrack::minmax(
                COLUMNS,
                MinTrackSizingFunction::Px(0.0),
                MaxTrackSizingFunction::Fraction(1.0),
            )]},
            column_gap: px(8),
            row_gap: px(8),
        }
        template(move |_| Ok(JournalPage(category)))
        Children [ {cards} ]
    }
}

/// An entry on its page. Focus shows it large (`show_focused_entry`), which
/// a click brings too.
fn card(subject: Subject) -> impl Scene {
    bsn! {
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        Node {
            min_width: px(0),
            padding: UiRect::all(px(6)),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        BorderColor
        template(move |_| Ok(EntryCard(subject)))
        Children [
            @picture(EntryPart::Of(subject), 12.0)
            --
            @entry_text(EntryText::Name(EntryPart::Of(subject)), 13.0, false)
        ]
    }
}

/// The frame of a picture, with what stands in it while there is none.
fn picture(part: EntryPart, size: f32) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            aspect_ratio: {Some(16.0 / 9.0)},
            padding: UiRect::all(px(10)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(4)),
        }
        Pickable::IGNORE
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
        Children [
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
            }
            ImageNode { color: Color::NONE }
            Pickable::IGNORE
            template(move |_| Ok(part))
            --
            @entry_text(EntryText::Blank(part), size, true)
            TextLayout { justify: Justify::Center }
        ]
    }
}

fn entry_text(text: EntryText, size: f32, muted: bool) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(text))
        TextFont { font_size: px(size) }
        Pickable::IGNORE
        template(move |ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(TextColor(if muted { theme.muted } else { theme.ink }))
        })
    }
}
