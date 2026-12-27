//! BSN scenes for races: the screen that lists them beside what the chosen
//! one is like, with the controls for a race of one's own, and the window
//! with the result. `races.rs` and `race_hud.rs` fill them.

use bevy::{
    feathers::{
        controls::{
            ButtonVariant, FeathersButton, FeathersNumberInput, HardLimit, NumberInputValue,
        },
        display::caption,
    },
    prelude::*,
    ui_widgets::Activate,
};
use mrow_ui::{
    BUTTON_HEIGHT, CarbonButtonTone, CarbonRichText, CarbonTab, CarbonTextTone, CarbonTheme,
    WindowSize, WindowSpec, action_button, heading, menu_item, muted_text, rich_text, screen_tab,
    screen_tabs, window_actions, window_columns_with, window_section, window_summary,
};

use crate::{
    hud_look::{HudIcon, MUTED, hud_icon},
    race_hud::ResultText,
    races::{
        CarFrom, HOURS, HeightBar, LENGTHS, RACE_ROWS, RIVALS, RaceButton, RaceMapFace,
        RaceSection, RaceText, RacesViewModel, SeedInput, activate_race_button, start_race,
        type_seed,
    },
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    ExitRequest, ExitTarget,
    race::{RaceFacts, RaceKind, RaceRestart, RaceWorlds},
    ui_stack::{UiLayer, UiStack},
    vehicle::VehicleModel,
    weather::WeatherKind,
};

use super::{
    preview::car_preview,
    window::{app_window, game_window},
};

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("race.title", WindowSize::Sheet).closable();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::RaceSelect)
        --
        @app_window(AppState::RaceSelect, AppState::ModeSelect, spec, bsn_list! {
            @window_columns_with(320.0, list(), details())
            --
            @window_actions(bsn_list! {
                @action_button("race.start", CarbonButtonTone::Primary)
                Node { height: px(44), min_width: px(220) }
                RaceSection::Start
                on(start_race)
                --
                @action_button("race.set_up_car", CarbonButtonTone::Primary)
                Node { height: px(44), min_width: px(220) }
                RaceSection::SetUpCar
                on(|_activate: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                    next.set(AppState::Garage);
                })
            })
        })
    }
}

/// Side of the map, in pixels.
const MAP_SIDE: f32 = 320.0;
/// Width of the car's picture.
const CAR_WIDTH: f32 = 260.0;

fn list() -> impl SceneList {
    let rows: Vec<_> = (0..RACE_ROWS).map(race_row).collect();
    bsn_list! {
        @window_section(bsn_list! { {rows} })
    }
}

fn race_row(row: usize) -> impl Scene {
    bsn! {
        @FeathersButton {
            @variant: ButtonVariant::Normal,
            @caption: bsn! { @caption("") template(move |_| Ok(RaceText::Row(row))) }
        }
        Node {
            width: percent(100),
            height: px(38),
            flex_shrink: 0.0,
            padding: UiRect::left(px(14)),
            justify_content: JustifyContent::FlexStart,
        }
        CarbonTab { selected: false }
        template(move |_| Ok(RaceButton::Row(row)))
        on(activate_race_button)
    }
}

fn details() -> impl SceneList {
    bsn_list! {
        Node { width: percent(100), column_gap: px(24) }
        Children [
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            Children [
                @race_title()
                --
                @race_line(RaceText::Description, 16.0)
                --
                @choices("race.pick_title", cars())
                RaceSection::Cars
            ]
            --
            @car_preview(CAR_WIDTH)
        ]
        --
        Node { width: percent(100) }
        RaceSection::NoCourse
        Children [
            Text("")
            mrow_ui::CarbonText("race.no_course")
            TextFont { font_size: px(14) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().danger)))
        ]
        --
        Node {
            width: percent(100),
            column_gap: px(28),
            row_gap: px(12),
            flex_wrap: FlexWrap::Wrap,
            margin: UiRect::vertical(px(8)),
        }
        Children [
            @map()
            --
            Node {
                flex_grow: 1.0,
                flex_basis: px(300),
                flex_direction: FlexDirection::Column,
            }
            Children [
                @fact(HudIcon::Pointer, RaceText::Goal)
                --
                @fact(HudIcon::Warning, RaceText::Lose)
                --
                @fact(HudIcon::Raider, RaceText::Rivals)
                --
                @fact(HudIcon::Praise, RaceText::Medals)
                --
                @fact(HudIcon::TurnAround, RaceText::Course)
                --
                @fact(HudIcon::Engine, RaceText::Car)
                --
                @fact(HudIcon::Reactor, RaceText::Utilities)
                --
                @fact(HudIcon::Cloudy, RaceText::Weather)
                --
                @fact(HudIcon::Done, RaceText::Best)
            ]
        ]
        --
        @custom_race()
    }
}

