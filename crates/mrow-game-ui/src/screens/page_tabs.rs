//! The row of tabs that turns a window's pages, with the buttons that do the
//! same shown at its ends while a controller or wheel is in use.

use bevy::prelude::*;
use mrow_gameplay::controls::{ActivePad, InputAction};
use mrow_ui::{Chooser, chooser_row, key_badge};

use crate::components::ActionKeyText;

/// A button's name, shown only while a controller or wheel is in use.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct PageHint;

/// `tabs` are `Chooser::Page` choosers.
pub(crate) fn page_tabs(tabs: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(12),
            // Room for the focus outline.
            padding: UiRect::top(px(4)),
        }
        Children [
            @page_hint(InputAction::PreviousPage)
            --
            @chooser_row(Chooser::Page)
            Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_shrink: 1.0 }
            Children [ {tabs} ]
            --
            @page_hint(InputAction::NextPage)
        ]
    }
}

/// Both buttons side by side, for tabs that stand above one another.
pub(crate) fn page_hints() -> impl Scene {
    bsn! {
        Node { column_gap: px(8), flex_shrink: 0.0 }
        Children [
            @page_hint(InputAction::PreviousPage)
            --
            @page_hint(InputAction::NextPage)
        ]
    }
}

fn page_hint(action: InputAction) -> impl Scene {
    bsn! {
        @key_badge(bsn! { Text("") ActionKeyText(action) })
        Node { display: Display::None }
        PageHint
    }
}

pub(crate) fn page_hints_projection(
    active: Res<ActivePad>,
    added: Query<(), Added<PageHint>>,
    mut hints: Query<&mut Node, With<PageHint>>,
) {
    if !active.is_changed() && added.is_empty() {
        return;
    }
    let display = if active.0.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut hints {
        mrow_ui::set_display(&mut node, display);
    }
}
