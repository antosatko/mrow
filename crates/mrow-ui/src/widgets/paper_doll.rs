//! Equipment and gear slots and the paper doll layout.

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

/// Empty equipment slot identified only by its icon.
pub fn equipment_slot(icon: CarbonIcon) -> impl Scene {
    bsn! {
        Node {
            width: px(58),
            height: px(58),
            flex_shrink: 0.0,
            position_type: PositionType::Relative,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            @watermark(icon, 34.0, false)
        ]
    }
}

/// A labelled square gear slot. The icon is drawn as a watermark behind the
/// label so the slot reads as its body part at a glance.
pub fn gear_slot(label: &'static str, icon: CarbonIcon) -> impl Scene {
    bsn! {
        Node {
            width: px(62),
            height: px(62),
            min_width: px(62),
            min_height: px(62),
            flex_shrink: 0.0,
            position_type: PositionType::Relative,
            overflow: Overflow::clip(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            @watermark(icon, 46.0, false)
            --
            Text(label)
            CarbonText(label)
            TextFont { font_size: px(10) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

/// Side of a `paper_doll_slot`. Slots are square like item tiles, so an
/// equipped item's artwork fits them the same way.
pub const PAPER_DOLL_SLOT_SIZE: f32 = 50.0;

/// Equipment on a character: a `canvas`-sized area with `image_path` (a
/// full-body portrait) drawn in its `portrait` rectangle, and `slots` from
/// `paper_doll_slot` placed in canvas coordinates. Make the canvas larger
/// than the portrait to place slots beside the figure rather than over it.
/// The doll is centred in its parent.
pub fn paper_doll(
    image_path: &'static str,
    canvas: Vec2,
    portrait: Rect,
    slots: impl SceneList,
) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
        }
        Children [
            Node {
                width: px(canvas.x),
                height: px(canvas.y),
                flex_shrink: 0.0,
                position_type: PositionType::Relative,
            }
            Children [
                Node {
                    position_type: PositionType::Absolute,
                    left: px(portrait.min.x),
                    top: px(portrait.min.y),
                    width: px(portrait.width()),
                    height: px(portrait.height()),
                }
                template(move |ctx| {
                    let image = ctx.resource::<AssetServer>().load(image_path);
                    Ok(ImageNode::new(image).with_mode(NodeImageMode::Stretch))
                })
                --
                {slots}
            ]
        ]
    }
}

/// Strings key of the description on an equipment slot's reference card.
pub const GEAR_SLOT_TIP: &str = "carbon.gear_slot";

/// A square, slightly transparent equipment slot centred on `center` (in the
/// `paper_doll`'s canvas coordinates), so anything behind it stays visible. It
/// matches the item tiles' surface and corner radius and shows the slot's
/// icon; `label` (a strings key) names the slot in a reference card shown on
/// hover or focus, as a label would not fit the slot without abbreviating.
pub fn paper_doll_slot(label: &'static str, icon: CarbonIcon, center: Vec2) -> impl Scene {
    paper_doll_slot_with(label, icon, center, PAPER_DOLL_SLOT_SIZE, bsn_list! {})
}

/// A `paper_doll_slot` of side `size` that can show an equipped item: `item`
/// is drawn over the icon and label, typically an `item_grid_tile` that
/// projection hides while the slot is empty. Smaller slots suit a wide
/// character whose body parts sit close together.
pub fn paper_doll_slot_with(
    label: &'static str,
    icon: CarbonIcon,
    center: Vec2,
    size: f32,
    item: impl SceneList,
) -> impl Scene {
    let corner = center - Vec2::splat(size * 0.5);
    let icon_size = (size * 0.56).round();
    let reference = Some(CarbonReference::tip(label, GEAR_SLOT_TIP));
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(corner.x),
            top: px(corner.y),
            width: px(size),
            height: px(size),
            overflow: Overflow::clip(),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(1),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt.with_alpha(0.78))))
        CarbonReferenceTrigger(reference)
        Children [
            @carbon_icon(icon, icon_size, GlyphTone::Watermark(false))
            --
            {item}
        ]
    }
}