/// The course over its land, and what the marks on it mean.
fn map() -> impl Scene {
    let bars: Vec<_> = (0..RaceFacts::STEPS).map(height_bar).collect();
    bsn! {
        Node {
            width: px(MAP_SIDE),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
        }
        Children [
            Node {
                width: px(MAP_SIDE),
                height: px(MAP_SIDE),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
            }
            template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
            Children [
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                }
                ImageNode
                RaceMapFace
                --
                Node
                RaceSection::Drawing
                Children [ @muted_text("race.map.drawing", 14.0) ]
            ]
            --
            @race_line(RaceText::Legend, 13.0)
            --
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
            }
            RaceSection::Heights
            Children [
                Node {
                    width: percent(100),
                    height: px(44),
                    align_items: AlignItems::FlexEnd,
                    column_gap: px(1),
                }
                Children [ {bars} ]
                --
                @race_line(RaceText::Heights, 13.0)
            ]
        ]
    }
}

/// How high the course goes at one step along it.
fn height_bar(index: usize) -> impl Scene {
    bsn! {
        Node { flex_grow: 1.0, flex_basis: px(0) }
        BackgroundColor(MUTED)
        template(move |_| Ok(HeightBar(index)))
    }
}

/// What the race is like, a line each.
fn fact(icon: HudIcon, text: RaceText) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_height: px(38),
            align_items: AlignItems::Center,
            column_gap: px(14),
            border: UiRect::bottom(px(1)),
        }
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
        Children [
            @hud_icon(icon, 24.0, MUTED)
            --
            Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column }
            Children [ @race_line(text, 16.0) ]
        ]
    }
}

fn cars() -> Vec<impl Scene> {
    [
        (VehicleModel::Hatchback, "garage.model.hatchback"),
        (VehicleModel::Rally, "garage.model.rally"),
        (VehicleModel::Buggy, "garage.model.buggy"),
        (VehicleModel::Truck, "garage.model.truck"),
    ]
    .map(|(model, label)| choice(label, RaceButton::Car(model)))
    .into()
}

/// The choices for a race of one's own.
fn custom_race() -> impl Scene {
    let kinds: Vec<_> = RaceKind::ALL
        .into_iter()
        .map(|kind| choice(kind_label(kind), RaceButton::Kind(kind)))
        .collect();
    let lengths: Vec<_> = LENGTHS
        .into_iter()
        .zip([
            "race.length.short",
            "race.length.medium",
            "race.length.long",
            "race.length.marathon",
        ])
        .map(|(length, label)| choice(label, RaceButton::Length(length)))
        .collect();
    let rivals: Vec<_> = RIVALS
        .into_iter()
        .zip([
            "race.rival_count.none",
            "race.rival_count.few",
            "race.rival_count.some",
            "race.rival_count.many",
        ])
        .map(|(count, label)| choice(label, RaceButton::Rivals(count)))
        .collect();
    let skies: Vec<_> = WeatherKind::ALL
        .into_iter()
        .map(|kind| choice(weather_label(kind), RaceButton::Weather(kind)))
        .collect();
    let cars: Vec<_> = CarFrom::ALL
        .into_iter()
        .zip([
            "race.brings.race",
            "race.brings.choice",
            "race.brings.garage",
        ])
        .map(|(from, label)| choice(label, RaceButton::Brings(from)))
        .collect();
    let hours: Vec<_> = HOURS
        .into_iter()
        .zip([
            "race.hour.any",
            "race.hour.dawn",
            "race.hour.noon",
            "race.hour.dusk",
            "race.hour.night",
        ])
        .map(|(hour, label)| choice(label, RaceButton::Hour(hour)))
        .collect();
    let utilities = vec![
        choice("race.utility_allowed", RaceButton::Utility(true)),
        choice("race.utility_banned", RaceButton::Utility(false)),
    ];
    let recent: Vec<_> = (0..RaceWorlds::KEPT).map(recent_world).collect();
    bsn! {
        @window_section(bsn_list! {
            @choices("race.kind_title", kinds)
            --
            @choices("race.length_title", lengths)
            RaceSection::Lengths
            --
            @choices("race.rivals_title", rivals)
            RaceSection::Rivals
            --
            @choices("race.brings_title", cars)
            RaceSection::Brings
            --
            @choices("race.utility_title", utilities)
            RaceSection::Utility
            --
            @choices("race.hour_title", hours)
            RaceSection::Hours
            --
            @choices("garage.weather", skies)
            --
            @world_choice()
            --
            @choices("race.recent_title", recent)
            RaceSection::Recents
        })
        RaceSection::Custom
    }
}

/// The world's seed, to be typed or passed on, and a button for any other.
fn world_choice() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            column_gap: px(12),
        }
        Children [
            @muted_text("race.world_title", 14.0)
            Node { width: px(110), flex_shrink: 0.0 }
            --
            @FeathersNumberInput
            SeedInput
            template(|ctx| {
                let race = ctx.resource::<RacesViewModel>().chosen;
                Ok(NumberInputValue::I64(race.map_or(1, |race| race.seed.into())))
            })
            HardLimit::i64(1..=i64::from(u32::MAX))
            Node { width: px(170), flex_shrink: 0.0 }
            on(type_seed)
            --
            @choice("race.new_world", RaceButton::NewWorld)
        ]
    }
}

