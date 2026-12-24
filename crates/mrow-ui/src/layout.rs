//! The Carbon window: the one shell every menu, dialog, and screen uses, so
//! all windows share the backdrop, frame, title bar, help card, Close control,
//! and dragging by default.
//!
//! `window(z, spec, contents)` returns the window root. Closing is reported,
//! not performed: the Close button triggers `WindowCloseRequested` on the root,
//! and the owner observes it to update its own navigation. Callers attach
//! their root markers, lifetime components, and initial `Visibility` to the
//! returned scene.

use crate::strings::CarbonText;
use bevy::{
    feathers::controls::{FeathersScrollbar, ScrollbarGutter},
    input::mouse::MouseScrollPixelsPerLine,
    input_focus::tab_navigation::{TabGroup, TabIndex},
    picking::events::PointerScroll,
    prelude::*,
    ui::RelativeCursorPosition,
    ui_widgets::{Activate, ControlOrientation, ScrollArea},
};

use crate::{
    CarbonButtonTone, CarbonTheme, action_button,
    drag::{CarbonDragHandle, CarbonDraggable},
    help_affordance, key_hint,
};

/// Window footprint. Wide windows hold a canvas (the vehicle designer);
/// Large windows fill most of the screen (inventory, shop);
/// Medium suits forms (settings); Compact suits short menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowSize {
    Wide,
    #[default]
    Large,
    /// As wide as `Large`, and as tall as its contents.
    Fitted,
    Medium,
    Compact,
}

/// Title-bar content for a `window`.
#[derive(Clone, Copy, Debug)]
pub struct WindowSpec {
    pub title: &'static str,
    pub size: WindowSize,
    /// Title and body of the "?" help card. Omit when the window's purpose is
    /// obvious from its content.
    pub help: Option<(&'static str, &'static str)>,
    /// Whether the title bar shows a Close button.
    pub closable: bool,
}

impl WindowSpec {
    /// A window with only a title. Use the builder methods to add the rest.
    pub const fn new(title: &'static str, size: WindowSize) -> Self {
        Self {
            title,
            size,
            help: None,
            closable: false,
        }
    }

    pub const fn with_help(mut self, title: &'static str, description: &'static str) -> Self {
        self.help = Some((title, description));
        self
    }

    /// Adds a Close button to the title bar.
    pub const fn closable(mut self) -> Self {
        self.closable = true;
        self
    }
}

/// Marks a window root created by `window`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct CarbonWindow;

/// Triggered on a `CarbonWindow` root when its Close button is activated.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct WindowCloseRequested {
    pub entity: Entity,
}

/// Full-screen backdrop that centres its content and exposes a cursor hit
/// region so gameplay can ignore pointer input over it. On a `window`, only
/// the topmost open window's backdrop is dimmed (`dim_behind_topmost_window`),
/// so stacked windows do not darken the screen further.
pub fn overlay_backdrop(z_index: i32) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: px(0),
            width: percent(100),
            height: percent(100),
            min_width: px(0),
            min_height: px(0),
            padding: UiRect::all(px(20)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().overlay)))
        GlobalZIndex(z_index)
        RelativeCursorPosition
    }
}

/// Dims the screen once, behind the topmost open window: that window's
/// backdrop gets the overlay colour and every other window's backdrop is
/// clear, still blocking the pointer. The topmost window is the visible one
/// with the highest `GlobalZIndex`, as for keyboard focus.
pub(crate) fn dim_behind_topmost_window(
    theme: Res<CarbonTheme>,
    mut windows: Query<
        (
            Entity,
            &InheritedVisibility,
            Option<&GlobalZIndex>,
            &mut BackgroundColor,
        ),
        With<CarbonWindow>,
    >,
) {
    let topmost = windows
        .iter()
        .filter(|(_, visibility, _, _)| visibility.get())
        .max_by_key(|(_, _, z, _)| z.map_or(0, |z| z.0))
        .map(|(entity, _, _, _)| entity);
    for (entity, _, _, mut background) in &mut windows {
        let color = if Some(entity) == topmost {
            theme.overlay
        } else {
            Color::NONE
        };
        if background.0 != color {
            background.0 = color;
        }
    }
}

