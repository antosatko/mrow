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
    CarbonButtonTone, CarbonRichText, CarbonTab, CarbonTextTone, CarbonTheme, WindowSize,
    WindowSpec, action_button, muted_text, rich_text, screen_tab, screen_tabs, window_actions,
    window_columns_with, window_section, window_summary,
};

use crate::{
    race_hud::ResultText,
    races::{
        LENGTHS, RACE_ROWS, RIVALS, RaceButton, RaceSection, RaceText, RacesViewModel, SeedInput,
        activate_race_button, start_race, type_seed,
    },
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    ExitRequest, ExitTarget,
    race::{RaceKind, RaceRestart, RaceWorlds},
    ui_stack::{UiLayer, UiStack},
    weather::WeatherKind,
};

use super::window::{app_window, game_window};

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("race.title", WindowSize::Large)
        .with_help("race.title", "race.help")
        .closable();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::RaceSelect)
        --
        @app_window(AppState::RaceSelect, AppState::ModeSelect, spec, bsn_list! {
            @window_columns_with(380.0, list(), details())
            --
            @window_actions(bsn_list! {
                @action_button("race.start", CarbonButtonTone::Primary)
                RaceSection::Start
                on(start_race)
                --
                @action_button("race.set_up_car", CarbonButtonTone::Primary)
                RaceSection::SetUpCar
                on(|_activate: On<Activate>, mut next: ResMut<NextState<AppState>>| {
                    next.set(AppState::Garage);
                })
            })
        })
    }
}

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
        Node { width: percent(100), flex_shrink: 0.0 }
        CarbonTab { selected: false }
        template(move |_| Ok(RaceButton::Row(row)))
        on(activate_race_button)
    }
}

fn details() -> impl SceneList {
    bsn_list! {
        @race_title()
        --
        @race_line(RaceText::Description, 14.0)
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
        @window_summary(bsn_list! {
            @race_line(RaceText::Goal, 14.0)
            --
            @race_line(RaceText::Course, 13.0)
            --
            @race_line(RaceText::Car, 13.0)
            --
            @race_line(RaceText::Utilities, 13.0)
            --
            @race_line(RaceText::Rivals, 13.0)
            --
            @race_line(RaceText::Weather, 13.0)
            --
            @race_line(RaceText::Best, 13.0)
        })
        --
        @custom_race()
    }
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
            --
            @choices("race.rivals_title", rivals)
            --
            @choices("race.utility_title", utilities)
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
            @screen_tabs()
            Children [ {options} ]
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
        TextFont { font_size: px(20) }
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
    let spec = WindowSpec::new("race.result.title", WindowSize::Compact);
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
            @action_button("race.restart", CarbonButtonTone::Primary)
            on(race_again)
            --
            @action_button("race.choose", CarbonButtonTone::Secondary)
            on(|_activate: On<Activate>, mut exit: ResMut<ExitRequest>| {
                exit.0 = Some(ExitTarget::Races);
            })
            --
            @action_button("race.main_menu", CarbonButtonTone::Secondary)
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
