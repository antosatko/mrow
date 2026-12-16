//! BSN scene for the driving HUD: speedometer, odometer, scrap, and the
//! durability and weapon energy bars in the bottom right, the control hint in
//! the bottom left, the utility cards beside the speedometer, a place's prompt
//! above the car, and the crosshair in the centre with its hit marker and the gun's gauge.

use bevy::prelude::*;
use mrow_ui::{CarbonText, CarbonTheme};

use crate::{
    hud::{DurabilityFill, EnergyFill, OdometerText, SpeedText, SpeedUnitText},
    utility_hud::UtilityPart,
    weapon_hud::{GaugeFill, GaugeTrack, HitMarkerTick},
};
use mrow_core::state::AppState;

pub(crate) fn hud() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        Pickable::IGNORE
        DespawnOnExit::<AppState>(AppState::InGame)
        Children [
            Node {
                position_type: PositionType::Absolute,
                right: px(20),
                bottom: px(20),
                min_width: px(130),
                padding: UiRect::axes(px(16), px(10)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                border_radius: BorderRadius::all(px(10)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.82))))
            Children [
                Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Baseline, column_gap: px(6) }
                Children [
                    Text("0")
                    SpeedText
                    TextFont { font_size: px(44) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                    --
                    Text("")
                    SpeedUnitText
                    TextFont { font_size: px(15) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                ]
                --
                Text("")
                OdometerText
                TextFont { font_size: px(13) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                --
                Text("")
                UtilityPart::Scrap
                TextFont { font_size: px(15) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().warning)))
                --
                Node { width: percent(100), margin: UiRect::top(px(8)), flex_direction: FlexDirection::Column, row_gap: px(3) }
                Children [
                    Text("")
                    CarbonText("hud.durability")
                    TextFont { font_size: px(11) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                    --
                    Node {
                        width: percent(100),
                        height: px(6),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(px(3)),
                    }
                    template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
                    Children [
                        Node { width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(3)) }
                        BackgroundColor(Color::NONE)
                        DurabilityFill
                    ]
                    --
                    Text("")
                    CarbonText("hud.energy")
                    TextFont { font_size: px(11) }
                    Node { margin: UiRect::top(px(4)) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                    --
                    Node {
                        width: percent(100),
                        height: px(6),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(px(3)),
                    }
                    template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
                    Children [
                        Node { width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(3)) }
                        BackgroundColor(Color::NONE)
                        EnergyFill
                    ]
                ]
            ]
            --
            @crosshair()
            --
            @guide()
            --
            @place_prompt()
            --
            @utility_cards()
            --
            Node {
                position_type: PositionType::Absolute,
                left: px(20),
                bottom: px(20),
                padding: UiRect::axes(px(12), px(7)),
                border_radius: BorderRadius::all(px(8)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.7))))
            Children [
                Text("")
                CarbonText("hud.hint")
                TextFont { font_size: px(13) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            ]
        ]
    }
}

/// Where the arrows on the road lead, and the next weather under it.
fn guide() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(20),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
        }
        Pickable::IGNORE
        Children [
            @pill(UtilityPart::GuideBox, UtilityPart::Guide)
            --
            @pill(UtilityPart::WeatherBox, UtilityPart::Weather)
        ]
    }
}

fn pill(frame: UtilityPart, line: UtilityPart) -> impl Scene {
    bsn! {
        Node {
            padding: UiRect::axes(px(14), px(7)),
            border_radius: BorderRadius::all(px(8)),
            display: Display::None,
        }
        template(move |_| Ok(frame))
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.82))))
        Children [
            Text("")
            template(move |_| Ok(line))
            TextFont { font_size: px(14) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

/// What the interact key does at the place of interest the car is in.
fn place_prompt() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: percent(20),
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            Node {
                padding: UiRect::axes(px(18), px(10)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
            }
            UtilityPart::PromptBox
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.9))))
            Children [
                Text("")
                UtilityPart::Prompt
                TextFont { font_size: px(18) }
                template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            ]
        ]
    }
}

/// A card per fitted utility, left of the speedometer.
fn utility_cards() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right: px(190),
            bottom: px(20),
            column_gap: px(10),
            align_items: AlignItems::FlexEnd,
        }
        Pickable::IGNORE
        Children [
            @utility_card(0)
            --
            @utility_card(1)
        ]
    }
}

/// A slot's utility: its name, its key, and its charge.
fn utility_card(slot: usize) -> impl Scene {
    bsn! {
        Node {
            width: px(150),
            padding: UiRect::axes(px(12), px(8)),
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            border_radius: BorderRadius::all(px(8)),
            display: Display::None,
        }
        template(move |_| Ok(UtilityPart::Card(slot)))
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.82))))
        Children [
            Text("")
            template(move |_| Ok(UtilityPart::Name(slot)))
            TextFont { font_size: px(14) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            Text("")
            template(move |_| Ok(UtilityPart::Key(slot)))
            TextFont { font_size: px(11) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            --
            Node {
                width: percent(100),
                height: px(5),
                margin: UiRect::top(px(3)),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(2)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
            Children [
                Node { width: percent(0), height: percent(100), border_radius: BorderRadius::all(px(2)) }
                BackgroundColor(Color::NONE)
                template(move |_| Ok(UtilityPart::Charge(slot)))
            ]
        ]
    }
}

/// A small plus in the centre of the screen: four ticks around a dot, light
/// with a dark outline so it reads on sky and ground.
fn crosshair() -> impl Scene {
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
            Node { width: px(22), height: px(22) }
            Children [
                @tick(9.0, 0.0, 4.0, 7.0)
                --
                @tick(9.0, 15.0, 4.0, 7.0)
                --
                @tick(0.0, 9.0, 7.0, 4.0)
                --
                @tick(15.0, 9.0, 7.0, 4.0)
                --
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
                margin: UiRect::top(px(30)),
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
            width: px(64),
            height: px(5),
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(2)),
            display: Display::None,
        }
        GaugeTrack
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep.with_alpha(0.7))))
        Children [
            Node { width: percent(0), height: percent(100), border_radius: BorderRadius::all(px(2)) }
            BackgroundColor(Color::NONE)
            GaugeFill
        ]
    }
}
