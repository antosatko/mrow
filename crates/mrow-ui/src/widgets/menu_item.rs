//! A line of a menu: large text at the left, marked while it is pointed at,
//! focused, or the way on.

use bevy::{
    feathers::focus::FocusIndicator,
    input_focus::{InputFocus, tab_navigation::TabIndex},
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

use crate::{CarbonText, CarbonTheme, dusk::heading};

/// `lead`: the way on, which keeps its colour.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct MenuItem {
    pub lead: bool,
}

/// The text of a [`MenuItem`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct MenuItemLabel;

/// Activates like any button. The caller adds what it does.
pub fn menu_item(label: &'static str, lead: bool) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: px(42),
            flex_shrink: 0.0,
            padding: UiRect::left(px(14)),
            align_items: AlignItems::Center,
            border: UiRect::left(px(3)),
        }
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        MenuItem { lead }
        BorderColor
        template(|_| Ok(BackgroundGradient::default()))
        Children [
            Text("")
            CarbonText(label)
            MenuItemLabel
            Pickable::IGNORE
            TextLayout { linebreak: LineBreak::NoWrap }
            @heading(23.0)
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

pub(crate) fn update_menu_items(
    theme: Res<CarbonTheme>,
    focus: Res<InputFocus>,
    mut items: Query<(
        Entity,
        &MenuItem,
        &Hovered,
        &Children,
        &mut BorderColor,
        &mut BackgroundGradient,
    )>,
    mut labels: Query<&mut TextColor, With<MenuItemLabel>>,
) {
    for (entity, item, hovered, children, mut border, mut background) in &mut items {
        let marked = hovered.get() || focus.get() == Some(entity);
        let line = if marked { theme.accent } else { Color::NONE };
        border.set_if_neq(BorderColor::all(line));
        let shade = theme.accent.with_alpha(if marked { 0.2 } else { 0.0 });
        background.set_if_neq(
            LinearGradient::to_right(vec![
                ColorStop::new(shade, percent(0)),
                ColorStop::new(shade.with_alpha(0.0), percent(100)),
            ])
            .into(),
        );
        let ink = if item.lead { theme.accent } else { theme.ink };
        for child in children {
            if let Ok(mut color) = labels.get_mut(*child) {
                color.set_if_neq(TextColor(ink));
            }
        }
    }
}