/// The Carbon window. Its title bar holds the title and, at the top right, the

/// "?" help and Close button; dragging the title bar moves the
/// window. `contents` are stacked in a scrolling column below it.
pub fn window(z_index: i32, spec: WindowSpec, contents: impl SceneList) -> impl Scene {
    let (width, height, max_width, max_height) = match spec.size {
        WindowSize::Wide => (percent(100), percent(100), px(1480), px(900)),
        WindowSize::Large => (percent(100), percent(100), px(1160), px(780)),
        WindowSize::Fitted => (percent(100), Val::Auto, px(1160), percent(100)),
        WindowSize::Medium => (px(680), Val::Auto, percent(100), percent(100)),
        WindowSize::Compact => (px(380), Val::Auto, percent(100), percent(100)),
    };
    bsn! {
        @overlay_backdrop(z_index)
        CarbonWindow
        // Tab and the arrow keys stay inside the window.
        TabGroup { order: 0, modal: true }
        Children [
            Node {
                width,
                height,
                max_width,
                max_height,
                min_width: px(0),
                min_height: px(0),
                overflow: Overflow::clip(),
                padding: UiRect::all(px(14)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: px(14),
                border_radius: BorderRadius::all(px(9)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel)))
            CarbonDraggable
            Children [
                @window_title_bar(spec)
                --
                Node {
                    width: percent(100),
                    flex_grow: 1.0,
                    min_width: px(0),
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: px(12),
                }
                // Mouse wheel and trackpad scrolling.
                ScrollArea
                Children [
                    {contents}
                ]
            ]
        ]
    }
}

/// Title row and drag handle of `window`.
fn window_title_bar(spec: WindowSpec) -> impl Scene {
    let title = spec.title;
    let help = spec
        .help
        .map(|(title, description)| vec![help_affordance(title, description)]);
    let close = spec.closable.then(|| vec![close_button()]);
    bsn! {
        Node {
            width: percent(100),
            min_height: px(36),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(10),
            row_gap: px(6),
        }
        CarbonDragHandle
        Children [
            Text(title)
            CarbonText(title)
            // Titles are one line. A wrapping title is measured as one word per
            // line and reserves that height even when it fits.
            TextLayout { linebreak: LineBreak::NoWrap }
            TextFont { font_size: px(24) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            Node {
                flex_grow: 1.0,
                min_width: px(0),
            }
            --
            {help}
            --
            {close}
        ]
    }
}

fn close_button() -> impl Scene {
    bsn! {
        @action_button("carbon.close", CarbonButtonTone::Secondary)
        // After the window's content in tab order, so focus starts there.
        TabIndex(1)
        on(|activate: On<Activate>,
            mut commands: Commands,
            parents: Query<&ChildOf>,
            windows: Query<(), With<CarbonWindow>>| {
            let mut current = activate.entity;
            while !windows.contains(current) {
                let Ok(parent) = parents.get(current) else {
                    return;
                };
                current = parent.parent();
            }
            commands.trigger(WindowCloseRequested { entity: current });
        })
    }
}

/// Simple vertical group of related controls inside a window, such as a
/// settings section or a list of menu actions.
pub fn window_section(contents: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(10),
        }
        Children [
            {contents}
        ]
    }
}

/// Row of actions aligned to the end of a window, such as Reset and Generate.
pub fn window_actions(actions: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::FlexEnd,
            align_items: AlignItems::Center,
            column_gap: px(8),
            row_gap: px(8),
        }
        Children [
            {actions}
        ]
    }
}

/// Highlighted summary strip shown directly below a window's header.
pub fn window_summary(contents: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            {contents}
        ]
    }
}

/// Scrollable window body with a narrow sidebar and a flexible main column.
/// The columns wrap into a single stack on narrow windows.
pub fn window_columns(sidebar: impl SceneList, main: impl SceneList) -> impl Scene {
    window_columns_with(SIDEBAR_WIDTH, sidebar, main)
}

/// Default width of the `window_columns` sidebar.
const SIDEBAR_WIDTH: f32 = 260.0;

