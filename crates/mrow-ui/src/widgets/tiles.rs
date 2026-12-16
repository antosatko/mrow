//! Item art tiles, item tiles, badges, stat bars, resource cells, and tile
//! grids.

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

/// A square image-first inventory tile. No popup is opened by selecting it.
pub fn item_art_tile(
    asset_path: &'static str,
    label: &'static str,
    quantity: Option<&'static str>,
) -> impl Scene {
    let quantity = quantity.unwrap_or("");
    item_art_card(asset_path, label, bsn! { Text(quantity) })
}

/// The tile used by `item_art_tile`, with a caller-supplied caption line.
/// `caption` must provide the `Text`; it may add marker components so a
/// projection system can keep the caption current. Font and colour are set here.
pub fn item_art_card(
    asset_path: &'static str,
    label: &'static str,
    caption: impl Scene,
) -> impl Scene {
    bsn! {
        @tile_frame(false)
        Children [
            Node {
                width: percent(100),
                height: percent(100),
                min_width: px(0),
                min_height: px(0),
            }
            template(move |ctx| {
                Ok(ImageNode::new(ctx.resource::<AssetServer>().load(asset_path)))
            })
            --
            @tile_caption_strip(label, caption, false)
        ]
    }
}

/// An artwork tile whose content is filled by a projection system, for lists
/// such as carried items whose entries change at runtime. `art` patches the
/// image node (add a marker; the projection sets its `ImageNode`), `label`
/// must provide the name `Text`, and `caption` the caption line.
pub fn item_art_slot(art: impl Scene, label: impl Scene, caption: impl Scene) -> impl Scene {
    bsn! {
        @tile_frame(false)
        Children [
            Node {
                width: percent(100),
                height: percent(100),
                min_width: px(0),
                min_height: px(0),
            }
            ImageNode
            @{art}
            --
            @tile_caption_strip_with(label, caption, false)
        ]
    }
}

/// Small semantic label with a restrained tinted surface and no outline.
pub fn badge(label: &'static str, status: CarbonStatus) -> impl Scene {
    bsn! {
        Node {
            min_height: px(22),
            padding: UiRect::axes(px(8), px(3)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(5)),
        }
        template(move |ctx| {
            Ok(BackgroundColor(
                ctx.resource::<CarbonTheme>().status_background(status),
            ))
        })
        Children [
            Text(label)
            CarbonText(label)
            TextFont { font_size: px(10) }
            template(move |ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().status_color(status))))
        ]
    }
}

/// Label, current value, and semantic progress fill.
pub fn stat_bar(
    label: &'static str,
    value: &'static str,
    fraction: f32,
    status: CarbonStatus,
) -> impl Scene {
    let fraction = fraction.clamp(0.0, 1.0);
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
        }
        Children [
            Node {
                width: percent(100),
                min_width: px(0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(7),
            }
            Children [
                Text(label)
                CarbonText(label)
                Node { min_width: px(0), flex_shrink: 1.0 }
                TextFont { font_size: px(12) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                --
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                }
                --
                Text(value)
                CarbonText(value)
                TextFont { font_size: px(12) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            ]
            --
            Node {
                width: percent(100),
                height: px(6),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(3)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
            Children [
                Node {
                    width: percent(fraction * 100.0),
                    height: percent(100),
                    border_radius: BorderRadius::all(px(3)),
                }
                template(move |ctx| {
                    Ok(BackgroundColor(
                        ctx.resource::<CarbonTheme>().status_color(status),
                    ))
                })
            ]
        ]
    }
}

/// Square, selectable item control for goods without artwork: the icon is a
/// watermark behind the name and quantity. Pass "" when the item is not stacked.
pub fn item_tile(
    icon: CarbonIcon,
    label: &'static str,
    quantity: &'static str,
    selected: bool,
) -> impl Scene {
    item_tile_scene(icon, label, quantity, selected)
}

/// Optional-quantity variant for items that may not be stackable.
pub fn item_tile_optional(
    icon: CarbonIcon,
    label: &'static str,
    quantity: Option<&'static str>,
    selected: bool,
) -> impl Scene {
    item_tile_scene(icon, label, quantity.unwrap_or(""), selected)
}

fn item_tile_scene(
    icon: CarbonIcon,
    label: &'static str,
    quantity: &'static str,
    selected: bool,
) -> impl Scene {
    bsn! {
        @icon_tile(icon, label, bsn! { Text(quantity) }, selected)
        Button
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        Hovered(false)
        CarbonButtonStyle { tone: CarbonButtonTone::Secondary, selected }
        CarbonSelection { selected }
    }
}

/// Non-interactive icon tile with a caller-supplied caption line; the icon
/// counterpart of `item_art_card`. `caption` must provide the `Text` and may add
/// marker components for projection.
pub fn item_icon_card(icon: CarbonIcon, label: &'static str, caption: impl Scene) -> impl Scene {
    icon_tile(icon, label, caption, false)
}

fn icon_tile(
    icon: CarbonIcon,
    label: &'static str,
    caption: impl Scene,
    selected: bool,
) -> impl Scene {
    bsn! {
        @tile_frame(selected)
        Children [
            @watermark(icon, 84.0, selected)
            --
            @tile_caption_strip(label, caption, true)
        ]
    }
}

/// Square 112 px tile surface shared by art and icon tiles.
fn tile_frame(selected: bool) -> impl Scene {
    bsn! {
        Node {
            width: px(112),
            height: px(112),
            min_width: px(112),
            min_height: px(112),
            flex_basis: px(112),
            flex_shrink: 0.0,
            position_type: PositionType::Relative,
            overflow: Overflow::clip(),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(7)),
        }
        template(move |ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(BackgroundColor(if selected { theme.panel_raised } else { theme.panel_alt }))
        })
    }
}

