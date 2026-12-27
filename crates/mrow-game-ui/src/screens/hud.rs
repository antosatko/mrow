//! BSN scene for the driving HUD, with the parts the game mode uses: speed,
//! durability, energy, the gun and the utilities at the bottom, the compass and
//! what is being fought at the top, cargo and weather in the left corner and
//! scrap in the right one. Its look is in `hud_look.rs`.

mod race;
mod sight;

use bevy::prelude::*;

use crate::{
    boss_hud::BossPart,
    calls::CallPart,
    compass::{self, CompassPart},
    components::HudRoot,
    flash_hud::FlashPart,
    hud::{BAR_WIDTH, ENERGY_HEIGHT, HULL_HEIGHT, HudPart, SPEED_SIZE},
    hud_look::{
        ACTIVE, DANGER, ENERGY, GOOD, HULL, HudIcon, INK, NOTCH, TRACK, energy_fill, fade_alarm,
        fade_left, fade_right, fade_sides, glow, hud_icon, hud_text, hull_fill, low_fill,
        underline,
    },
    utility_hud::UtilityPart,
};
use mrow_core::state::AppState;
use mrow_gameplay::{GameMode, weapons::TurretKind};

use super::{
    ghost_hud::{errand_line, ghost_hud},
    window::when,
};

/// Px from the screen's lower edge to the bars, and from its middle to where
/// they start beside the speed.
const FLOOR: f32 = 14.0;
const BESIDE: f32 = 56.0;
/// The middle's size in px.
const MIDDLE: Vec2 = Vec2::new(700.0, 112.0);

/// The parts `mode` has use for. In a race the car's durability only shows if
/// the race can wreck it, `harms`, and the gun where cars are `armed`.
pub(crate) fn hud(mode: GameMode, harms: bool, armed: bool) -> impl Scene {
    let ghost = when(mode.has_enemies(), ghost_hud());
    let crosshair = when(armed, bsn_list! { @sight::crosshair() });
    let guide = when(
        !mode.is_race(),
        bsn_list! { @top(mode) -- @place_prompt() -- @sight::harpoon() },
    );
    let race = when(
        mode.is_race(),
        bsn_list! { @race::status() -- @race::call() },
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
            @veil()
            --
            {ghost}
            --
            {crosshair}
            --
            {guide}
            --
            {race}
            --
            @middle(mode, harms, armed)
            --
            @left_corner(mode)
            --
            @scrap()
        ]
    }
}

/// Answers blows to the car, under everything else the HUD shows.
fn veil() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
        }
        ZIndex(-1)
        Pickable::IGNORE
        FlashPart::Veil
        BackgroundColor(Color::NONE)
        template(|_| Ok(BackgroundGradient::default()))
    }
}

/// Speed with durability on its left and energy on its right, the gun and the
/// utilities above them.
fn middle(mode: GameMode, harms: bool, armed: bool) -> impl Scene {
    let hull = when(mode.has_weapons() || harms, bsn_list! { @hull() });
    let bars = when(armed, bsn_list! { @energy() -- @gun() });
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(0),
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            // Apart from the gauges: it ends at the screen's edge, so a jolt
            // must not move it.
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                bottom: px(0),
                width: px(MIDDLE.x),
                height: px(MIDDLE.y),
                margin: UiRect::left(px(-MIDDLE.x / 2.0)),
            }
            Pickable::IGNORE
            HudPart::Glow
            template(|_| Ok(glow(345.0, 84.0)))
            --
            Node { width: px(MIDDLE.x), height: px(MIDDLE.y), flex_shrink: 0.0 }
            Pickable::IGNORE
            FlashPart::Gauges
            Children [
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    bottom: px(0),
                    height: px(2.0 * FLOOR + HULL_HEIGHT[0]),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                }
                Pickable::IGNORE
                Children [
                    @hud_text(SPEED_SIZE[0], INK)
                    HudPart::Speed
                ]
                --
                {hull}
                --
                {bars}
                --
                Node {
                    position_type: PositionType::Absolute,
                    left: px(MIDDLE.x / 2.0 + 43.0),
                    bottom: px(FLOOR + 18.0),
                    align_items: AlignItems::FlexEnd,
                }
                Pickable::IGNORE
                HudPart::Detail
                Children [ @utility(0) -- @utility(1) -- @utility(2) ]
            ]
        ]
    }
}

/// Both bars empty away from the speed.
fn hull() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right: px(MIDDLE.x / 2.0 + BESIDE),
            bottom: px(FLOOR),
            height: px(HULL_HEIGHT[0]),
            align_items: AlignItems::Center,
            column_gap: px(6),
        }
        Pickable::IGNORE
        Children [
            @hud_icon(HudIcon::Hull, 23.0, HULL)
            HudPart::HullIcon
            --
            Node {
                width: px(BAR_WIDTH[0]),
                height: px(HULL_HEIGHT[0]),
                justify_content: JustifyContent::FlexEnd,
            }
            Pickable::IGNORE
            BackgroundColor(TRACK)
            HudPart::HullTrack
            Children [
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    width: px(0),
                    height: percent(100),
                }
                BackgroundColor(Color::WHITE)
                FlashPart::Trail
                --
                Node { width: percent(100), height: percent(100), border: UiRect::left(px(2)) }
                BorderColor::all(Color::WHITE)
                HudPart::HullFill
                template(|_| Ok(hull_fill()))
                --
                @notch(25.0)
                --
                @notch(50.0)
                --
                @notch(75.0)
            ]
        ]
    }
}

