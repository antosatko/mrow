//! BSN scene for the garage, where a game is set up: the vehicle, and what
//! else the chosen mode asks for. Survival has upgrade points to spend (a
//! slider per stat, spanning the vehicle's range, or its −/+ buttons), a gun,
//! a utility, and rules; a race only the stats that matter for driving and
//! the utility it allows; zen no points at all.

use bevy::{
    feathers::controls::FeathersSlider,
    prelude::*,
    ui_widgets::{SliderPrecision, SliderStep},
};
use mrow_ui::{
    CarbonButtonTone, CarbonText, CarbonTheme, WindowSize, WindowSpec, action_button, muted_text,
    screen_tab, screen_tabs, section_header, window_actions, window_columns_with, window_summary,
};

use crate::garage::{
    GarageText, ModelDescription, ModelTab, StatButton, StatSlider, ThreatTab, TurretDescription,
    TurretTab, UtilityTab, WeatherTab, change_stat, choose_model, choose_threat, choose_turret,
    choose_utility, choose_weather, model_label, slide_stat, start_drive, stat_label, turret_label,
    utility_label,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, Threat,
    race::{RaceCar, RaceEntry},
    utilities::Utility,
    vehicle::{MAX_LEVEL, Stat, VehicleModel},
    weapons::TurretKind,
    weather::WeatherKind,
};

use super::{
    races::weather_label,
    window::{app_window, when},
};

pub(crate) fn spawn(world: &mut World) -> Result {
    let mode = *world.resource::<GameMode>();
    let race = world.resource::<RaceEntry>().0;
    let utility = !mode.is_race() || race.car == RaceCar::Own { utility: true };
    world.spawn_scene_list(scene(mode, utility))?;
    Ok(())
}

/// `utility`: whether the car may carry one.
fn scene(mode: GameMode, utility: bool) -> impl SceneList {
    let (title, help, back) = match mode {
        GameMode::Survival => (
            "garage.title.survival",
            "garage.help.survival",
            AppState::ModeSelect,
        ),
        GameMode::Race => (
            "garage.title.race",
            "garage.help.race",
            AppState::RaceSelect,
        ),
        GameMode::Zen => ("garage.title.zen", "garage.help.zen", AppState::ModeSelect),
    };
    let size = if mode.has_weapons() {
        WindowSize::Large
    } else {
        WindowSize::Medium
    };
    let spec = WindowSpec::new(title, size)
        .with_help(title, help)
        .closable();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Garage)
        --
        @app_window(AppState::Garage, back, spec, contents(mode, utility))
    }
}

fn contents(mode: GameMode, utility: bool) -> impl SceneList {
    let start = if mode.is_race() {
        "race.start"
    } else {
        "garage.start"
    };
    let models: Vec<_> = VehicleModel::ALL.into_iter().map(model_tab).collect();
    let upgrades = when(!mode.is_zen(), upgrades(mode));
    let gun = when(mode.has_weapons(), gun());
    let utilities = when(utility, utilities(mode));
    let rules = when(!mode.is_race(), rules(mode));
    let fighting = when(
        mode.has_weapons(),
        bsn_list! {
            @garage_text(GarageText::Durability, 13.0)
            --
            @garage_text(GarageText::Reactor, 13.0)
            --
            @garage_text(GarageText::Traverse, 13.0)
        },
    );
    let vehicle = bsn_list! {
        @section_header("garage.vehicle")
        --
        @screen_tabs()
        Children [ {models} ]
        --
        @muted_text("garage.description.hatchback", 13.0)
        ModelDescription
        --
        {upgrades}
    };
    let equipment = bsn_list! {
        {gun}
        --
        {utilities}
        --
        {rules}
    };
    let characteristics = bsn_list! {
        @section_header("garage.characteristics")
        --
        @window_summary(bsn_list! {
            @garage_text(GarageText::TopSpeed, 13.0)
            --
            @garage_text(GarageText::Mass, 13.0)
            --
            {fighting}
        })
    };
    // Survival has too much to set up for one column.
    let body: Box<dyn SceneList> = if mode.has_weapons() {
        let car = bsn_list! { {vehicle} -- {characteristics} };
        Box::new(bsn_list! { @window_columns_with(540.0, car, equipment) })
    } else {
        Box::new(bsn_list! { {vehicle} -- {equipment} -- {characteristics} })
    };
    bsn_list! {
        {body}
        --
        @window_actions(bsn_list! {
            @action_button(start, CarbonButtonTone::Primary)
            on(start_drive)
        })
    }
}

/// The points to spend, on the stats that do something in `mode`.
fn upgrades(mode: GameMode) -> impl SceneList {
    let stats: Vec<_> = Stat::ALL
        .into_iter()
        .filter(|stat| mode.has_weapons() || stat.drives())
        .map(stat_row)
        .collect();
    bsn_list! {
        @section_header("garage.upgrades")
        --
        @garage_text(GarageText::Points, 13.0)
        --
        {stats}
    }
}

