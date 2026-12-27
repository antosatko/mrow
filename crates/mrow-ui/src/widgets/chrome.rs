//! Page chrome widgets: root, panels, titles, headers, tabs, buttons, text
//! helpers, key hints, and reference terms.

use crate::strings::{CarbonText, CarbonUppercase};
use bevy::{
    app::Propagate,
    feathers::focus::FocusIndicator,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::caption,
        theme::{SurfaceLevel, ThemeBackgroundColor, ThemeContext},
        tokens,
    },
    input_focus::tab_navigation::TabIndex,
    picking::cursor::EntityCursor,
    picking::hover::Hovered,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

use super::*;
use crate::{
    CarbonButtonTone, CarbonReference, CarbonReferenceTrigger, CarbonStatus, CarbonTheme,
    dusk::heading,
    reference::{ReferenceLink, reference_click},
    theme::{CarbonButtonStyle, CarbonTab},
};

/// Height of a button and a tab in px.
pub const BUTTON_HEIGHT: f32 = 30.0;

/// Full-window layout root with the Carbon page surface.
pub fn root() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: percent(100),
            min_width: px(0),
            min_height: px(0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Stretch,
            align_content: AlignContent::Start,
            column_gap: px(16),
            row_gap: px(16),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().page)))
    }
}

/// Raised content surface. Group content with spacing instead of outlining it.
pub fn panel(width: Val) -> impl Scene {
    bsn! {
        Node {
            width,
            min_width: px(0),
            flex_shrink: 1.0,
            padding: UiRect::all(px(15)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(12),
            border_radius: BorderRadius::all(px(4)),
        }
        ThemeBackgroundColor(tokens::PANE_BODY_BG)
        Propagate::<ThemeContext>(ThemeContext(SurfaceLevel::Higher))
    }
}

/// A plain page title for screens where contextual help would be redundant.
pub fn page_title(title: &'static str) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_height: px(34),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
        }
        Children [
            Text(title)
            CarbonText(title)
            // Titles are one line. A wrapping title is measured as one word per
            // line and reserves that height even when it fits.
            TextLayout { linebreak: LineBreak::NoWrap }
            @heading(28.0)
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

/// One-line screen title with a delayed help card. The optional second row is
/// composed by placing screen_tabs() and screen_tab() directly below it.
pub fn page_header(
    title: &'static str,
    help_title: &'static str,
    help_description: &'static str,
) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::bottom(px(8)),
        }
        Children [
            Node {
                width: percent(100),
                min_height: px(34),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(12),
            }
            Children [
                Text(title)
                CarbonText(title)
                // Titles are one line. A wrapping title is measured as one word per
                // line and reserves that height even when it fits.
                TextLayout { linebreak: LineBreak::NoWrap }
                @heading(28.0)
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                --
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                }
                --
                @help_affordance(help_title, help_description)
            ]
        ]
    }
}

/// Round "?" control that shows a help card after a short hover dwell.
pub fn help_affordance(help_title: &'static str, help_description: &'static str) -> impl Scene {
    // Screen help is hover-only, as in the design: clicks stay with the window.
    let guide = Some(CarbonReference::guide(help_title, help_description));
    bsn! {
        Button
        Hovered(false)
        CarbonButtonStyle { tone: CarbonButtonTone::Secondary, selected: false }
        CarbonReferenceTrigger(guide)
        // Title-bar controls come after the window's content in tab order.
        TabIndex(1)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Help)
        Node {
            width: px(28),
            height: px(28),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(14)),
        }
        template(|ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(BackgroundColor(theme.button_background(
                CarbonButtonTone::Secondary,
                false,
                false,
            )))
        })
        Children [
            Text("?")
            TextFont { font_size: px(14) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
        ]
    }
}

/// Container for a screen's optional secondary navigation row.
pub fn screen_tabs() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            min_height: px(32),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(4),
            row_gap: px(4),
        }
    }
}

/// A tab label for the second row below a page title. Attach the screen's
/// navigation observer to this scene at the call site.
pub fn screen_tab(label: &'static str, selected: bool) -> impl Scene {
    let variant = ButtonVariant::selected(selected);
    bsn! {
        @FeathersButton {
            @variant: variant,
            @caption: bsn! { @caption(label) CarbonText(label) }
        }
        Node { height: px(BUTTON_HEIGHT), padding: UiRect::horizontal(px(12)) }
        CarbonTab { selected }
    }
}

/// Compact section title. Section titles are text only.
pub fn section_header(title: &'static str) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_height: px(24),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
        }
        Children [
            Text(title)
            CarbonText(title)
            @heading(17.0)
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

/// Primary, secondary, quiet, and destructive actions share one control shape.
/// Buttons are labelled with text only: the label already says what happens.
pub fn action_button(label: &'static str, tone: CarbonButtonTone) -> impl Scene {
    let variant = match tone {
        CarbonButtonTone::Primary => ButtonVariant::Primary,
        CarbonButtonTone::Ghost => ButtonVariant::Plain,
        CarbonButtonTone::Secondary | CarbonButtonTone::Danger => ButtonVariant::Normal,
    };
    bsn! {
        @FeathersButton {
            @variant: variant,
            @caption: bsn! { @caption(label) CarbonText(label) }
        }
        Node { height: px(BUTTON_HEIGHT), padding: UiRect::horizontal(px(12)) }
    }
}

/// Compact secondary copy for descriptions and helper notes.
pub fn muted_text(value: &'static str, size: f32) -> impl Scene {
    bsn! {
        Text(value)
        CarbonText(value)
        TextFont { font_size: px(size) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
    }
}

/// Small category/eyebrow label used above primary content, shown in
/// capitals (`CarbonUppercase`); write its string in sentence case.
pub fn eyebrow_text(value: &'static str) -> impl Scene {
    bsn! {
        Text(value)
        CarbonText(value)
        CarbonUppercase
        TextFont { font_size: px(12) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
    }
}

/// Keyboard hint with the key separated from its explanation.
pub fn key_hint(key: &'static str, label: &'static str) -> impl Scene {
    key_hint_with(bsn! { Text(key) }, label)
}

/// `key_hint` whose key is a caller-supplied `Text` scene, so a projection
/// can show the current binding of a rebindable action.
pub fn key_hint_with(key: impl Scene, label: &'static str) -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            @key_badge(key)
            --
            @muted_text(label, 12.0)
        ]
    }
}

/// A key cap on its own, such as the Interact key beside an action. `key`
/// provides the `Text` (projection can keep it on the current binding).
pub fn key_badge(key: impl Scene) -> impl Scene {
    bsn! {
        Node {
            min_height: px(22),
            min_width: px(22),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(8), px(3)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(5)),
        }
        template(|ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(BackgroundColor(theme.status_background(CarbonStatus::Neutral)))
        })
        Children [
            @{key}
            TextFont { font_size: px(12) }
            template(|ctx| {
                let theme = ctx.resource::<CarbonTheme>();
                Ok(TextColor(theme.status_color(CarbonStatus::Neutral)))
            })
        ]
    }
}

/// Inline linked term that opens the reference card: after a hover dwell, or
/// pinned on click.
pub fn reference_term(
    label: &'static str,
    title: &'static str,
    category: &'static str,
    description: &'static str,
) -> impl Scene {
    let entry = Some(CarbonReference {
        category,
        ..CarbonReference::tip(title, description)
    });
    bsn! {
        Text(label)
        CarbonText(label)
        TextFont { font_size: px(13) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().accent)))
        CarbonReferenceTrigger(entry)
        ReferenceLink
        EntityCursor::System(SystemCursorIcon::Pointer)
        on(reference_click)
    }
}
