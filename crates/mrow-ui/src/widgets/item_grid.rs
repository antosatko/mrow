//! Responsive item grids (`CarbonItemGrid`): column fitting, grid cells, and
//! grid tiles.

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
    prelude::*,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

use super::*;
use crate::{
    CarbonButtonTone, CarbonDragItem, CarbonHighlight, CarbonReference, CarbonReferenceTrigger,
    CarbonSelection, CarbonStatus, CarbonTheme,
    reference::{ReferenceLink, reference_click},
    theme::{CarbonButtonStyle, CarbonTab},
};

pub(super) const ITEM_GRID_GAP: f32 = 4.0;
/// `item_grid`'s padding and border on each side.
const ITEM_GRID_INSET: f32 = ITEM_GRID_GAP + 2.0;

/// Smallest side of an `item_grid` cell. A narrower grid fits fewer cells per
/// row instead of shrinking them further, so artwork and names stay legible.
pub const ITEM_GRID_MIN_CELL: f32 = 52.0;

/// An `item_grid`'s columns: at most `max_columns`, fewer when cells would
/// get smaller than `ITEM_GRID_MIN_CELL` (`fit_item_grid_columns`). `columns`
/// is the current count, for code that fills whole rows.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarbonItemGrid {
    pub max_columns: u16,
    pub columns: u16,
}

impl Default for CarbonItemGrid {
    fn default() -> Self {
        Self {
            max_columns: 1,
            columns: 1,
        }
    }
}

/// Columns of `min_cell`-wide cells with `gap` between them that fit in
/// `width`, between 1 and `max_columns`.
pub fn fitting_columns(width: f32, min_cell: f32, gap: f32, max_columns: u16) -> u16 {
    let fit = ((width + gap) / (min_cell + gap)).floor();
    if fit.is_finite() {
        (fit as u16).clamp(1, max_columns.max(1))
    } else {
        max_columns.max(1)
    }
}

fn grid_columns(columns: u16) -> Vec<RepeatedGridTrack> {
    vec![RepeatedGridTrack::minmax(
        columns,
        MinTrackSizingFunction::Px(0.0),
        MaxTrackSizingFunction::Fraction(1.0),
    )]
}

/// Fits each `item_grid` to its width (from the last layout), so cells
/// shrink with the grid only down to `ITEM_GRID_MIN_CELL` and then rows hold
/// fewer cells. Runs before layout, so a change is laid out the same frame.
pub(crate) fn fit_item_grid_columns(
    mut grids: Query<(&mut CarbonItemGrid, &mut Node, &ComputedNode)>,
) {
    for (mut grid, mut node, computed) in &mut grids {
        let width = computed.size().x * computed.inverse_scale_factor() - 2.0 * ITEM_GRID_INSET;
        if width <= 0.0 {
            continue;
        }
        let columns = fitting_columns(width, ITEM_GRID_MIN_CELL, ITEM_GRID_GAP, grid.max_columns);
        if grid.columns != columns {
            grid.columns = columns;
            node.grid_template_columns = grid_columns(columns);
        }
    }
}

/// A visible grid of square item cells on a recessed surface, like a bag's
/// slots: up to `columns` cells per row, sized to share the grid's width.
/// When the grid is too narrow for that many cells of `ITEM_GRID_MIN_CELL`,
/// rows hold fewer (`CarbonItemGrid`). Its transparent border shows when the
/// grid is a `CarbonDropTarget` with an item over it.
pub fn item_grid(columns: u16, cells: impl SceneList) -> impl Scene {
    bsn! {
        CarbonItemGrid { max_columns: columns, columns }
        Node {
            width: percent(100),
            min_width: px(0),
            min_height: px(40),
            padding: UiRect::all(px(ITEM_GRID_GAP)),
            border: UiRect::all(px(2)),
            display: Display::Grid,
            grid_template_columns: {grid_columns(columns)},

            align_content: AlignContent::Start,
            column_gap: px(ITEM_GRID_GAP),
            row_gap: px(ITEM_GRID_GAP),
            border_radius: BorderRadius::all(px(6)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
        Children [
            {cells}
        ]
    }
}

/// One square cell of an `item_grid`, as wide as its column, outlined so
/// empty cells still read as slots. `tile` is drawn inside it (an
/// `item_grid_tile`, or nothing).
pub fn item_grid_cell(tile: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            aspect_ratio: {Some(1.0)},
            align_self: AlignSelf::Start,
            position_type: PositionType::Relative,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
        Children [
            {tile}
        ]
    }
}

/// An item filling its cell or gear slot: artwork with a strip along the
/// bottom holding its name and, at the right, its amount (as the shop shows
/// stock). It can be dragged onto a `CarbonDropTarget`, and is focusable so
/// the keyboard can pick it up. `art` patches the image node (add a marker;
/// projection sets its `ImageNode`); `label` and `amount` provide the name
/// and amount `Text`s.
pub fn item_grid_tile(art: impl Scene, label: impl Scene, amount: impl Scene) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_raised)))
        CarbonDragItem
        TabIndex(0)
        FocusIndicator
        Children [
            Node {
                width: percent(100),
                height: percent(100),
            }
            ImageNode
            Pickable::IGNORE
            @{art}
            --
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(0),
                padding: UiRect::axes(px(4), px(2)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(3),
            }
            Pickable::IGNORE
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep.with_alpha(0.8))))
            Children [
                @{label}
                Node { min_width: px(0), flex_shrink: 1.0, overflow: Overflow::clip() }
                Pickable::IGNORE
                TextFont { font_size: px(9) }
                TextLayout { linebreak: LineBreak::NoWrap }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                --
                @{amount}
                Node { flex_shrink: 0.0 }
                Pickable::IGNORE
                TextFont { font_size: px(9) }
                TextLayout { linebreak: LineBreak::NoWrap }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
            ]
        ]
    }
}
