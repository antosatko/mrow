//! Settings: one set of controls shown as a window in game (from the game
//! menu, `UiLayer::Settings`) and as a screen from the main menu
//! (`AppState::Settings`), split into tabs (`SettingsTab`). Changes apply at once and are saved
//! (`gameplay::preferences`). Restoring the defaults asks for confirmation.

use bevy::{
    feathers::controls::{
        FeathersCheckbox, FeathersNumberInput, FeathersSlider, HardLimit, NumberInputPrecision,
        NumberInputStep, NumberInputValue,
    },
    feathers::display::label,
    prelude::*,
    ui::Checked,
    ui_widgets::{Activate, SliderPrecision, SliderStep, ValueChange},
};
use mrow_ui::{
    CarbonButtonTone, CarbonDropdown, CarbonDropdownChanged, CarbonReference, CarbonStrings,
    CarbonTab, CarbonText, WindowSize, WindowSpec, action_button, dropdown, screen_tab,
    screen_tabs, tip_marker, window_actions, window_section,
};

use crate::{
    components::{
        LanguageDropdown, PlayerSettingControl, PlayerSettingToggle, PronounsDropdown,
        UiScaleSlider,
    },
    confirm::{ConfirmButton, confirm_activation, confirm_button},
    strings::select_language_at,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    settings::{
        CAMERA_DISTANCE_RANGE, MOUSE_SENSITIVITY_RANGE, PlayerSettings, Pronouns, SpeedUnit,
        UI_SCALE_RANGE, VIEW_DISTANCE_RANGE, VOLUME_RANGE,
    },
    ui_stack::{UiLayer, UiStack},
};

use super::window::{app_window, game_window};

fn spec() -> WindowSpec {
    WindowSpec::new("settings.title", WindowSize::Medium)
        .with_help("settings.title", "settings.help")
        .closable()
}

/// The Settings screen reached from the main menu.
pub(crate) fn scene() -> impl SceneList {
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::Settings)
        --
        @app_window(AppState::Settings, AppState::MainMenu, spec(), settings_contents())
    }
}

/// The Settings window in game, opened from the game menu.
pub(crate) fn settings_panel() -> impl Scene {
    bsn! {
        @game_window(32, UiLayer::Settings, spec(), settings_contents())
    }
}

/// The page shown. Kept while the game runs, so coming back from the
/// keybinds returns to Controls.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShownSettings(SettingsTab);

/// The pages of the window, and the tab button that shows each.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Graphics,
    Audio,
    Camera,
    Controls,
}

impl SettingsTab {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Graphics,
        Self::Audio,
        Self::Camera,
        Self::Controls,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::General => "settings.tab.general",
            Self::Graphics => "settings.tab.graphics",
            Self::Audio => "settings.tab.audio",
            Self::Camera => "settings.tab.camera",
            Self::Controls => "settings.tab.controls",
        }
    }
}

/// The settings shown while this tab is selected.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct SettingsPage(SettingsTab);

/// Height kept for the settings, so the window does not resize between tabs.
const PAGE_HEIGHT: f32 = 170.0;