/// A world raced in before, by its seed.
fn recent_world(index: usize) -> impl Scene {
    bsn! {
        @FeathersButton {
            @variant: ButtonVariant::Normal,
            @caption: bsn! { @caption("") template(move |_| Ok(RaceText::Recent(index))) }
        }
        Node { height: px(BUTTON_HEIGHT) }
        CarbonTab { selected: false }
        template(move |_| Ok(RaceButton::Recent(index)))
        template(move |_| Ok(RaceSection::Recent(index)))
        on(activate_race_button)
    }
}

/// What is chosen, beside its options.
fn choices(title: &'static str, options: Vec<impl Scene>) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            column_gap: px(12),
        }
        Children [
            @muted_text(title, 14.0)
            Node { width: px(110), flex_shrink: 0.0 }
            --
            Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0) }
            Children [
                @screen_tabs()
                Children [ {options} ]
            ]
        ]
    }
}

fn choice(label: &'static str, button: RaceButton) -> impl Scene {
    bsn! {
        @screen_tab(label, false)
        template(move |_| Ok(button))
        on(activate_race_button)
    }
}

const fn kind_label(kind: RaceKind) -> &'static str {
    match kind {
        RaceKind::TimedRun => "race.kind.timed",
        RaceKind::CrossCountry => "race.kind.cross-country",
        RaceKind::RoadRace => "race.kind.road",
        RaceKind::Circuit => "race.kind.circuit",
        RaceKind::LastCar => "race.kind.last-car",
        RaceKind::Train => "race.kind.train",
        RaceKind::Chased => "race.kind.chased",
        RaceKind::Stowaway => "race.kind.stowaway",
        RaceKind::Duel => "race.kind.duel",
        RaceKind::Spotlight => "race.kind.spotlight",
        RaceKind::Tank => "race.kind.tank",
        RaceKind::Hounds => "race.kind.hounds",
        RaceKind::Harvest => "race.kind.harvest",
        RaceKind::Signal => "race.kind.signal",
        RaceKind::Downhill => "race.kind.downhill",
        RaceKind::Glide => "race.kind.glide",
        RaceKind::Coast => "race.kind.coast",
        RaceKind::Skips => "race.kind.skips",
        RaceKind::Armed => "race.kind.armed",
        RaceKind::Relay => "race.kind.relay",
        RaceKind::Journey => "race.kind.journey",
        RaceKind::NoBrakes => "race.kind.no_brakes",
    }
}

pub(crate) const fn weather_label(kind: WeatherKind) -> &'static str {
    match kind {
        WeatherKind::Clear => "weather.clear.name",
        WeatherKind::Cloudy => "weather.cloudy.name",
        WeatherKind::Fog => "weather.fog.name",
        WeatherKind::Rain => "weather.rain.name",
        WeatherKind::Storm => "weather.storm.name",
    }
}

fn race_title() -> impl Scene {
    bsn! {
        Text("")
        RaceText::Title
        @heading(40.0)
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
    }
}

fn race_line(kind: RaceText, size: f32) -> impl Scene {
    bsn! {
        @rich_text(32, size, CarbonTextTone::Muted, CarbonRichText::default())
        template(move |_| Ok(kind))
    }
}

/// How the race ended, and what to do next. It has no Close.
pub(crate) fn result_screen() -> impl Scene {
    let spec = WindowSpec::new("race.result.title", WindowSize::Menu);
    bsn! {
        @game_window(40, UiLayer::RaceResult, spec, bsn_list! {
            @result_text(ResultText::Headline, 24.0)
            --
            @window_summary(bsn_list! {
                @result_text(ResultText::Time, 15.0)
                --
                @result_text(ResultText::Medal, 15.0)
                --
                @result_text(ResultText::Best, 15.0)
            })
            --
            @menu_item("race.restart", true)
            on(race_again)
            --
            @menu_item("race.choose", false)
            on(|_activate: On<Activate>, mut exit: ResMut<ExitRequest>| {
                exit.0 = Some(ExitTarget::Races);
            })
            --
            @menu_item("race.main_menu", false)
            on(|_activate: On<Activate>, mut exit: ResMut<ExitRequest>| {
                exit.0 = Some(ExitTarget::MainMenu);
            })
            --
            @muted_text("race.result.hint", 12.0)
        })
    }
}

/// Back to the grid, from the result or the game menu.
pub(crate) fn race_again(
    _activate: On<Activate>,
    mut ui: ResMut<UiStack>,
    mut restart: ResMut<RaceRestart>,
) {
    ui.reset();
    restart.0 = true;
}

fn result_text(kind: ResultText, size: f32) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(kind))
        TextFont { font_size: px(size) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
    }
}
