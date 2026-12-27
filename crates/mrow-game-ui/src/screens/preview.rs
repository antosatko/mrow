//! BSN scene for the 3D picture of the car in menus (`ui/preview.rs`).

use bevy::{
    input_focus::tab_navigation::TabIndex, picking::cursor::EntityCursor, prelude::*,
    window::SystemCursorIcon,
};
use mrow_ui::{CarbonButtonTone, action_button};

use crate::preview::{TurnButton, drag_preview, turn_preview};
use mrow_gameplay::car::preview::{CarPreview, PREVIEW_SIZE};

/// The car, `width` wide, with an arrow in each lower corner to turn it.
pub(crate) fn car_preview(width: f32) -> impl Scene {
    let height = width * PREVIEW_SIZE.y as f32 / PREVIEW_SIZE.x as f32;
    bsn! {
        Node {
            width: px(width),
            height: px(height),
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexEnd,
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(ImageNode::new(ctx.resource::<CarPreview>().image())))
        EntityCursor::System(SystemCursorIcon::Grab)
        on(drag_preview)
        Children [
            @turn_button("preview.left", -1.0)
            --
            @turn_button("preview.right", 1.0)
        ]
    }
}

fn turn_button(label: &'static str, turn: f32) -> impl Scene {
    bsn! {
        @action_button(label, CarbonButtonTone::Ghost)
        Node { width: px(30), min_width: px(30), margin: UiRect::all(px(6)) }
        // After the choices in tab order, so that focus starts on them.
        TabIndex(1)
        TurnButton(turn)
        on(turn_preview)
    }
}
