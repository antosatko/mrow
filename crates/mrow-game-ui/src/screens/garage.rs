//! BSN scene for the garage: pick a vehicle, spend its upgrade points with a
//! slider per stat (spanning the vehicle's range) or its −/+ buttons, pick
//! the turret for the first weapon mount, read the characteristics, and
//! start a drive.

use bevy::{
    feathers::controls::FeathersSlider,
    prelude::*,
    ui_widgets::{SliderPrecision, SliderStep},
};
use mrow_ui::{
    CarbonButtonTone, CarbonText, CarbonTheme, WindowSize, WindowSpec, action_button, muted_text,
    screen_tab, screen_tabs, section_header, window_actions, window_summary,
};

use crate::garage::{
    GarageText, ModelDescription, ModelTab, StatButton, StatSlider, TurretDescription, TurretTab,
    UtilityTab, change_stat, choose_model, choose_turret, choose_utility, model_label, slide_stat,
    start_drive, stat_label, turret_label, utility_label,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    utilities::Utility,
    vehicle::{MAX_LEVEL, Stat, VehicleModel},
    weapons::TurretKind,
};

use super::window::app_window;

pub(crate) fn scene() -> impl SceneList {
    let spec = WindowSpec::new("garage.title", WindowSize::Medium)
        .with_help("garage.title", "garage.help")
        .closable();
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Garage)
        --
        @app_window(AppState::Garage, AppState::MainMenu, spec, contents())
    }
}

fn contents() -> impl SceneList {
    let utilities: Vec<_> = Utility::ALL.into_iter().map(utility_tab).collect();
    bsn_list! {
        @screen_tabs()
        Children [
            @model_tab(VehicleModel::Hatchback)
            --
            @model_tab(VehicleModel::Rally)
            --
            @model_tab(VehicleModel::Truck)
        ]
        --
        @muted_text("garage.description.hatchback", 13.0)
        ModelDescription
        --
        @section_header("garage.upgrades")
        --
        @garage_text(GarageText::Points, 13.0)
        --
        @stat_row(Stat::Power)
        --
        @stat_row(Stat::TopSpeed)
        --
        @stat_row(Stat::Grip)
        --
        @stat_row(Stat::Handling)
        --
        @stat_row(Stat::Armor)
        --
        @stat_row(Stat::Energy)
        --
        @stat_row(Stat::Gunnery)
        --
        @section_header("garage.weapon")
        --
        @screen_tabs()
        Children [
            @turret_tab(TurretKind::MachineGun)
            --
            @turret_tab(TurretKind::Cannon)
            --
            @turret_tab(TurretKind::Scattergun)
            --
            @turret_tab(TurretKind::Railgun)
            --
            @turret_tab(TurretKind::Mortar)
        ]
        --
        @muted_text("garage.turret_description.machine-gun", 13.0)
        TurretDescription
        --
        @garage_text(GarageText::Turret, 13.0)
        --
        @muted_text("garage.weapon_help", 12.0)
        --
        @section_header("garage.utility")
        --
        @screen_tabs()
        Children [ {utilities} ]
        --
        @garage_text(GarageText::Utility, 13.0)
        --
        @muted_text("garage.utility_help", 12.0)
        --
        @section_header("garage.characteristics")
        --
        @window_summary(bsn_list! {
            @garage_text(GarageText::TopSpeed, 13.0)
            --
            @garage_text(GarageText::Mass, 13.0)
            --
            @garage_text(GarageText::Durability, 13.0)
            --
            @garage_text(GarageText::Reactor, 13.0)
            --
            @garage_text(GarageText::Traverse, 13.0)
        })
        --
        @window_actions(bsn_list! {
            @action_button("garage.start", CarbonButtonTone::Primary)
            on(start_drive)
        })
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
