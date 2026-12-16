//! Toast notifications. Screens author a fixed set of toast slots inside a
//! `notification_stack`; a projection system fills each slot's text, sets its
//! `CarbonToast` status, and shows or hides it. Carbon colours the toast's
//! status accent from `CarbonToast` and raises a hovered toast.
//!
//! Toasts are interactive: each carries `Hovered` so the owner can keep a
//! hovered toast open, and a pointer click on it bubbles to the slot root,
//! where the owner can observe `PointerClick` to dismiss it.

use bevy::{
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui::RelativeCursorPosition,
    window::SystemCursorIcon,
};

use crate::{CarbonStatus, CarbonTheme};

/// Status of a toast slot. Update `status` to recolour the toast's accent.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarbonToast {
    pub status: CarbonStatus,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct CarbonToastAccent;

/// Column of toasts in the bottom-right corner, `bottom` above the screen
/// edge (leave room for HUD elements such as a minimap). The first slot is
/// drawn lowest and later slots stack upward. The column itself passes pointer
/// input through; only visible toasts receive it.
pub fn notification_stack(z_index: i32, bottom: Val, slots: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            bottom,
            width: px(340),
            max_width: percent(80),
            flex_direction: FlexDirection::ColumnReverse,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
        }
        GlobalZIndex(z_index)
        Pickable::IGNORE
        Children [
            {slots}
        ]
    }
}

/// One toast slot, hidden until a projection system shows it. `text` is the
/// message: a `Text` or a `rich_text` line, with any marker component the
/// projection needs. Font and colour are set here for a plain `Text`.
pub fn notification_toast(text: impl Scene) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Stretch,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_raised)))
        CarbonToast
        EntityCursor::System(SystemCursorIcon::Pointer)
        Hovered(false)
        RelativeCursorPosition
        Visibility::Hidden
        Children [
            Node {
                width: px(4),
                flex_shrink: 0.0,
            }
            CarbonToastAccent
            Pickable::IGNORE
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().muted)))
            --
            Node {
                flex_grow: 1.0,
                min_width: px(0),
                padding: UiRect::axes(px(12), px(9)),
            }
            Pickable::IGNORE
            Children [
                @{text}
                Pickable::IGNORE
                TextFont { font_size: px(13) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            ]
        ]
    }
}

pub(crate) fn update_toasts(
    theme: Res<CarbonTheme>,
    mut toasts: Query<
        (&CarbonToast, &Hovered, &Children, &mut BackgroundColor),
        Or<(Changed<CarbonToast>, Changed<Hovered>)>,
    >,
    mut accents: Query<&mut BackgroundColor, (With<CarbonToastAccent>, Without<CarbonToast>)>,
) {
    for (toast, hovered, children, mut background) in &mut toasts {
        background.0 = if hovered.get() {
            theme.line_strong
        } else {
            theme.panel_raised
        };
        for child in children {
            if let Ok(mut accent) = accents.get_mut(*child) {
                accent.0 = theme.status_color(toast.status);
            }
        }
    }
}