fn settings_contents() -> impl SceneList {
    let defaults = PlayerSettings::default();
    let tabs: Vec<_> = SettingsTab::ALL.into_iter().map(tab_button).collect();
    bsn_list! {
        @screen_tabs()
        Children [ {tabs} ]
        --
        Node {
            width: percent(100),
            min_height: px(PAGE_HEIGHT),
            flex_direction: FlexDirection::Column,
        }
        Children [
            @page(SettingsTab::General, bsn_list! {
                @language_setting()
                --
                @pronouns_setting()
                --
                @player_toggle_setting(
                    PlayerSettingToggle::MilesPerHour,
                    "settings.mph",
                    "settings.mph_tip"
                )
            })
            --
            @page(SettingsTab::Graphics, bsn_list! {
                @ui_scale_setting()
                --
                @player_setting_control(
                    "settings.view_distance",
                    "settings.view_distance_tip",
                    PlayerSettingControl::ViewDistance,
                    defaults.view_distance as f32,
                    *VIEW_DISTANCE_RANGE.start() as f32,
                    *VIEW_DISTANCE_RANGE.end() as f32,
                    1.0,
                    0
                )
            })
            --
            @page(SettingsTab::Audio, bsn_list! {
                @player_setting_control(
                    "settings.volume",
                    "settings.volume_tip",
                    PlayerSettingControl::Volume,
                    defaults.volume,
                    *VOLUME_RANGE.start(),
                    *VOLUME_RANGE.end(),
                    5.0,
                    0
                )
            })
            --
            @page(SettingsTab::Camera, bsn_list! {
                @player_setting_control(
                    "settings.camera_distance",
                    "settings.camera_distance_tip",
                    PlayerSettingControl::CameraDistance,
                    defaults.camera_distance,
                    *CAMERA_DISTANCE_RANGE.start(),
                    *CAMERA_DISTANCE_RANGE.end(),
                    0.5,
                    CAMERA_DISTANCE_DECIMALS
                )
                --
                @player_toggle_setting(
                    PlayerSettingToggle::CameraFollow,
                    "settings.camera_follow",
                    "settings.camera_follow_tip"
                )
            })
            --
            @page(SettingsTab::Controls, bsn_list! {
                @player_setting_control(
                    "settings.mouse_sensitivity",
                    "settings.mouse_sensitivity_tip",
                    PlayerSettingControl::MouseSensitivity,
                    defaults.mouse_sensitivity,
                    *MOUSE_SENSITIVITY_RANGE.start(),
                    *MOUSE_SENSITIVITY_RANGE.end(),
                    0.1,
                    CAMERA_DISTANCE_DECIMALS
                )
                --
                @action_button("settings.keybinds", CarbonButtonTone::Secondary)
                on(open_keybinds)
            })
        ]
        --
        @window_actions(bsn_list! {
            @confirm_button("settings.restore", "settings.restore_confirm", CarbonButtonTone::Ghost)
            on(restore_defaults)
        })
    }
}

fn tab_button(tab: SettingsTab) -> impl Scene {
    bsn! {
        @screen_tab(tab.label(), false)
        template(move |_| Ok(tab))
        on(move |_activate: On<Activate>, mut shown: ResMut<ShownSettings>| {
            shown.set_if_neq(ShownSettings(tab));
        })
    }
}

fn page(tab: SettingsTab, settings: impl SceneList) -> impl Scene {
    bsn! {
        @window_section(settings)
        template(move |_| Ok(SettingsPage(tab)))
    }
}

/// Highlights the selected tab and shows its page. Pages not shown are also
/// hidden, not only left out of the layout, so the keyboard skips them.
pub(crate) fn settings_tabs_projection(
    shown: Res<ShownSettings>,
    added: Query<(), Added<SettingsPage>>,
    mut tabs: Query<(&SettingsTab, &mut CarbonTab)>,
    mut pages: Query<(&SettingsPage, &mut Node, &mut Visibility)>,
) {
    if !shown.is_changed() && added.is_empty() {
        return;
    }
    for (tab, mut state) in &mut tabs {
        state.set_if_neq(CarbonTab {
            selected: *tab == shown.0,
        });
    }
    for (page, mut node, mut visibility) in &mut pages {
        let (display, visible) = if page.0 == shown.0 {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(visible);
    }
}

/// Keybinds is a window over the game, or its own screen from the main menu.
fn open_keybinds(
    _activate: On<Activate>,
    state: Res<State<AppState>>,
    mut ui: ResMut<UiStack>,
    mut next: ResMut<NextState<AppState>>,
) {
    if *state.get() == AppState::InGame {
        ui.push(UiLayer::Keybinds);
    } else {
        next.set(AppState::Keybinds);
    }
}

fn restore_defaults(
    activate: On<Activate>,
    mut confirms: Query<&mut ConfirmButton>,
    mut settings: ResMut<PlayerSettings>,
) {
    if confirm_activation(&mut confirms, activate.entity) {
        // Pronouns are who the player is, not a preference to reset.
        *settings = PlayerSettings {
            pronouns: settings.pronouns,
            ..default()
        };
    }
}

/// Languages the Language dropdown can list: English plus the translations
/// in `assets/strings/`.
const LANGUAGE_SLOTS: usize = 8;

/// A setting's name (with its tip) in a fixed-width column, then its control.
fn setting_row(title: &'static str, description: &'static str, control: impl Scene) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(14),
            row_gap: px(6),
        }
        Children [
            Node { width: px(250), min_width: px(170) }
            Children [ @tipped_label(title, description) ]
            --
            @{control}
        ]
    }
}

