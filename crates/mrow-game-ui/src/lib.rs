//! UI plugin composition and system ordering.

mod boss_hud;
mod calls;
mod car_editor;
mod compass;
mod components;
mod confirm;
mod console;
mod flash_hud;
mod forecast;
mod garage;
mod ghost_hud;
mod glossary;
mod gun_building;
mod hud;
mod hud_look;
mod journal;
mod keybinds;
mod minimap;
mod notifications;
mod pad;
mod preview;
mod race_hud;
mod races;
mod saves;
mod screens;
mod shop;
mod sounds;
mod strings;
mod systems;
mod update_mode;
mod utility_hud;
mod way_arrow;
mod weapon_hud;

use bevy::prelude::*;

use mrow_core::{UiSet, state::AppState};
use mrow_gameplay::{GameMode, ui_stack as stack};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((minimap::plugin, way_arrow::plugin))
            .add_observer(sounds::click)
            .init_resource::<bevy::winit::WinitSettings>()
            .add_systems(Startup, screens::window::hold_land)
            .add_systems(Update, screens::window::fit_land.in_set(UiSet::Projection))
            .add_systems(
                Update,
                update_mode::apply_update_mode
                    .in_set(UiSet::Projection)
                    .run_if(update_mode::rate_changed),
            )
            .add_systems(
                PreUpdate,
                pad::press_menu_keys.before(bevy::input::InputSystems),
            )
            .add_systems(
                Update,
                systems::turn_pages
                    .in_set(UiSet::Input)
                    .before(keybinds::capture_pad_binding),
            )
            .add_systems(
                Update,
                (
                    keybinds::sync_action_key_texts,
                    screens::page_tabs::page_hints_projection,
                )
                    .in_set(UiSet::Projection),
            )
            .add_systems(Last, update_mode::hurry_state_change)
            .init_resource::<notifications::NotificationViewModel>()
            .init_resource::<screens::loading::LoadingViewModel>()
            .init_resource::<console::ConsoleInput>()
            .init_resource::<console::ConsoleViewModel>()
            .init_resource::<screens::settings::ShownSettings>()
            .init_resource::<car_editor::CarEditorState>()
            .init_resource::<car_editor::CarEditorViewModel>()
            .init_resource::<garage::GarageViewModel>()
            .init_resource::<garage::ShownPage>()
            .init_resource::<hud::HudViewModel>()
            .init_resource::<boss_hud::BossHudViewModel>()
            .init_resource::<calls::CallViewModel>()
            .init_resource::<compass::CompassViewModel>()
            .init_resource::<flash_hud::FlashViewModel>()
            .init_resource::<ghost_hud::GhostHudViewModel>()
            .init_resource::<race_hud::RaceHudViewModel>()
            .init_resource::<races::RacesViewModel>()
            .init_resource::<gun_building::GunBuildingSelection>()
            .init_resource::<gun_building::GunBuildingViewModel>()
            .init_resource::<shop::ShopViewModel>()
            .init_resource::<forecast::ForecastViewModel>()
            .init_resource::<journal::ShownEntry>()
            .init_resource::<journal::JournalViewModel>()
            .init_resource::<utility_hud::UtilityHudViewModel>()
            .init_resource::<weapon_hud::HitMarker>()
            .init_resource::<weapon_hud::WeaponHudViewModel>()
            .init_resource::<keybinds::KeybindCapture>()
            .init_resource::<keybinds::SlotPressButton>()
            .init_resource::<keybinds::KeybindStatus>()
            .init_resource::<keybinds::KeybindsViewModel>()
            .init_resource::<saves::SaveSlotsViewModel>()
            .init_resource::<saves::SaveRenameState>()
            .add_systems(
                Update,
                (
                    strings::language_dropdown_projection,
                    (
                        screens::setting_controls::setting_controls_projection,
                        screens::setting_controls::number_texts_projection,
                    )
                        .chain(),
                    screens::settings::settings_tabs_projection,
                    screens::modes::update_mode_cards,
                    confirm::confirm_button_projection,
                    systems::apply_ui_scale,
                    systems::cursor_projection,
                )
                    .in_set(UiSet::Projection),
            )
            .add_systems(
                Update,
                (
                    preview::choose_previewed_car,
                    preview::turn_by_itself.run_if(in_state(AppState::RaceSelect)),
                )
                    .in_set(UiSet::Projection),
            )
            // Key names in strings follow the bindings on every screen;
            // projections that render strings run after.
            .add_systems(Update, keybinds::sync_key_arguments.in_set(UiSet::Input))
            .add_systems(
                Startup,
                (
                    screens::reference::scene.spawn(),
                    strings::load_strings,
                    mrow_ui::load_drawings(&[hud_look::ICONS]),
                ),
            )
            .add_systems(Last, strings::save_language)
            .add_systems(OnEnter(AppState::MainMenu), screens::menu::spawn)
            .add_systems(OnEnter(AppState::Welcome), screens::welcome::scene.spawn())
            .add_systems(
                Update,
                screens::welcome::ask_on_first_launch
                    .in_set(UiSet::Input)
                    .run_if(in_state(AppState::MainMenu)),
            )
            .add_systems(
                OnEnter(AppState::Load),
                (
                    screens::saves::load_screen.spawn(),
                    saves::reset_save_rename,
                ),
            )
            .add_systems(
                Update,
                saves::stop_save_rename_on_window_change
                    .in_set(UiSet::Input)
                    .run_if(in_state(AppState::InGame)),
            )
            // Save slot rows exist on the load screen and in game.
            .add_systems(
                Update,
                (
                    saves::sync_save_slots_view_model,
                    saves::save_slots_projection,
                    saves::save_rename_projection,
                    saves::focus_save_rename_field,
                )
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::InGame | AppState::Load)
                    }),
            )
            .add_systems(
                OnEnter(AppState::Settings),
                screens::settings::scene.spawn(),
            )
            .add_systems(OnEnter(AppState::Credits), screens::credits::scene.spawn())
            .add_systems(
                OnEnter(AppState::Garage),
                (
                    garage::reset_page,
                    car_editor::reset_car_editor,
                    screens::garage::spawn,
                ),
            )
            .add_systems(OnEnter(AppState::ModeSelect), screens::modes::scene.spawn())
            .add_systems(OnEnter(AppState::RaceSelect), screens::races::scene.spawn())
            .add_systems(
                Update,
                (races::sync_races_view_model, races::races_projection)
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(in_state(AppState::RaceSelect)),
            )
            .add_systems(
                Update,
                (garage::sync_garage_view_model, garage::garage_projection)
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(in_state(AppState::Garage)),
            )
            // In the garage, and in the vehicle designer's window.
            .add_systems(
                Update,
                (
                    car_editor::track_hovered_card,
                    car_editor::sync_car_editor_view_model,
                    car_editor::car_editor_projection,
                )
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(|mode: Res<GameMode>, state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Garage | AppState::InGame)
                            && mode.has_parts()
                    }),
            )
            .add_systems(
                OnEnter(AppState::Loading),
                (
                    screens::loading::reset_loading_view_model,
                    screens::loading::scene.spawn(),
                ),
            )
            .add_systems(
                OnEnter(AppState::Keybinds),
                screens::keybinds::scene.spawn(),
            )
            .add_systems(OnExit(AppState::Keybinds), keybinds::cancel_capture)
            // The keybinds menu exists in-game (a window) and from the main
            // menu (a screen). Mouse capture runs before game input so a
            // captured button does not also act.
            .add_systems(
                Update,
                (
                    (
                        keybinds::capture_pad_binding,
                        keybinds::capture_mouse_binding,
                    )
                        .chain()
                        .in_set(UiSet::Input),
                    keybinds::sync_keybinds_view_model.in_set(UiSet::Projection),
                )
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::InGame | AppState::Keybinds)
                    }),
            )
            .add_systems(
                Update,
                keybinds::cancel_capture
                    .in_set(UiSet::Input)
                    .run_if(in_state(AppState::InGame))
                    .run_if(|ui: Res<stack::UiStack>| !ui.contains(stack::UiLayer::Keybinds)),
            )
            .add_systems(
                Update,
                (
                    screens::loading::sync_loading_view_model,
                    screens::loading::loading_projection,
                )
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(in_state(AppState::Loading)),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    screens::gameplay::spawn,
                    gun_building::reset_gun_building,
                    car_editor::reset_car_editor,
                    notifications::reset_notifications,
                    saves::reset_save_rename,
                ),
            )
            .add_systems(
                Update,
                systems::go_back_from_app_screen
                    .in_set(UiSet::Input)
                    .after(keybinds::capture_mouse_binding)
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(
                            state.get(),
                            AppState::Settings
                                | AppState::Keybinds
                                | AppState::Load
                                | AppState::Credits
                                | AppState::Garage
                                | AppState::ModeSelect
                                | AppState::RaceSelect
                        )
                    }),
            )
            .add_systems(
                Update,
                (
                    systems::open_wreck_screen,
                    systems::open_race_result,
                    systems::pause_on_focus_loss,
                    systems::handle_ui_input,
                )
                    .chain()
                    .in_set(UiSet::Input)
                    .after(keybinds::capture_mouse_binding)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                systems::ui_scale_slider_projection
                    .in_set(UiSet::Projection)
                    .run_if(in_state(AppState::Settings)),
            )
            .add_systems(
                Update,
                (
                    systems::overlay_visibility_projection,
                    (systems::hud_visibility_projection, hud_look::apply_hud_font),
                    systems::ui_scale_slider_projection,
                    (
                        hud::sync_hud_view_model,
                        hud::hud_projection,
                        race_hud::sync_race_hud_view_model,
                        race_hud::race_hud_projection,
                        minimap::sync_minimap_view_model,
                        minimap::minimap_projection,
                        way_arrow::sync_way_arrow_view_model,
                        way_arrow::way_arrow_projection,
                    )
                        .chain(),
                    (
                        weapon_hud::sync_weapon_hud_view_model,
                        weapon_hud::weapon_hud_projection,
                        boss_hud::sync_boss_hud_view_model,
                        boss_hud::boss_hud_projection,
                        compass::sync_compass_view_model,
                        compass::compass_projection,
                        calls::sync_call_view_model,
                        calls::call_projection,
                        ghost_hud::sync_ghost_hud_view_model,
                        ghost_hud::ghost_hud_projection,
                        flash_hud::sync_flash_view_model,
                        flash_hud::flash_projection,
                    )
                        .chain(),
                    (
                        gun_building::track_hovered_part,
                        gun_building::sync_gun_building_view_model,
                        gun_building::gun_building_projection,
                    )
                        .chain(),
                    (
                        utility_hud::sync_utility_hud_view_model,
                        utility_hud::utility_hud_projection,
                        shop::sync_shop_view_model,
                        shop::shop_projection,
                        forecast::sync_forecast_view_model,
                        forecast::forecast_projection,
                        journal::show_focused_entry,
                        journal::sync_journal_view_model,
                        journal::journal_projection,
                    )
                        .chain(),
                    notifications::collect_notifications,
                    notifications::notification_projection,
                    (
                        console::reset_console_on_open,
                        console::recall_console_line,
                        console::focus_console_field,
                        console::sync_console_view_model,
                        console::console_projection,
                        console::scroll_console_to_end,
                    )
                        .chain(),
                )
                    .chain()
                    .in_set(UiSet::Projection)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::System;

    use super::*;

    /// Initialising a system validates its parameters, which is where Bevy
    /// reports conflicting queries (B0001) that would otherwise panic at run
    /// time.
    fn assert_parameters_are_valid<M>(system: impl IntoSystem<(), (), M>) {
        let mut world = World::new();
        let mut system = IntoSystem::into_system(system);
        system.initialize(&mut world);
    }

    #[test]
    fn projection_systems_have_no_conflicting_queries() {
        assert_parameters_are_valid(hud::hud_projection);
        assert_parameters_are_valid(weapon_hud::weapon_hud_projection);
        assert_parameters_are_valid(boss_hud::boss_hud_projection);
        assert_parameters_are_valid(compass::compass_projection);
        assert_parameters_are_valid(calls::call_projection);
        assert_parameters_are_valid(ghost_hud::ghost_hud_projection);
        assert_parameters_are_valid(flash_hud::flash_projection);
        assert_parameters_are_valid(gun_building::gun_building_projection);
        assert_parameters_are_valid(utility_hud::utility_hud_projection);
        assert_parameters_are_valid(shop::shop_projection);
        assert_parameters_are_valid(screens::setting_controls::setting_controls_projection);
        assert_parameters_are_valid(screens::settings::settings_tabs_projection);
        assert_parameters_are_valid(garage::garage_projection);
        assert_parameters_are_valid(car_editor::car_editor_projection);
        assert_parameters_are_valid(journal::journal_projection);
        assert_parameters_are_valid(systems::hud_visibility_projection);
        assert_parameters_are_valid(races::races_projection);
        assert_parameters_are_valid(race_hud::race_hud_projection);
        assert_parameters_are_valid(minimap::minimap_projection);
        assert_parameters_are_valid(way_arrow::way_arrow_projection);
        assert_parameters_are_valid(systems::ui_scale_slider_projection);
        assert_parameters_are_valid(notifications::notification_projection);
        assert_parameters_are_valid(screens::loading::loading_projection);
        assert_parameters_are_valid(console::focus_console_field);
        assert_parameters_are_valid(saves::save_slots_projection);
        assert_parameters_are_valid(keybinds::sync_keybinds_view_model);
        assert_parameters_are_valid(keybinds::capture_mouse_binding);
        assert_parameters_are_valid(pad::press_menu_keys);
    }
}