fn notch(at: f32) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: percent(at),
            width: px(2),
            height: percent(100),
        }
        BackgroundColor(NOTCH)
    }
}

fn energy() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(MIDDLE.x / 2.0 + BESIDE),
            bottom: px(FLOOR),
            height: px(HULL_HEIGHT[0]),
            align_items: AlignItems::Center,
            column_gap: px(6),
        }
        Pickable::IGNORE
        Children [
            Node { width: px(BAR_WIDTH[0]), height: px(ENERGY_HEIGHT[0]) }
            Pickable::IGNORE
            BackgroundColor(TRACK)
            HudPart::EnergyTrack
            Children [
                Node { width: percent(100), height: percent(100), border: UiRect::right(px(2)) }
                BorderColor::all(Color::WHITE)
                HudPart::EnergyFill
                template(|_| Ok(energy_fill()))
            ]
            --
            @hud_icon(HudIcon::Reactor, 23.0, ENERGY)
            HudPart::EnergyIcon
        ]
    }
}

fn gun() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right: px(MIDDLE.x / 2.0 + 85.0),
            bottom: px(FLOOR + 18.0),
        }
        Pickable::IGNORE
        Children [
            @hud_icon(HudIcon::Gun(TurretKind::MachineGun), 36.0, INK)
            HudPart::Gun
        ]
    }
}

/// A slot's utility over its charge, one stretch per use, and its key.
fn utility(slot: usize) -> impl Scene {
    bsn! {
        Node {
            width: px(52),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(3),
            display: Display::None,
        }
        Pickable::IGNORE
        template(move |_| Ok(UtilityPart::Slot(slot)))
        Children [
            @hud_text(11.0, INK)
            TextLayout { linebreak: LineBreak::NoWrap }
            template(move |_| Ok(UtilityPart::Key(slot)))
            HudPart::Hint
            --
            @hud_icon(HudIcon::Scrap, 27.0, INK)
            template(move |_| Ok(UtilityPart::Icon(slot)))
            --
            Node { width: px(26), height: px(3) }
            Pickable::IGNORE
            template(move |_| Ok(UtilityPart::Charge(slot)))
            template(|_| Ok(underline(1.0, 1, INK)))
        ]
    }
}

/// The compass, and under it what goes on.
fn top(mode: GameMode) -> impl Scene {
    let fights = when(
        mode.has_enemies(),
        bsn_list! { @boss() -- @siege() -- @call() -- @errand_line() },
    );
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(10),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(7),
        }
        Pickable::IGNORE
        Children [
            @compass()
            --
            {fights}
        ]
    }
}

fn compass() -> impl Scene {
    // A tick each eighth; the one straight ahead is the longest.
    let ticks: Vec<_> = (1..8)
        .map(|eighth| {
            let (height, color) = match eighth {
                4 => (13.0, INK),
                2 | 6 => (9.0, TRACK),
                _ => (6.0, TRACK),
            };
            let left = compass::WIDTH * eighth as f32 / 8.0 - 1.0;
            bsn! {
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left),
                    top: px((26.0 - height) / 2.0),
                    width: px(2),
                    height: px(height),
                }
                BackgroundColor(color)
            }
        })
        .collect();
    let marks: Vec<_> = (0..compass::MARKS)
        .map(|index| {
            bsn! {
                @hud_icon(HudIcon::Hunting, 20.0, DANGER)
                Node { position_type: PositionType::Absolute, top: px(0), display: Display::None }
                template(move |_| Ok(CompassPart::Mark(index)))
            }
        })
        .collect();
    bsn! {
        Node { width: px(compass::WIDTH), height: px(42) }
        Pickable::IGNORE
        Children [
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: px(26),
                display: Display::None,
            }
            Pickable::IGNORE
            CompassPart::Scale
            template(|_| Ok(fade_sides()))
            Children [ {ticks} ]
            --
            {marks}
            --
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                width: px(compass::GOAL_WIDTH),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                display: Display::None,
            }
            Pickable::IGNORE
            CompassPart::Goal
            template(|_| Ok(fade_sides()))
            Children [
                @hud_icon(HudIcon::Pointer, 18.0, ACTIVE)
                Node { margin: UiRect::vertical(px(-4)) }
                --
                @hud_icon(HudIcon::Farm, compass::GOAL_SIZE, ACTIVE)
                CompassPart::GoalIcon
            ]
        ]
    }
}