/// Language of game text, chosen from a dropdown of every language in its own
/// name. The choice is saved in `language.txt`.
/// How the game refers to the player, first asked on the welcome screen.
fn pronouns_setting() -> impl Scene {
    setting_row(
        "settings.pronouns",
        "settings.pronouns_tip",
        bsn! {
            @dropdown(Pronouns::ALL.len())
            PronounsDropdown
            on(|change: On<CarbonDropdownChanged>, mut settings: ResMut<PlayerSettings>| {
                let pronouns = Pronouns::ALL.get(change.index).copied();
                if pronouns.is_some() && settings.pronouns != pronouns {
                    settings.pronouns = pronouns;
                }
            })
        },
    )
}

/// The Pronouns dropdown's options, in `Pronouns::ALL` order, and the
/// current choice.
pub(crate) fn pronouns_dropdown_projection(
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
    added: Query<(), Added<PronounsDropdown>>,
    mut dropdowns: Query<&mut CarbonDropdown, With<PronounsDropdown>>,
) {
    if !settings.is_changed() && !strings.is_changed() && added.is_empty() {
        return;
    }
    let next = CarbonDropdown {
        options: Pronouns::ALL
            .iter()
            .map(|pronouns| strings.plain(pronouns_label(*pronouns), &[]))
            .collect(),
        selected: Pronouns::ALL
            .iter()
            .position(|pronouns| Some(*pronouns) == settings.pronouns),
    };
    for mut dropdown in &mut dropdowns {
        dropdown.set_if_neq(next.clone());
    }
}

pub(crate) const fn pronouns_label(pronouns: Pronouns) -> &'static str {
    match pronouns {
        Pronouns::He => "settings.pronouns_option.he",
        Pronouns::She => "settings.pronouns_option.she",
        Pronouns::They => "settings.pronouns_option.they",
    }
}

fn language_setting() -> impl Scene {
    setting_row(
        "settings.language",
        "settings.language_tip",
        bsn! {
            @dropdown(LANGUAGE_SLOTS)
            LanguageDropdown
            on(|change: On<CarbonDropdownChanged>, mut strings: ResMut<CarbonStrings>| {
                select_language_at(&mut strings, change.index);
            })
        },
    )
}

/// Decimal places the camera distance input shows and stores.
const CAMERA_DISTANCE_DECIMALS: i32 = 1;

/// Rounds a setting to `decimals` places, so f32 artefacts such as
/// `1.1500001` or `114.99999` never reach the screen or `settings.txt`.
pub(crate) fn round_decimals(value: f32, decimals: i32) -> f32 {
    let factor = 10f32.powi(decimals);
    (value * factor).round() / factor
}

/// The camera distance as the settings window shows it.
pub(crate) fn displayed_camera_distance(value: f32) -> f32 {
    round_decimals(value, CAMERA_DISTANCE_DECIMALS)
}

/// The UI scale slider's value, in whole percent.
pub(crate) fn displayed_ui_scale_percent(scale: f32) -> f32 {
    (scale * 100.0).round()
}

/// Percent steps of the UI scale slider.
const UI_SCALE_STEP_PERCENT: f32 = 5.0;

/// The size of the interface in percent. `apply_ui_scale` applies it once
/// the mouse is released, so the slider does not move under the pointer
/// while it is dragged.
fn ui_scale_setting() -> impl Scene {
    let min = UI_SCALE_RANGE.start() * 100.0;
    let max = UI_SCALE_RANGE.end() * 100.0;
    setting_row(
        "settings.ui_scale",
        "settings.ui_scale_tip",
        bsn! {
            @FeathersSlider { @min: min, @max: max }
            SliderStep(UI_SCALE_STEP_PERCENT)
            SliderPrecision(0)
            UiScaleSlider
            Node { flex_grow: 1.0, min_width: px(140) }
            on(ui_scale_changed)
        },
    )
}

