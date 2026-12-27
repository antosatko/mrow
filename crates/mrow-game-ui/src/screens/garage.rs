//! BSN scene for the garage, where a game is set up: the vehicle, turning
//! on its stage with all that is chosen, beside a page per topic. Adventure
//! has the car's parts and paint, a gun, a utility and the drive's rules, but no choice of car; a
//! race only the stats that matter for driving and the utility it allows; zen
//! no stats.

use bevy::{
    picking::cursor::EntityCursor, prelude::*, ui_widgets::ScrollArea, window::SystemCursorIcon,
};
use mrow_ui::{
    CarbonButtonTone, CarbonRichText, CarbonTextTone, CarbonTheme, Chooser, WindowSize, WindowSpec,
    action_button, chooser, chooser_row, muted_text, rich_label, rich_text, screen_tab,
    screen_tabs, section_header, window_actions, window_summary,
};

use crate::garage::{
    GaragePage, GarageText, ModelDescription, ModelTab, Page, PageTab, StatButton, StatPip,
    ThreatTab, TurretDescription, TurretTab, UtilityTab, WeatherTab, change_stat, choose_model,
    choose_threat, choose_turret, choose_utility, choose_weather, model_label, pick_level,
    show_page, start_drive, stat_label, turret_label, utility_label,
};
use crate::glossary::slot_label;
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, Threat,
    race::{RaceCar, RaceEntry},
    utilities::{Utility, UtilitySlot},
    vehicle::{MAX_LEVEL, Stat, VehicleModel},
    weapons::TurretKind,
    weather::WeatherKind,
};

use super::{
    car_editor::{car_stage, editor_pages},
    preview::car_preview,
    races::weather_label,
    window::{app_window, when},
};

/// Width of the car's picture and what stands under it.
const STAGE: f32 = 600.0;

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
        GameMode::Adventure => (
            "garage.title.adventure",
            "garage.help.adventure",
            AppState::ModeSelect,
        ),
        GameMode::Race => (
            "garage.title.race",
            "garage.help.race",
            AppState::RaceSelect,
        ),
        GameMode::Zen => ("garage.title.zen", "garage.help.zen", AppState::ModeSelect),
    };
    let spec = WindowSpec::new(title, WindowSize::Sheet)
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
    let models = when(
        !mode.has_parts(),
        bsn_list! {
            @screen_tabs()
            Children [ {models} ]
        },
    );
    // A car put together from parts shows what they add up to.
    let stage: Box<dyn SceneList> = if mode.has_parts() {
        Box::new(car_stage(STAGE))
    } else {
        Box::new(bsn_list! {
            @car_preview(STAGE)
            --
            @rich_label("garage.description.hatchback", 32, 15.0, CarbonTextTone::Muted)
            ModelDescription
        })
    };
    let pages = [
        (GaragePage::Stats, "garage.page.stats", !mode.is_zen()),
        (GaragePage::Gun, "garage.page.gun", mode.has_weapons()),
        (GaragePage::Utility, "garage.page.utility", utility),
        (GaragePage::Drive, "garage.page.drive", !mode.is_race()),
    ];
    let tabs: Vec<_> = pages
        .into_iter()
        .filter(|(_, _, wanted)| *wanted)
        .map(|(page, label, _)| page_tab(page, label))
        .collect();
    let stats = when(!mode.is_zen(), page(GaragePage::Stats, car(mode)));
    let gun = when(mode.has_weapons(), page(GaragePage::Gun, gun()));
    let utilities = when(utility, page(GaragePage::Utility, utilities(mode)));
    let rules = when(!mode.is_race(), page(GaragePage::Drive, rules(mode)));
    bsn_list! {
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            column_gap: px(22),
        }
        Children [
            Node {
                width: px(STAGE),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                overflow: Overflow::scroll_y(),
            }
            ScrollArea
            Children [
                {models}
                --
                {stage}
            ]
            --
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(300),
                flex_direction: FlexDirection::Column,
                row_gap: px(14),
            }
            Children [
                @chooser_row(Chooser::Page)
                Children [ {tabs} ]
                --
                // Scrolls by itself, so the way on stays in sight.
                Node {
                    width: percent(100),
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::scroll_y(),
                }
                ScrollArea
                Children [
                    {stats}
                    --
                    {gun}
                    --
                    {utilities}
                    --
                    {rules}
                ]
                --
                @window_actions(bsn_list! {
                    @action_button(start, CarbonButtonTone::Primary)
                    Node { height: px(44), min_width: px(220) }
                    on(start_drive)
                })
                Node { flex_shrink: 0.0 }
            ]
        ]
    }
}

fn page_tab(page: GaragePage, label: &'static str) -> impl Scene {
    bsn! {
        @chooser(Chooser::Page, label)
        template(move |_| Ok(PageTab(page)))
        on(show_page)
    }
}