/// Who the big fight is with, and what is left of them.
fn boss() -> impl Scene {
    bsn! {
        @fight_row()
        BossPart::Bar
        Children [
            @hud_icon(HudIcon::Helicopter, 30.0, INK)
            BossPart::Icon
            --
            Node { width: px(170), height: px(7) }
            BackgroundColor(TRACK)
            Children [
                Node { width: percent(100), height: percent(100), border: UiRect::right(px(2)) }
                BorderColor::all(Color::WHITE)
                BossPart::Fill
                template(|_| Ok(low_fill()))
            ]
        ]
    }
}

fn fight_row() -> impl Scene {
    bsn! {
        Node {
            padding: UiRect::axes(px(26), px(3)),
            align_items: AlignItems::Center,
            column_gap: px(8),
            display: Display::None,
        }
        Pickable::IGNORE
        template(|_| Ok(fade_sides()))
    }
}

/// How the town's market holds, the wave, and the raiders left of it.
fn siege() -> impl Scene {
    bsn! {
        @fight_row()
        UtilityPart::SiegeBox
        Children [
            @hud_icon(HudIcon::Siege, 24.0, HULL)
            --
            Node { width: px(130), height: px(7) }
            BackgroundColor(TRACK)
            Children [
                Node { width: percent(100), height: percent(100), border: UiRect::right(px(2)) }
                BorderColor::all(Color::WHITE)
                UtilityPart::Hold
                template(|_| Ok(hull_fill()))
            ]
            --
            @hud_text(15.0, INK)
            UtilityPart::Wave
            --
            Node { align_items: AlignItems::Center, column_gap: px(3), display: Display::None }
            Pickable::IGNORE
            UtilityPart::LeftBox
            Children [
                @hud_icon(HudIcon::Raider, 22.0, DANGER)
                --
                @hud_text(15.0, INK)
                UtilityPart::Left
            ]
        ]
    }
}

/// A picture and a word when danger comes.
fn call() -> impl Scene {
    bsn! {
        Node {
            min_width: px(240),
            padding: UiRect::axes(px(44), px(4)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(10),
            display: Display::None,
        }
        Pickable::IGNORE
        CallPart::Banner
        template(|_| Ok(fade_alarm()))
        Children [
            @hud_icon(HudIcon::Raider, 30.0, INK)
            CallPart::Icon
            --
            @hud_text(20.0, INK)
            CallPart::Word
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
            top: percent(23),
            justify_content: JustifyContent::Center,
        }
        Pickable::IGNORE
        Children [
            Node { padding: UiRect::axes(px(44), px(7)), display: Display::None }
            Pickable::IGNORE
            UtilityPart::PromptBox
            template(|_| Ok(fade_sides()))
            Children [
                @hud_text(17.0, INK)
                UtilityPart::Prompt
            ]
        ]
    }
}

/// A race's map, the next weather, and the cargo.
fn left_corner(mode: GameMode) -> impl Scene {
    let map = when(mode.is_race(), bsn_list! { @race::minimap() });
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            bottom: px(FLOOR - 4.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: px(6),
        }
        Pickable::IGNORE
        Children [
            {map}
            --
            @corner_row()
            UtilityPart::WeatherBox
            Children [
                @hud_icon(HudIcon::Clear, 24.0, INK)
                UtilityPart::WeatherIcon
                --
                @hud_text(14.0, INK)
                UtilityPart::Weather
            ]
            --
            @corner_row()
            UtilityPart::CargoBox
            Children [
                @hud_icon(HudIcon::Glass, 26.0, INK)
                UtilityPart::CargoIcon
                --
                Node { width: px(76), height: px(7) }
                BackgroundColor(TRACK)
                Children [
                    Node { width: percent(100), height: percent(100), border: UiRect::right(px(2)) }
                    BorderColor::all(Color::WHITE)
                    UtilityPart::CargoFill
                    template(|_| Ok(hull_fill()))
                ]
            ]
        ]
    }
}

fn corner_row() -> impl Scene {
    bsn! {
        Node {
            padding: UiRect { left: px(16), right: px(30), top: px(2), bottom: px(2) },
            align_items: AlignItems::Center,
            column_gap: px(8),
            display: Display::None,
        }
        Pickable::IGNORE
        template(|_| Ok(fade_left()))
    }
}

/// The notifications stack above it.
fn scrap() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            bottom: px(FLOOR - 4.0),
            padding: UiRect { left: px(34), right: px(16), top: px(2), bottom: px(2) },
            align_items: AlignItems::Center,
            column_gap: px(7),
            display: Display::None,
        }
        Pickable::IGNORE
        UtilityPart::ScrapBox
        template(|_| Ok(fade_right()))
        Children [
            @hud_text(15.0, GOOD)
            UtilityPart::Gain
            --
            @hud_text(18.0, INK)
            UtilityPart::Scrap
            --
            @hud_icon(HudIcon::Scrap, 22.0, ACTIVE)
        ]
    }
}
