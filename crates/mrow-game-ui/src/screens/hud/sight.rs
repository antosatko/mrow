//! BSN scenes for the middle of the screen: the crosshair with its hit marker
//! and the gun's gauge, and the sight of a harpoon gun.

use bevy::prelude::*;

use crate::{
    hud_look::{INK, TRACK},
    utility_hud::UtilityPart,
    weapon_hud::{CrosshairFrame, GaugeFill, GaugeTrack, HitMarkerTick, WIDE},
};

/// The sight of a manned harpoon gun: a dot between two short bars.
pub(super) fn harpoon() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            display: Display::None,
        }
        UtilityPart::Sight
        Pickable::IGNORE
        Children [
            Node { width: px(34), height: px(4) }
            Children [
                @tick(0.0, 0.0, 9.0, 4.0)
                --
                @tick(15.0, 0.0, 4.0, 4.0)
                --
                @tick(25.0, 0.0, 9.0, 4.0)
            ]
        ]
    }
}

/// A small plus in the centre of the screen: four ticks around a dot, light
/// with a dark outline so it reads on sky and ground.
pub(super) fn crosshair() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Pickable::IGNORE
        Children [
            // Its ticks stand wide, and close in while the player aims.
            Node {
                position_type: PositionType::Absolute,
                width: px(WIDE),
                height: px(WIDE),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
            }
            CrosshairFrame
            Children [
                Node {
                    position_type: PositionType::Absolute,
                    width: px(4),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                }
                Children [ @arm(4.0, 7.0) -- @arm(4.0, 7.0) ]
                --
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: px(4),
                    justify_content: JustifyContent::SpaceBetween,
                }
                Children [ @arm(7.0, 4.0) -- @arm(7.0, 4.0) ]
            ]
            --
            Node { width: px(22), height: px(22) }
            Children [
                @tick(9.0, 9.0, 4.0, 4.0)
                --
                @hit_tick(-9.0, -9.0)
                --
                @hit_tick(25.0, -9.0)
                --
                @hit_tick(-9.0, 25.0)
                --
                @hit_tick(25.0, 25.0)
            ]
            --
            // The gun's gauge, below the crosshair.
            Node {
                position_type: PositionType::Absolute,
                top: percent(50),
                left: px(0),
                right: px(0),
                margin: UiRect::top(px(23)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
            }
            Children [
                @gauge()
            ]
        ]
    }
}

fn arm(width: f32, height: f32) -> impl Scene {
    bsn! {
        Node {
            width: px(width),
            height: px(height),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(1)),
        }
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.9))
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.55))
    }
}

fn tick(left: f32, top: f32, width: f32, height: f32) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(top),
            width: px(width),
            height: px(height),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(1)),
        }
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.9))
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.55))
    }
}

/// A corner of the hit marker, invisible until a shot hits something.
fn hit_tick(left: f32, top: f32) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(left),
            top: px(top),
            width: px(6),
            height: px(6),
            border_radius: BorderRadius::all(px(1)),
        }
        BackgroundColor(Color::NONE)
        HitMarkerTick
    }
}

/// A slim bar for the gun's heat, charge, shells or reload.
fn gauge() -> impl Scene {
    bsn! {
        Node {
            width: px(50),
            height: px(4),
            display: Display::None,
        }
        GaugeTrack
        BackgroundColor(TRACK)
        Children [
            Node { width: percent(0), height: percent(100) }
            BackgroundColor(INK)
            GaugeFill
        ]
    }
}
