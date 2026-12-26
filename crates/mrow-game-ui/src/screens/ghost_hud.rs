//! BSN scenes for the ghost in the swamp: the dark edges and the word while
//! the car is hooked, and the box with what the ghost says and the keys that
//! answer it.

use bevy::prelude::*;
use mrow_ui::{CarbonText, CarbonTextTone, CarbonTheme, rich_label};

use crate::{
    ghost_hud::{GhostPart, edges},
    hud_look::{fade_sides, hud_text},
};

/// The word and the ghost's own light on it.
const COLD: Color = Color::srgb(0.62, 0.88, 1.0);

pub(super) fn ghost_hud() -> impl SceneList {
    bsn_list! {
        @hooked()
        --
        @speech()
    }
}

/// Under everything else the HUD shows.
fn hooked() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            display: Display::None,
        }
        GhostPart::Edges
        ZIndex(-1)
        Pickable::IGNORE
        template(|_| Ok(edges(0.0)))
        Children [
            Node {
                position_type: PositionType::Absolute,
                top: percent(27),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                display: Display::None,
            }
            GhostPart::HookedBox
            Children [
                Text("")
                CarbonText("ghost.hooked")
                GhostPart::Hooked
                TextFont { font_size: px(76) }
                TextColor(COLD)
                TextShadow
                --
                @rich_label("ghost.hooked_hint", 60, 16.0, CarbonTextTone::Ink)
            ]
        ]
    }
}

fn speech() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: percent(19),
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            Node {
                max_width: px(560),
                padding: UiRect::axes(px(24), px(14)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(10),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(10)),
                display: Display::None,
            }
            GhostPart::SpeechBox
            BorderColor::all(COLD.with_alpha(0.35))
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.86))))
            Children [
                Text("")
                GhostPart::Speech
                TextFont { font_size: px(21) }
                TextColor(COLD)
                TextLayout { justify: Justify::Center }
                --
                Node { column_gap: px(28), display: Display::None }
                GhostPart::ChoiceBox
                Children [
                    @rich_label("ghost.accept", 40, 16.0, CarbonTextTone::Ink)
                    --
                    @rich_label("ghost.decline", 40, 16.0, CarbonTextTone::Ink)
                ]
            ]
        ]
    }
}

/// How the errand stands, below the compass.
pub(super) fn errand_line() -> impl Scene {
    bsn! {
        Node { padding: UiRect::axes(px(40), px(5)), display: Display::None }
        Pickable::IGNORE
        GhostPart::ErrandBox
        template(|_| Ok(fade_sides()))
        Children [
            @hud_text(14.0, COLD)
            GhostPart::Errand
        ]
    }
}
