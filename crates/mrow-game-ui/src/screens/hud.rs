//! BSN scene for the driving HUD, with the parts the game mode uses: speedometer, odometer, scrap, and the
//! durability and weapon energy bars in the bottom right, the control hint in
//! the bottom left with a race's minimap above it, the utility cards beside the speedometer, a place's prompt
//! above the car, and the crosshair in the centre with its hit marker and the gun's gauge, and how a
//! race stands at the top.

use bevy::prelude::*;
use mrow_ui::{CarbonText, CarbonTextTone, CarbonTheme, rich_label};

use crate::{
    boss_hud::{BossBar, BossFill, BossName},
    components::HudRoot,
    hud::{DurabilityFill, EnergyFill, OdometerText, SpeedText, SpeedUnitText},
    minimap::MinimapFace,
    race_hud::RacePart,
    utility_hud::UtilityPart,
    way_arrow::WayArrowFace,
    weapon_hud::{CrosshairFrame, GaugeFill, GaugeTrack, HitMarkerTick, WIDE},
};
use mrow_core::state::AppState;
use mrow_gameplay::GameMode;

use super::{
    ghost_hud::{errand_pill, ghost_hud},
    window::when,
};

/// The parts `mode` has use for.
pub(crate) fn hud(mode: GameMode) -> impl Scene {
    let hint = match mode {
        GameMode::Adventure => "hud.hint.adventure",
        GameMode::Race => "hud.hint.race",
        GameMode::Zen => "hud.hint.zen",
    };
    let bars = when(mode.has_weapons(), bsn_list! { @bars() });
    let crosshair = when(mode.has_weapons(), bsn_list! { @crosshair() });
    let boss = when(mode.has_enemies(), bsn_list! { @boss_bar() });
    let ghost = when(mode.has_enemies(), ghost_hud());
    let guide = when(
        !mode.is_race(),
        bsn_list! { @guide() -- @place_prompt() -- @harpoon_sight() },
    );
    let race = when(
        mode.is_race(),
        bsn_list! { @race_status() -- @race_call() -- @minimap() },
    );
    bsn! {
        HudRoot
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        Visibility::Inherited
        Pickable::IGNORE
        DespawnOnExit::<AppState>(AppState::InGame)
        Children [
            {ghost}
            --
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
                {bars}
            ]
            --
            {crosshair}
            --
            {boss}
            --
            {guide}
            --
            {race}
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
                @rich_label(hint, 48, 13.0, CarbonTextTone::Quiet)
            ]
        ]
    }
}

/// Who the big fight is with, and what is left of them, at the top.
fn boss_bar() -> impl Scene {
    bsn! {
        BossBar
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(22),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
            display: Display::None,
        }
        Pickable::IGNORE
        Children [
            Text("")
            BossName
            TextFont { font_size: px(18) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            Node {
                width: px(440),
                max_width: percent(70),
                height: px(9),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(4)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
            Children [
                Node { width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(4)) }
                BackgroundColor(Color::NONE)
                BossFill
            ]
        ]
    }
}

/// Durability and reactor energy.
fn bars() -> impl Scene {
    bsn! {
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
    }
}

/// How the race stands: the next gate, the place, and the clock, with the
/// arrow that shows the way.
fn race_status() -> impl Scene {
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
            Node {
                padding: UiRect::axes(px(20), px(8)),
                column_gap: px(26),
                align_items: AlignItems::Baseline,
                border_radius: BorderRadius::all(px(10)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.82))))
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
                padding: UiRect::axes(px(14), px(6)),
                border_radius: BorderRadius::all(px(8)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel.with_alpha(0.7))))
            --
            Node { width: px(150), height: px(150) }
            WayArrowFace
        ]
    }
}

/// The land around the car, above the control hint.
fn minimap() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(20),
            bottom: px(68),
            width: px(210),
            height: px(210),
        }
        Pickable::IGNORE
        MinimapFace
    }
}

/// The countdown, in large figures over the road ahead.
fn race_call() -> impl Scene {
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
            TextShadow
        ]
    }
}

fn race_text(part: RacePart, size: f32) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(part))
        TextFont { font_size: px(size) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
    }
}

/// Where the arrows on the road lead, and under it the cargo, a siege and the
/// next weather.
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
            @pill(UtilityPart::CargoBox, UtilityPart::Cargo)
            --
            @errand_pill()
            --
            @pill(UtilityPart::SiegeBox, UtilityPart::Siege)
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
            --
            @utility_card(2)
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

/// The sight of a manned harpoon gun: a dot between two short bars.
fn harpoon_sight() -> impl Scene {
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