fn page(page: GaragePage, contents: impl SceneList) -> impl SceneList {
    bsn_list! {
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
        }
        template(move |_| Ok(Page(page)))
        Children [ {contents} ]
    }
}

/// What there is to change about the car.
fn car(mode: GameMode) -> Box<dyn SceneList> {
    if mode.has_parts() {
        Box::new(editor_pages())
    } else {
        Box::new(stats(mode))
    }
}

/// The points to spend, on the stats that do something in `mode`.
fn stats(mode: GameMode) -> impl SceneList {
    let stats: Vec<_> = Stat::ALL
        .into_iter()
        .filter(|stat| mode.has_weapons() || stat.drives())
        .map(stat_row)
        .collect();
    bsn_list! {
        @garage_line(GarageText::Points, 12, 15.0, CarbonTextTone::Muted)
        --
        {stats}
    }
}

fn gun() -> impl SceneList {
    let turrets: Vec<_> = TurretKind::ALL.into_iter().map(turret_tab).collect();
    bsn_list! {
        @screen_tabs()
        Children [ {turrets} ]
        --
        @window_summary(bsn_list! {
            @rich_label("garage.turret_description.machine-gun", 40, 14.0, CarbonTextTone::Muted)
            TurretDescription
        })
        --
        Node { width: percent(100), column_gap: px(8) }
        Children [
            @figure(GarageText::Rate, "garage.figure.rate")
            --
            @figure(GarageText::Damage, "garage.figure.damage")
            --
            @figure(GarageText::Range, "garage.figure.range")
        ]
    }
}

/// A number over what it counts.
fn figure(value: GarageText, label: &'static str) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            padding: UiRect::all(px(10)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(2),
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            @garage_line(value, 2, 22.0, CarbonTextTone::Ink)
            --
            @muted_text(label, 12.0)
        ]
    }
}

/// The utilities `mode` has a use for, by where they go.
fn utilities(mode: GameMode) -> impl SceneList {
    let help = match mode {
        GameMode::Adventure => "garage.utility_help",
        GameMode::Race => "garage.utility_help_race",
        GameMode::Zen => "garage.utility_help_zen",
    };
    let slots: Vec<_> = UtilitySlot::ALL
        .into_iter()
        .map(|slot| utility_slot(mode, slot))
        .collect();
    bsn_list! {
        @rich_label(help, 24, 14.0, CarbonTextTone::Muted)
        --
        {slots}
        --
        @window_summary(bsn_list! {
            @garage_line(GarageText::UtilityKind, 12, 12.0, CarbonTextTone::Quiet)
            --
            @garage_line(GarageText::UtilityBody, 40, 14.0, CarbonTextTone::Muted)
        })
    }
}

fn utility_slot(mode: GameMode, slot: UtilitySlot) -> impl Scene {
    let tabs: Vec<_> = Utility::sold()
        .filter(|utility| utility.slot() == slot)
        .filter(|utility| mode.has_weapons() || !utility.fights())
        .map(utility_tab)
        .collect();
    bsn! {
        Node { width: percent(100), flex_direction: FlexDirection::Column, row_gap: px(6) }
        Children [
            @muted_text(slot_label(slot), 13.0)
            --
            @screen_tabs()
            Children [ {tabs} ]
        ]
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
            @muted_text("garage.threat.help", 13.0)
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

fn garage_line(kind: GarageText, slots: usize, size: f32, tone: CarbonTextTone) -> impl Scene {
    bsn! {
        @rich_text(slots, size, tone, CarbonRichText::default())
        template(move |_| Ok(kind))
    }
}

/// A stat: its name, a bar of its levels between the buttons that change
/// it, and what that comes to.
fn stat_row(stat: Stat) -> impl Scene {
    let pips: Vec<_> = (1..=MAX_LEVEL).map(|level| pip(stat, level)).collect();
    bsn! {
        Node {
            width: percent(100),
            min_height: px(32),
            align_items: AlignItems::Center,
            column_gap: px(8),
        }
        Children [
            Node { width: px(84), flex_shrink: 0.0 }
            Children [ @rich_label(stat_label(stat), 3, 14.0, CarbonTextTone::Ink) ]
            --
            @step_button(stat, -1)
            --
            Node { flex_grow: 1.0, min_width: px(110), height: px(24) }
            Children [ {pips} ]
            --
            @step_button(stat, 1)
            --
            Node { width: px(104), flex_shrink: 0.0 }
            Children [ @garage_line(GarageText::Effect(stat), 5, 13.0, CarbonTextTone::Muted) ]
        ]
    }
}

/// One level of a stat's bar, with room round it to click.
fn pip(stat: Stat, level: u8) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: percent(100),
            border: UiRect::axes(px(1), px(5)),
            border_radius: BorderRadius::all(px(4)),
        }
        BackgroundColor(Color::NONE)
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().panel)))
        StatPip { stat, level }
        EntityCursor::System(SystemCursorIcon::Pointer)
        on(pick_level)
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
