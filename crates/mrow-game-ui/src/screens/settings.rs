//! Settings: one set of controls shown as a window in game (from the game
//! menu, `UiLayer::Settings`) and as a screen from the main menu
//! (`AppState::Settings`), split into tabs (`SettingsTab`). Changes apply at once and are saved
//! (`gameplay::preferences`). Restoring the defaults asks for confirmation.

use bevy::{
    feathers::controls::FeathersSlider,
    prelude::*,
    ui_widgets::{Activate, SliderPrecision, SliderStep, ValueChange},
};
use mrow_ui::{
    CarbonButtonTone, CarbonDropdownChanged, CarbonStrings, CarbonTab, PageTab, WindowSize,
    WindowSpec, action_button, dropdown, screen_tab, set_display, window_actions,
    window_columns_scrolling, window_section,
};

use crate::{
    components::{LanguageDropdown, UiScaleSlider},
    confirm::{ConfirmButton, confirm_activation, confirm_button},
    strings::select_language_at,
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    settings::{PlayerSettings, UI_SCALE_RANGE},
    ui_stack::{UiLayer, UiStack},
};

use super::{
    page_tabs::page_hints,
    setting_controls::{
        ChoiceSetting, NumberSetting, ToggleSetting, choice_setting, number_setting,
        round_decimals, setting_row, toggle_setting,
    },
    window::{app_window, game_window},
};

fn spec() -> WindowSpec {
    WindowSpec::new("settings.title", WindowSize::Sheet).closable()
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
    Display,
    Graphics,
    Audio,
    Camera,
    Controls,
}

impl SettingsTab {
    const ALL: [Self; 6] = [
        Self::General,
        Self::Display,
        Self::Graphics,
        Self::Audio,
        Self::Camera,
        Self::Controls,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::General => "settings.tab.general",
            Self::Display => "settings.tab.display",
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

/// Px of the tabs at the left, and that the settings beside them grow to.
const RAIL: f32 = 210.0;
const PAGE: f32 = 860.0;

fn settings_contents() -> impl SceneList {
    let tabs: Vec<_> = SettingsTab::ALL.into_iter().map(tab_button).collect();
    let rail = bsn_list! {
        {tabs}
        --
        @page_hints()
    };
    bsn_list! {
        @window_columns_scrolling(RAIL, rail, pages())
        --
        @window_actions(bsn_list! {
            @confirm_button("settings.restore", "settings.restore_confirm", CarbonButtonTone::Ghost)
            on(restore_defaults)
        })
    }
}

fn pages() -> impl SceneList {
    bsn_list! {
            @page(SettingsTab::General, bsn_list! {
                @language_setting()
                --
                @choice_setting(ChoiceSetting::Pronouns)
                --
                @toggle_setting(ToggleSetting::MilesPerHour)
                --
                @toggle_setting(ToggleSetting::ShowHud)
                --
                @ui_scale_setting()
            })
            --
            @page(SettingsTab::Display, bsn_list! {
                @toggle_setting(ToggleSetting::Fullscreen)
                --
                @toggle_setting(ToggleSetting::Vsync)
                --
                @number_setting(NumberSetting::Brightness)
                --
                @number_setting(NumberSetting::Gamma)
                --
                @number_setting(NumberSetting::Contrast)
                --
                @number_setting(NumberSetting::Saturation)
                --
                @number_setting(NumberSetting::RenderScale)
                --
                @number_setting(NumberSetting::Sharpening)
                --
                @number_setting(NumberSetting::MotionBlur)
                --
                @number_setting(NumberSetting::HitFlash)
                --
                @toggle_setting(ToggleSetting::Raindrops)
            })
            --
            @page(SettingsTab::Graphics, bsn_list! {
                @choice_setting(ChoiceSetting::Preset)
                --
                @choice_setting(ChoiceSetting::AntiAliasing)
                --
                @choice_setting(ChoiceSetting::AmbientOcclusion)
                --
                @choice_setting(ChoiceSetting::Shadows)
                --
                @choice_setting(ChoiceSetting::Reflections)
                --
                @toggle_setting(ToggleSetting::ScreenReflections)
                --
                @number_setting(NumberSetting::ViewDistance)
                --
                @toggle_setting(ToggleSetting::Grass)
                --
                @number_setting(NumberSetting::GrassDistance)
                --
                @number_setting(NumberSetting::GrassDensity)
                --
                @toggle_setting(ToggleSetting::GrassShadows)
                --
                @toggle_setting(ToggleSetting::Bloom)
                --
                @toggle_setting(ToggleSetting::Cinematic)
            })
            --
            @page(SettingsTab::Audio, bsn_list! {
                @number_setting(NumberSetting::Volume)
                --
                @number_setting(NumberSetting::SoundsVolume)
                --
                @number_setting(NumberSetting::MusicVolume)
                --
                @number_setting(NumberSetting::InterfaceVolume)
            })
            --
            @page(SettingsTab::Camera, bsn_list! {
                @number_setting(NumberSetting::FieldOfView)
                --
                @number_setting(NumberSetting::CameraDistance)
                --
                @toggle_setting(ToggleSetting::CameraFollow)
                --
                @toggle_setting(ToggleSetting::AimToggle)
            })
            --
            @page(SettingsTab::Controls, bsn_list! {
                @number_setting(NumberSetting::MouseSensitivity)
                --
                @number_setting(NumberSetting::Feedback)
                --
                @toggle_setting(ToggleSetting::AutoAim)
                --
                @toggle_setting(ToggleSetting::ReversePedals)
                --
                @toggle_setting(ToggleSetting::ReverseFeedback)
                --
                @action_button("settings.keybinds", CarbonButtonTone::Secondary)
                on(open_keybinds)
            })
    }
}

fn tab_button(tab: SettingsTab) -> impl Scene {
    bsn! {
        @screen_tab(tab.label(), false)
        Node { width: percent(100), height: px(38), justify_content: JustifyContent::FlexStart }
        PageTab
        template(move |_| Ok(tab))
        on(move |_activate: On<Activate>, mut shown: ResMut<ShownSettings>| {
            shown.set_if_neq(ShownSettings(tab));
        })
    }
}

fn page(tab: SettingsTab, settings: impl SceneList) -> impl Scene {
    bsn! {
        @window_section(settings)
        Node { max_width: px(PAGE), padding: UiRect::left(px(18)) }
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
        set_display(&mut node, display);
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

/// Language of game text, chosen from a dropdown of every language in its own
/// name. The choice is saved in `language.txt`.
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