/// Name and caption overlaid in one row along the bottom of a tile, name on
/// the left and caption on the right, so the strip covers as little of the
/// artwork as possible. Icon tiles use a translucent strip so the watermark
/// shows through behind the text.
/// `label` is a strings key, like every Carbon label.
fn tile_caption_strip(label: &'static str, caption: impl Scene, translucent: bool) -> impl Scene {
    tile_caption_strip_with(bsn! { Text(label) CarbonText(label) }, caption, translucent)
}

/// `tile_caption_strip` with a caller-supplied name scene that provides the `Text`.
fn tile_caption_strip_with(
    label: impl Scene,
    caption: impl Scene,
    translucent: bool,
) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(0),
            width: percent(100),
            min_width: px(0),
            padding: UiRect::axes(px(7), px(4)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: px(6),
        }
        // The pointer passes through to the tile, so hovering the name shows
        // the tile's card like the artwork does.
        Pickable::IGNORE
        template(move |ctx| {
            let surface = ctx.resource::<CarbonTheme>().surface_deep;
            Ok(BackgroundColor(if translucent { surface.with_alpha(0.72) } else { surface }))
        })
        Children [
            @{label}
            Node { min_width: px(0), flex_shrink: 1.0 }
            TextFont { font_size: px(11) }
            TextLayout { linebreak: LineBreak::NoWrap }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            @{caption}
            Node { flex_shrink: 0.0 }
            TextFont { font_size: px(10) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().quiet)))
        ]
    }
}

/// Icon and coloured name that head every resource cell.
fn resource_heading(
    icon: CarbonIcon,
    label: &'static str,
    highlight: CarbonHighlight,
) -> impl Scene {
    bsn! {
        Node {
            min_width: px(0),
            flex_shrink: 1.0,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            @carbon_icon(icon, 22.0, GlyphTone::Highlight(highlight))
            --
            Text(label)
            CarbonText(label)
            Node { min_width: px(0) }
            TextFont { font_size: px(13) }
            template(move |ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().highlight(highlight))))
        ]
    }
}

/// Surface shared by resource cells.
fn resource_cell_frame() -> impl Scene {
    bsn! {
        Node {
            min_width: px(0),
            padding: UiRect::axes(px(10), px(8)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
            border_radius: BorderRadius::all(px(6)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
    }
}

/// Compact cell for a stackable resource: tinted icon and coloured name, with
/// `value` (usually the amount) at the end of the line. Resources use these
/// cells in a `resource_grid` rather than tiles, so they read as counts and
/// stay visually distinct from individual items, which use artwork tiles.
/// `value` is a `Text` or `rich_text` line; a plain `Text` gets the cell's font.
pub fn resource_cell(
    icon: CarbonIcon,
    label: &'static str,
    highlight: CarbonHighlight,
    value: impl Scene,
) -> impl Scene {
    bsn! {
        @resource_cell_frame()
        Children [
            Node {
                width: percent(100),
                min_height: px(24),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
            }
            Children [
                @resource_heading(icon, label, highlight)
                --
                @{value}
                TextFont { font_size: px(14) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            ]
        ]
    }
}

/// Compact resource cell for trading, on one line: tinted icon, then the
/// coloured name above `caption` (a price line), then `actions` such as a Buy
/// button at the end.
/// `reference` explains the resource when its icon or name is hovered; the
/// actions do not open it, so hovering a trade button shows no card.
pub fn resource_trade_cell(
    icon: CarbonIcon,
    label: &'static str,
    highlight: CarbonHighlight,
    reference: Option<CarbonReference>,
    caption: impl Scene,
    actions: impl SceneList,
) -> impl Scene {
    bsn! {
        Node {
            min_width: px(0),
            padding: UiRect::new(px(8), px(5), px(5), px(5)),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(7),
            border_radius: BorderRadius::all(px(6)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Node {
                flex_grow: 1.0,
                min_width: px(0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(7),
            }
            CarbonReferenceTrigger(reference)
            Children [
                @carbon_icon(icon, 20.0, GlyphTone::Highlight(highlight))
                --
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(1),
                }
                Children [
                    Text(label)
                    CarbonText(label)
                    TextFont { font_size: px(12) }
                    template(move |ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().highlight(highlight))))
                    --
                    @{caption}
                    TextFont { font_size: px(11) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                ]
            ]
            --
            {actions}
        ]
    }
}

/// Grid of resource cells with `columns` equal columns. Rows are added as the
/// number of resources grows.
pub fn resource_grid(columns: u16, cells: impl SceneList) -> impl Scene {
    let template_columns: Vec<RepeatedGridTrack> = RepeatedGridTrack::flex(columns, 1.0);
    bsn! {
        Node {
            display: Display::Grid,
            width: percent(100),
            min_width: px(0),
            grid_template_columns: template_columns,
            column_gap: px(6),
            row_gap: px(6),
        }
        Children [
            {cells}
        ]
    }
}

/// A tile with its actions stacked underneath, e.g. Buy or Sell buttons.
pub fn tile_with_actions(tile: impl Scene, actions: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: px(112),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: px(6),
        }
        Children [
            @{tile}
            --
            {actions}
        ]
    }
}

/// Wrapping grid for item tiles.
pub fn tile_grid(tiles: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_width: px(0),
            min_height: px(112),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::Start,
            align_items: AlignItems::Start,
            column_gap: px(8),
            row_gap: px(8),
        }
        Children [
            {tiles}
        ]
    }
}