fn ui_scale_changed(event: On<ValueChange<f32>>, mut settings: ResMut<PlayerSettings>) {
    if !event.value.is_finite() {
        return;
    }
    let step = UI_SCALE_STEP_PERCENT;
    let percent = (event.value / step).round() * step;
    let scale =
        round_decimals(percent / 100.0, 2).clamp(*UI_SCALE_RANGE.start(), *UI_SCALE_RANGE.end());
    if settings.ui_scale != scale {
        settings.ui_scale = scale;
    }
}

#[allow(clippy::too_many_arguments)]
fn player_setting_control(
    title: &'static str,
    description: &'static str,
    control: PlayerSettingControl,
    value: f32,
    min: f32,
    max: f32,
    step: f64,
    precision: i32,
) -> impl Scene {
    setting_row(
        title,
        description,
        bsn! {
            @FeathersNumberInput
            template(move |_| Ok(control))
            NumberInputValue::F32(value)
            HardLimit::f32(min..=max)
            NumberInputStep(step)
            NumberInputPrecision(precision)
            Node { flex_grow: 1.0, min_width: px(140) }
            on(player_setting_value_changed)
        },
    )
}

/// A checkbox bound to one boolean `PlayerSettings` field. It starts checked;
/// `player_settings_projection` corrects it from the settings when spawned.
fn player_toggle_setting(
    toggle: PlayerSettingToggle,
    title: &'static str,
    description: &'static str,
) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(14),
        }
        Children [
            @FeathersCheckbox
            template(move |_| Ok(toggle))
            Checked
            on(player_setting_toggle_changed)
            --
            Node { flex_grow: 1.0 }
            Children [ @tipped_label(title, description) ]
        ]
    }
}

fn player_setting_toggle_changed(
    event: On<ValueChange<bool>>,
    controls: Query<&PlayerSettingToggle, With<FeathersCheckbox>>,
    mut settings: ResMut<PlayerSettings>,
) {
    let Ok(control) = controls.get(event.source) else {
        return;
    };
    match control {
        PlayerSettingToggle::MilesPerHour => {
            settings.speed_unit = if event.value {
                SpeedUnit::MilesPerHour
            } else {
                SpeedUnit::KilometresPerHour
            };
        }
        PlayerSettingToggle::CameraFollow => settings.camera_follow = event.value,
    }
}

fn player_setting_value_changed(
    event: On<ValueChange<f32>>,
    controls: Query<&PlayerSettingControl, With<FeathersNumberInput>>,
    mut settings: ResMut<PlayerSettings>,
) {
    if !event.value.is_finite() {
        return;
    }
    let Ok(control) = controls.get(event.source) else {
        return;
    };
    match control {
        PlayerSettingControl::CameraDistance => {
            settings.camera_distance = displayed_camera_distance(event.value)
                .clamp(*CAMERA_DISTANCE_RANGE.start(), *CAMERA_DISTANCE_RANGE.end());
        }
        PlayerSettingControl::MouseSensitivity => {
            settings.mouse_sensitivity = displayed_camera_distance(event.value).clamp(
                *MOUSE_SENSITIVITY_RANGE.start(),
                *MOUSE_SENSITIVITY_RANGE.end(),
            );
        }
        PlayerSettingControl::Volume => {
            settings.volume = event
                .value
                .round()
                .clamp(*VOLUME_RANGE.start(), *VOLUME_RANGE.end());
        }
        PlayerSettingControl::ViewDistance => {
            settings.view_distance = (event.value.round() as u32)
                .clamp(*VIEW_DISTANCE_RANGE.start(), *VIEW_DISTANCE_RANGE.end());
        }
    }
}

/// A setting or parameter name with its explanation behind a `tip_marker`
/// instead of a caption underneath.
pub(crate) fn tipped_label(title: &'static str, description: &'static str) -> impl Scene {
    bsn! {
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(7),
        }
        Children [
            @label("")
            CarbonText(title)
            --
            @tip_marker(CarbonReference::tip(title, description))
        ]
    }
}