/// `window_columns` with a sidebar `sidebar_width` wide, for content that
/// needs more room, such as the inventory's paper doll.
pub fn window_columns_with(
    sidebar_width: f32,
    sidebar: impl SceneList,
    main: impl SceneList,
) -> impl Scene {
    bsn! {
        @window_body()
        Children [
            Node {
                width: px(sidebar_width),
                flex_basis: px(sidebar_width - 20.0),
                min_width: px(190),
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            Children [
                {sidebar}
            ]
            --
            @main_column()
            Children [
                {main}
            ]
        ]
    }
}

/// Window body with a fixed sidebar beside a main column that scrolls on its
/// own, with a slim scrollbar along its right edge while its contents do not
/// fit. Use it when the main column can grow without bound (the inventory's
/// bag) and the sidebar should stay in place. The columns fill the window's
/// height and do not wrap; the sidebar scrolls too if it ever overflows.
pub fn window_columns_scrolling(
    sidebar_width: f32,
    sidebar: impl SceneList,
    main: impl SceneList,
) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_grow: 1.0,
            min_width: px(0),
            min_height: px(0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Stretch,
            column_gap: px(14),
        }
        Children [
            Node {
                width: px(sidebar_width),
                flex_shrink: 0.0,
                min_height: px(0),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            ScrollArea
            Children [
                {sidebar}
            ]
            --
            // The main column: a frame holding the scrolled contents and the
            // scrollbar beside them.
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(240),
                min_height: px(0),
                flex_direction: FlexDirection::Column,
                padding: UiRect {
                    right: px(SCROLLBAR_GUTTER)
                },
            }
            // Room for the scrollbar, reclaimed while the contents fit.
            ScrollbarGutter(px(SCROLLBAR_GUTTER))
            Children [
                #scrolled
                Node {
                    width: percent(100),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(12),
                }
                ScrollArea
                Children [
                    {main}
                ]
                --
                @FeathersScrollbar {
                    @target: #scrolled,
                    @orientation: {ControlOrientation::Vertical}
                }
                Node {
                    position_type: PositionType::Absolute,
                    right: px(2),
                    top: px(0),
                    bottom: px(0),
                    width: px(6),
                }
            ]
        ]
    }
}

/// Width kept for `window_columns_scrolling`'s scrollbar.
const SCROLLBAR_GUTTER: f32 = 12.0;

/// Scrollable window body with two equal columns side by side, such as two
/// related grids. They wrap into a single stack on narrow windows.
pub fn window_split(left: impl SceneList, right: impl SceneList) -> impl Scene {
    bsn! {
        @window_body()
        Children [
            @main_column()
            Children [
                {left}
            ]
            --
            @main_column()
            Children [
                {right}
            ]
        ]
    }
}

/// Scrollable single-column window body.
pub fn window_single_column(main: impl SceneList) -> impl Scene {
    bsn! {
        @window_body()
        Children [
            @main_column()
            Children [
                {main}
            ]
        ]
    }
}

fn window_body() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_grow: 1.0,
            min_width: px(0),
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Start,
            column_gap: px(14),
            row_gap: px(14),
        }
        ScrollArea
    }
}

fn main_column() -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(360),
            min_width: px(240),
            flex_shrink: 1.0,
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
        }
    }
}

/// Lets a plain wheel scroll what only scrolls sideways. `ScrollArea` itself
/// answers a sideways wheel there.
pub(crate) fn scroll_sideways(
    scroll: On<PointerScroll>,
    mut areas: Query<(&Node, &ComputedNode, &mut ScrollPosition), With<ScrollArea>>,
    pixels_per_line: Res<MouseScrollPixelsPerLine>,
) {
    let Ok((node, computed, mut position)) = areas.get_mut(scroll.entity) else {
        return;
    };
    let delta = scroll.to_pixels(&pixels_per_line);
    if node.overflow.x != OverflowAxis::Scroll
        || node.overflow.y == OverflowAxis::Scroll
        || delta.x != 0.0
    {
        return;
    }
    let hidden = (computed.content_size().x - computed.size().x) * computed.inverse_scale_factor();
    position.x = (position.x - delta.y).clamp(0.0, hidden.max(0.0));
}
