//! What picks the view, each told apart by its shape: underlined tabs change
//! the page, a joined switch the half of a page, and outlined chips filter a
//! list. Filled buttons (`screen_tab`) are left for what is chosen itself.

use bevy::{
    feathers::focus::FocusIndicator,
    input_focus::tab_navigation::TabIndex,
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

use crate::{CarbonTab, CarbonText, CarbonTheme, dusk::narrow_font};

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chooser {
    #[default]
    Page,
    Switch,
    Filter,
}

/// The text of a [`Chooser`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ChooserLabel;

/// The row its choices stand in.
pub fn chooser_row(kind: Chooser) -> impl Scene {
    let (gap, padding, line) = match kind {
        Chooser::Page => (22.0, 0.0, 1.0),
        Chooser::Switch => (2.0, 3.0, 0.0),
        Chooser::Filter => (6.0, 0.0, 0.0),
    };
    let width = if kind == Chooser::Switch {
        Val::Auto
    } else {
        percent(100)
    };
    bsn! {
        Node {
            width,
            align_self: AlignSelf::Start,
            flex_shrink: 0.0,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(gap),
            row_gap: px(6),
            padding: UiRect::all(px(padding)),
            border: UiRect::bottom(px(line)),
            border_radius: BorderRadius::all(px(if kind == Chooser::Switch { 5.0 } else { 0.0 })),
        }
        template(move |ctx| {
            let deep = ctx.resource::<CarbonTheme>().surface_deep;
            Ok(BackgroundColor(if kind == Chooser::Switch { deep } else { Color::NONE }))
        })
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line_strong)))
    }
}

/// One choice. Select it through its `CarbonTab`; the caller adds what it does.
pub fn chooser(kind: Chooser, label: &'static str) -> impl Scene {
    let (height, padding, border, radius, size) = match kind {
        Chooser::Page => (40.0, 2.0, UiRect::bottom(px(3)), 0.0, 22.0),
        Chooser::Switch => (28.0, 18.0, UiRect::ZERO, 4.0, 16.0),
        Chooser::Filter => (26.0, 11.0, UiRect::all(px(1)), 13.0, 15.0),
    };
    bsn! {
        Node {
            height: px(height),
            padding: UiRect::horizontal(px(padding)),
            align_items: AlignItems::Center,
            border,
            border_radius: BorderRadius::all(px(radius)),
        }
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        template(move |_| Ok(kind))
        CarbonTab { selected: false }
        BackgroundColor(Color::NONE)
        BorderColor
        Children [
            Text("")
            CarbonText(label)
            ChooserLabel
            Pickable::IGNORE
            TextLayout { linebreak: LineBreak::NoWrap }
            template(move |ctx| {
                Ok(narrow_font(ctx.resource::<AssetServer>(), kind != Chooser::Filter, size))
            })
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
        ]
    }
}

pub(crate) fn update_choosers(
    theme: Res<CarbonTheme>,
    mut choosers: Query<(
        &Chooser,
        &CarbonTab,
        &Hovered,
        &Children,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut labels: Query<&mut TextColor, With<ChooserLabel>>,
) {
    for (kind, tab, hovered, children, mut background, mut border) in &mut choosers {
        let hovered = hovered.get();
        let (fill, line) = match (kind, tab.selected) {
            (Chooser::Page, true) => (Color::NONE, theme.accent),
            (Chooser::Page, false) => (
                Color::NONE,
                if hovered {
                    theme.line_strong
                } else {
                    Color::NONE
                },
            ),
            (Chooser::Switch, true) => (theme.panel_raised, Color::NONE),
            (Chooser::Switch, false) => (
                if hovered {
                    theme.panel_alt
                } else {
                    Color::NONE
                },
                Color::NONE,
            ),
            (Chooser::Filter, true) => (theme.panel_raised, theme.ink),
            (Chooser::Filter, false) => (
                if hovered {
                    theme.panel_alt
                } else {
                    Color::NONE
                },
                theme.line_strong,
            ),
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(line));
        let ink = if tab.selected || hovered {
            theme.ink
        } else {
            theme.muted
        };
        for child in children {
            if let Ok(mut color) = labels.get_mut(*child) {
                color.set_if_neq(TextColor(ink));
            }
        }
    }
}