fn gun() -> impl SceneList {
    let turrets: Vec<_> = TurretKind::ALL.into_iter().map(turret_tab).collect();
    bsn_list! {
        @section_header("garage.weapon")
        --
        @screen_tabs()
        Children [ {turrets} ]
        --
        @muted_text("garage.turret_description.machine-gun", 13.0)
        TurretDescription
        --
        @garage_text(GarageText::Turret, 13.0)
        --
        @muted_text("garage.weapon_help", 12.0)
    }
}

/// The utilities `mode` has a use for.
fn utilities(mode: GameMode) -> impl SceneList {
    let (title, help) = match mode {
        GameMode::Survival => ("garage.utility", "garage.utility_help"),
        GameMode::Race => ("garage.utility_race", "garage.utility_help_race"),
        GameMode::Zen => ("garage.utility", "garage.utility_help_zen"),
    };
    let tabs: Vec<_> = Utility::ALL
        .into_iter()
        .filter(|utility| mode.has_weapons() || !utility.fights())
        .map(utility_tab)
        .collect();
    bsn_list! {
        @section_header(title)
        --
        @screen_tabs()
        Children [ {tabs} ]
        --
        @garage_text(GarageText::Utility, 13.0)
        --
        @muted_text(help, 12.0)
    }
}

fn rules(mode: GameMode) -> impl SceneList {
    let threats: Vec<_> = Threat::ALL.into_iter().map(threat_tab).collect();
    let threat = when(
        mode.has_enemies(),
        bsn_list! {
            @section_header("garage.threat.title")
            --
            @screen_tabs()
            Children [ {threats} ]
            --
            @muted_text("garage.threat.help", 12.0)
        },
    );
    let skies: Vec<_> = std::iter::once(None)
        .chain(WeatherKind::ALL.into_iter().map(Some))
        .map(weather_tab)
        .collect();
    bsn_list! {
        {threat}
        --
        @section_header("garage.weather")
        --
        @screen_tabs()
        Children [ {skies} ]
    }
}

fn model_tab(model: VehicleModel) -> impl Scene {
    bsn! {
        @screen_tab(model_label(model), false)
        ModelTab(model)
        on(choose_model)
    }
}

fn turret_tab(kind: TurretKind) -> impl Scene {
    bsn! {
        @screen_tab(turret_label(kind), false)
        TurretTab(kind)
        on(choose_turret)
    }
}

fn utility_tab(utility: Utility) -> impl Scene {
    bsn! {
        @screen_tab(utility_label(utility), false)
        UtilityTab(utility)
        on(choose_utility)
    }
}

fn threat_tab(threat: Threat) -> impl Scene {
    let label = match threat {
        Threat::Calm => "garage.threat.calm",
        Threat::Normal => "garage.threat.normal",
        Threat::Relentless => "garage.threat.relentless",
    };
    bsn! {
        @screen_tab(label, false)
        template(move |_| Ok(ThreatTab(threat)))
        on(choose_threat)
    }
}

/// A weather that stays for the whole drive, or none to let it change.
fn weather_tab(weather: Option<WeatherKind>) -> impl Scene {
    let label = weather.map_or("garage.weather_changing", weather_label);
    bsn! {
        @screen_tab(label, false)
        template(move |_| Ok(WeatherTab(weather)))
        on(choose_weather)
    }
}

fn garage_text(kind: GarageText, size: f32) -> impl Scene {
    bsn! {
        Text("")
        kind
        TextFont { font_size: px(size) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
    }
}

fn stat_row(stat: Stat) -> impl Scene {
    let label = stat_label(stat);
    let max = f32::from(MAX_LEVEL);
    bsn! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            Text(label)
            CarbonText(label)
            Node { width: px(110) }
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            --
            @step_button(stat, -1)
            --
            @FeathersSlider { @min: 1.0, @max: max }
            SliderStep(1.0)
            SliderPrecision(0)
            StatSlider(stat)
            Node { flex_grow: 1.0, min_width: px(140) }
            on(slide_stat)
            --
            @step_button(stat, 1)
            --
            @garage_text(GarageText::Level(stat), 13.0)
            Node { width: px(54) }
        ]
    }
}

fn step_button(stat: Stat, delta: i8) -> impl Scene {
    let label = if delta > 0 {
        "garage.increase"
    } else {
        "garage.decrease"
    };
    bsn! {
        @action_button(label, CarbonButtonTone::Secondary)
        Node { width: px(34), min_width: px(34) }
        StatButton { stat, delta }
        on(change_stat)
    }
}
