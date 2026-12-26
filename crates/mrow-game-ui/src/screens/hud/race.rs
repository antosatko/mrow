//! BSN scenes a race adds to the HUD: how it stands with the arrow that shows
//! the way, the countdown, and the map.

use bevy::prelude::*;

use crate::{
    hud_look::{INK, fade_sides, hud_text},
    minimap::MinimapFace,
    race_hud::RacePart,
    way_arrow::WayArrowFace,
};

/// How the race stands: the next gate, the place, and the clock, with the
/// arrow that shows the way.
pub(super) fn status() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(10),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
        }
        Pickable::IGNORE
        Children [
            Node {
                padding: UiRect::axes(px(44), px(4)),
                column_gap: px(26),
                align_items: AlignItems::Baseline,
            }
            template(|_| Ok(fade_sides()))
            Children [
                @race_text(RacePart::Gate, 17.0)
                --
                @race_text(RacePart::Left, 28.0)
                --
                @race_text(RacePart::Clock, 17.0)
                --
                @race_text(RacePart::Place, 17.0)
            ]
            --
            @race_text(RacePart::Bearing, 14.0)
            Node {
                padding: UiRect::axes(px(30), px(3)),
            }
            template(|_| Ok(fade_sides()))
            --
            Node { width: px(150), height: px(150) }
            WayArrowFace
        ]
    }
}

/// The land around the car.
pub(super) fn minimap() -> impl Scene {
    bsn! {
        Node { width: px(210), height: px(210), margin: UiRect::left(px(16)) }
        Pickable::IGNORE
        MinimapFace
    }
}

/// The countdown, in large figures over the road ahead.
pub(super) fn call() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: percent(27),
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            @race_text(RacePart::Call, 92.0)
        ]
    }
}

fn race_text(part: RacePart, size: f32) -> impl Scene {
    bsn! {
        @hud_text(size, INK)
        template(move |_| Ok(part))
    }
}
