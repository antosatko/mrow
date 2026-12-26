//! The controls the Settings window is made of, each bound to a value of
//! `PlayerSettings`: number inputs, checkboxes and dropdowns, with their
//! observers and the projection that keeps them in step.

use std::ops::RangeInclusive;

use bevy::{
    feathers::{
        controls::{
            FeathersCheckbox, FeathersNumberInput, HardLimit, NumberInputPrecision,
            NumberInputStep, NumberInputValue,
        },
        display::label,
    },
    input_focus::InputFocus,
    prelude::*,
    text::{EditableText, TextEdit},
    ui::Checked,
    ui_widgets::ValueChange,
};
use mrow_ui::{
    CarbonDropdown, CarbonDropdownChanged, CarbonReference, CarbonStrings, CarbonText, dropdown,
    tip_marker,
};

use mrow_gameplay::{
    graphics::{
        AntiAliasing, BRIGHTNESS_RANGE, CONTRAST_RANGE, FIELD_OF_VIEW_RANGE, GAMMA_RANGE,
        GRASS_DENSITY_RANGE, GRASS_DISTANCE_RANGE, MOTION_BLUR_RANGE, Preset, Quality,
        RENDER_SCALE_RANGE, SATURATION_RANGE, SHARPENING_RANGE, VIEW_DISTANCE_RANGE,
    },
    settings::{
        CAMERA_DISTANCE_RANGE, MOUSE_SENSITIVITY_RANGE, PlayerSettings, Pronouns, SpeedUnit,
        VOLUME_RANGE,
    },
};

/// A number input.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NumberSetting {
    #[default]
    CameraDistance,
    MouseSensitivity,
    Feedback,
    Volume,
    SoundsVolume,
    MusicVolume,
    InterfaceVolume,
    ViewDistance,
    GrassDistance,
    GrassDensity,
    RenderScale,
    Sharpening,
    MotionBlur,
    FieldOfView,
    Brightness,
    Gamma,
    Contrast,
    Saturation,
}

impl NumberSetting {
    /// The name and tip.
    const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::CameraDistance => ("settings.camera_distance", "settings.camera_distance_tip"),
            Self::MouseSensitivity => (
                "settings.mouse_sensitivity",
                "settings.mouse_sensitivity_tip",
            ),
            Self::Feedback => ("settings.feedback", "settings.feedback_tip"),
            Self::Volume => ("settings.volume", "settings.volume_tip"),
            Self::SoundsVolume => ("settings.sounds_volume", "settings.sounds_volume_tip"),
            Self::MusicVolume => ("settings.music_volume", "settings.music_volume_tip"),
            Self::InterfaceVolume => ("settings.interface_volume", "settings.interface_volume_tip"),
            Self::ViewDistance => ("settings.view_distance", "settings.view_distance_tip"),
            Self::GrassDistance => ("settings.grass_distance", "settings.grass_distance_tip"),
            Self::GrassDensity => ("settings.grass_density", "settings.grass_density_tip"),
            Self::RenderScale => ("settings.render_scale", "settings.render_scale_tip"),
            Self::Sharpening => ("settings.sharpening", "settings.sharpening_tip"),
            Self::MotionBlur => ("settings.motion_blur", "settings.motion_blur_tip"),
            Self::FieldOfView => ("settings.field_of_view", "settings.field_of_view_tip"),
            Self::Brightness => ("settings.brightness", "settings.brightness_tip"),
            Self::Gamma => ("settings.gamma", "settings.gamma_tip"),
            Self::Contrast => ("settings.contrast", "settings.contrast_tip"),
            Self::Saturation => ("settings.saturation", "settings.saturation_tip"),
        }
    }

    /// The range, the step, and the decimal places shown and stored.
    const fn range(self) -> (RangeInclusive<f32>, f64, i32) {
        match self {
            Self::CameraDistance => (CAMERA_DISTANCE_RANGE, 0.5, 1),
            Self::MouseSensitivity => (MOUSE_SENSITIVITY_RANGE, 0.1, 1),
            Self::Feedback
            | Self::Volume
            | Self::SoundsVolume
            | Self::MusicVolume
            | Self::InterfaceVolume => (VOLUME_RANGE, 5.0, 0),
            Self::ViewDistance => (VIEW_DISTANCE_RANGE, 1.0, 0),
            Self::GrassDistance => (GRASS_DISTANCE_RANGE, 25.0, 0),
            Self::GrassDensity => (GRASS_DENSITY_RANGE, 10.0, 0),
            Self::RenderScale => (RENDER_SCALE_RANGE, 5.0, 0),
            Self::Sharpening => (SHARPENING_RANGE, 10.0, 0),
            Self::MotionBlur => (MOTION_BLUR_RANGE, 10.0, 0),
            Self::FieldOfView => (FIELD_OF_VIEW_RANGE, 1.0, 0),
            Self::Brightness => (BRIGHTNESS_RANGE, 5.0, 0),
            Self::Gamma => (GAMMA_RANGE, 5.0, 0),
            Self::Contrast => (CONTRAST_RANGE, 5.0, 0),
            Self::Saturation => (SATURATION_RANGE, 5.0, 0),
        }
    }

    /// Changes the value by one step up or down.
    pub(crate) fn step(self, settings: &mut PlayerSettings, up: bool) {
        let (range, step, decimals) = self.range();
        let step = if up { step } else { -step } as f32;
        let value = self.of(settings);
        *value = round_decimals(
            (*value + step).clamp(*range.start(), *range.end()),
            decimals,
        );
    }

    fn of(self, settings: &mut PlayerSettings) -> &mut f32 {
        let graphics = &mut settings.graphics;
        match self {
            Self::CameraDistance => &mut settings.camera_distance,
            Self::MouseSensitivity => &mut settings.mouse_sensitivity,
            Self::Feedback => &mut settings.feedback,
            Self::Volume => &mut settings.volume,
            Self::SoundsVolume => &mut settings.sounds_volume,
            Self::MusicVolume => &mut settings.music_volume,
            Self::InterfaceVolume => &mut settings.interface_volume,
            Self::ViewDistance => &mut graphics.view_distance,
            Self::GrassDistance => &mut graphics.grass_distance,
            Self::GrassDensity => &mut graphics.grass_density,
            Self::RenderScale => &mut graphics.render_scale,
            Self::Sharpening => &mut graphics.sharpening,
            Self::MotionBlur => &mut graphics.motion_blur,
            Self::FieldOfView => &mut graphics.field_of_view,
            Self::Brightness => &mut graphics.brightness,
            Self::Gamma => &mut graphics.gamma,
            Self::Contrast => &mut graphics.contrast,
            Self::Saturation => &mut graphics.saturation,
        }
    }
}

/// A checkbox.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToggleSetting {
    #[default]
    MilesPerHour,
    ShowHud,
    CameraFollow,
    AimToggle,
    AutoAim,
    ReverseFeedback,
    ReversePedals,
    ScreenReflections,
    Bloom,
    Grass,
    GrassShadows,
    Cinematic,
    Raindrops,
    Fullscreen,
    Vsync,
}

impl ToggleSetting {
    const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::MilesPerHour => ("settings.mph", "settings.mph_tip"),
            Self::ShowHud => ("settings.show_hud", "settings.show_hud_tip"),
            Self::CameraFollow => ("settings.camera_follow", "settings.camera_follow_tip"),
            Self::AimToggle => ("settings.aim_toggle", "settings.aim_toggle_tip"),
            Self::AutoAim => ("settings.auto_aim", "settings.auto_aim_tip"),
            Self::ReverseFeedback => ("settings.reverse_feedback", "settings.reverse_feedback_tip"),
            Self::ReversePedals => ("settings.reverse_pedals", "settings.reverse_pedals_tip"),
            Self::ScreenReflections => (
                "settings.screen_reflections",
                "settings.screen_reflections_tip",
            ),
            Self::Bloom => ("settings.bloom", "settings.bloom_tip"),
            Self::Grass => ("settings.grass", "settings.grass_tip"),
            Self::GrassShadows => ("settings.grass_shadows", "settings.grass_shadows_tip"),
            Self::Cinematic => ("settings.cinematic", "settings.cinematic_tip"),
            Self::Raindrops => ("settings.raindrops", "settings.raindrops_tip"),
            Self::Fullscreen => ("settings.fullscreen", "settings.fullscreen_tip"),
            Self::Vsync => ("settings.vsync", "settings.vsync_tip"),
        }
    }

    fn get(self, settings: &PlayerSettings) -> bool {
        let graphics = &settings.graphics;
        match self {
            Self::MilesPerHour => settings.speed_unit == SpeedUnit::MilesPerHour,
            Self::ShowHud => settings.show_hud,
            Self::CameraFollow => settings.camera_follow,
            Self::AimToggle => settings.aim_toggle,
            Self::AutoAim => settings.auto_aim,
            Self::ReverseFeedback => settings.reverse_feedback,
            Self::ReversePedals => settings.reverse_pedals,
            Self::ScreenReflections => graphics.screen_reflections,
            Self::Bloom => graphics.bloom,
            Self::Grass => graphics.grass,
            Self::GrassShadows => graphics.grass_shadows,
            Self::Cinematic => graphics.cinematic,
            Self::Raindrops => graphics.raindrops,
            Self::Fullscreen => graphics.fullscreen,
            Self::Vsync => graphics.vsync,
        }
    }

    fn set(self, settings: &mut PlayerSettings, on: bool) {
        let graphics = &mut settings.graphics;
        match self {
            Self::MilesPerHour => {
                settings.speed_unit = if on {
                    SpeedUnit::MilesPerHour
                } else {
                    SpeedUnit::KilometresPerHour
                };
            }
            Self::ShowHud => settings.show_hud = on,
            Self::CameraFollow => settings.camera_follow = on,
            Self::AimToggle => settings.aim_toggle = on,
            Self::AutoAim => settings.auto_aim = on,
            Self::ReverseFeedback => settings.reverse_feedback = on,
            Self::ReversePedals => settings.reverse_pedals = on,
            Self::ScreenReflections => graphics.screen_reflections = on,
            Self::Bloom => graphics.bloom = on,
            Self::Grass => graphics.grass = on,
            Self::GrassShadows => graphics.grass_shadows = on,
            Self::Cinematic => graphics.cinematic = on,
            Self::Raindrops => graphics.raindrops = on,
            Self::Fullscreen => graphics.fullscreen = on,
            Self::Vsync => graphics.vsync = on,
        }
    }
}

/// A dropdown.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceSetting {
    /// How the game refers to the player, first asked on the welcome screen.
    #[default]
    Pronouns,
    Preset,
    AntiAliasing,
    AmbientOcclusion,
    Shadows,
    Reflections,
}

impl ChoiceSetting {
    const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::Pronouns => ("settings.pronouns", "settings.pronouns_tip"),
            Self::Preset => ("settings.preset", "settings.preset_tip"),
            Self::AntiAliasing => ("settings.antialiasing", "settings.antialiasing_tip"),
            Self::AmbientOcclusion => (
                "settings.ambient_occlusion",
                "settings.ambient_occlusion_tip",
            ),
            Self::Shadows => ("settings.shadows", "settings.shadows_tip"),
            Self::Reflections => ("settings.reflections", "settings.reflections_tip"),
        }
    }

    /// The strings key of each option.
    fn options(self) -> Vec<&'static str> {
        match self {
            Self::Pronouns => Pronouns::ALL.map(pronouns_label).to_vec(),
            Self::Preset => {
                let mut options = Preset::ALL.map(preset_label).to_vec();
                options.push("settings.preset_option.custom");
                options
            }
            Self::AntiAliasing => AntiAliasing::ALL.map(antialiasing_label).to_vec(),
            Self::AmbientOcclusion | Self::Shadows => Quality::ALL.map(quality_label).to_vec(),
            Self::Reflections => Quality::ON.map(quality_label).to_vec(),
        }
    }

    fn selected(self, settings: &PlayerSettings) -> Option<usize> {
        fn at<T: PartialEq>(all: &[T], value: &T) -> Option<usize> {
            all.iter().position(|option| option == value)
        }
        let graphics = &settings.graphics;
        match self {
            Self::Pronouns => at(&Pronouns::ALL, &settings.pronouns?),
            Self::Preset => match graphics.preset() {
                Some(preset) => at(&Preset::ALL, &preset),
                None => Some(Preset::ALL.len()),
            },
            Self::AntiAliasing => at(&AntiAliasing::ALL, &graphics.antialiasing),
            Self::AmbientOcclusion => at(&Quality::ALL, &graphics.ambient_occlusion),
            Self::Shadows => at(&Quality::ALL, &graphics.shadows),
            Self::Reflections => at(&Quality::ON, &graphics.reflections),
        }
    }

    fn choose(self, settings: &mut PlayerSettings, index: usize) {
        fn set<T: Copy>(value: &mut T, all: &[T], index: usize) {
            if let Some(next) = all.get(index) {
                *value = *next;
            }
        }
        let graphics = &mut settings.graphics;
        match self {
            Self::Pronouns => {
                set(&mut settings.pronouns, &Pronouns::ALL.map(Some), index);
            }
            // Custom stands for whatever is set already.
            Self::Preset => {
                if let Some(preset) = Preset::ALL.get(index) {
                    *graphics = graphics.with_preset(*preset);
                }
            }
            Self::AntiAliasing => set(&mut graphics.antialiasing, &AntiAliasing::ALL, index),
            Self::AmbientOcclusion => {
                set(&mut graphics.ambient_occlusion, &Quality::ALL, index);
            }
            Self::Shadows => set(&mut graphics.shadows, &Quality::ALL, index),
            Self::Reflections => set(&mut graphics.reflections, &Quality::ON, index),
        }
    }
}

pub(crate) const fn pronouns_label(pronouns: Pronouns) -> &'static str {
    match pronouns {
        Pronouns::He => "settings.pronouns_option.he",
        Pronouns::She => "settings.pronouns_option.she",
        Pronouns::They => "settings.pronouns_option.they",
    }
}

const fn preset_label(preset: Preset) -> &'static str {
    match preset {
        Preset::Low => "settings.quality.low",
        Preset::Medium => "settings.quality.medium",
        Preset::High => "settings.quality.high",
        Preset::Ultra => "settings.quality.ultra",
        Preset::Cinematic => "settings.preset_option.cinematic",
    }
}

const fn quality_label(quality: Quality) -> &'static str {
    match quality {
        Quality::Off => "settings.quality.off",
        Quality::Low => "settings.quality.low",
        Quality::Medium => "settings.quality.medium",
        Quality::High => "settings.quality.high",
        Quality::Ultra => "settings.quality.ultra",
    }
}

const fn antialiasing_label(kind: AntiAliasing) -> &'static str {
    match kind {
        AntiAliasing::Off => "settings.quality.off",
        AntiAliasing::Fxaa => "settings.antialiasing_option.fxaa",
        AntiAliasing::Smaa => "settings.antialiasing_option.smaa",
        AntiAliasing::Taa => "settings.antialiasing_option.taa",
    }
}

/// A setting's name (with its tip) in a fixed-width column, then its control.
pub(super) fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl Scene,
) -> impl Scene {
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

pub(super) fn number_setting(setting: NumberSetting) -> impl Scene {
    let (title, description) = setting.text();
    let (range, step, decimals) = setting.range();
    setting_row(
        title,
        description,
        bsn! {
            @FeathersNumberInput
            template(move |_| Ok(setting))
            // Right from the start: text put in twice at once can end up as both.
            template(move |ctx| {
                let mut settings = ctx.resource::<PlayerSettings>().clone();
                let value = round_decimals(*setting.of(&mut settings), decimals);
                Ok(NumberInputValue::F32(value))
            })
            HardLimit::f32(range)
            NumberInputStep(step)
            NumberInputPrecision(decimals)
            Node { flex_grow: 1.0, min_width: px(140) }
            on(number_changed)
        },
    )
}

/// It starts checked; the projection corrects it when it is spawned.
pub(super) fn toggle_setting(setting: ToggleSetting) -> impl Scene {
    let (title, description) = setting.text();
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
            template(move |_| Ok(setting))
            Checked
            on(toggle_changed)
            --
            Node { flex_grow: 1.0 }
            Children [ @tipped_label(title, description) ]
        ]
    }
}

pub(super) fn choice_setting(setting: ChoiceSetting) -> impl Scene {
    let (title, description) = setting.text();
    setting_row(
        title,
        description,
        bsn! {
            @dropdown(setting.options().len())
            template(move |_| Ok(setting))
            on(move |change: On<CarbonDropdownChanged>, mut settings: ResMut<PlayerSettings>| {
                let mut next = settings.clone();
                setting.choose(&mut next, change.index);
                settings.set_if_neq(next);
            })
        },
    )
}

/// Rounds a setting to `decimals` places, so f32 artefacts such as
/// `1.1500001` or `114.99999` never reach the screen or `settings.txt`.
pub(super) fn round_decimals(value: f32, decimals: i32) -> f32 {
    let factor = 10f32.powi(decimals);
    (value * factor).round() / factor
}

fn number_changed(
    event: On<ValueChange<f32>>,
    controls: Query<&NumberSetting>,
    mut settings: ResMut<PlayerSettings>,
) {
    let Ok(setting) = controls.get(event.source) else {
        return;
    };
    if !event.value.is_finite() {
        return;
    }
    let (range, _, decimals) = setting.range();
    let mut next = settings.clone();
    *setting.of(&mut next) =
        round_decimals(event.value, decimals).clamp(*range.start(), *range.end());
    settings.set_if_neq(next);
}

fn toggle_changed(
    event: On<ValueChange<bool>>,
    controls: Query<&ToggleSetting>,
    mut settings: ResMut<PlayerSettings>,
) {
    if let Ok(setting) = controls.get(event.source) {
        setting.set(&mut settings, event.value);
    }
}

/// Keeps every control showing its setting.
pub(crate) fn setting_controls_projection(
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
    added: Query<
        (),
        Or<(
            Added<NumberSetting>,
            Added<ToggleSetting>,
            Added<ChoiceSetting>,
        )>,
    >,
    numbers: Query<(Entity, &NumberSetting, &NumberInputValue)>,
    toggles: Query<(Entity, &ToggleSetting, Has<Checked>)>,
    mut choices: Query<(&ChoiceSetting, &mut CarbonDropdown)>,
    mut commands: Commands,
) {
    if !settings.is_changed() && !strings.is_changed() && added.is_empty() {
        return;
    }
    let mut shown = settings.clone();
    for (entity, setting, current) in &numbers {
        let next =
            NumberInputValue::F32(round_decimals(*setting.of(&mut shown), setting.range().2));
        if *current != next {
            commands.entity(entity).insert(next);
        }
    }
    for (entity, setting, checked) in &toggles {
        let wanted = setting.get(&settings);
        if wanted && !checked {
            commands.entity(entity).insert(Checked);
        } else if checked && !wanted {
            commands.entity(entity).remove::<Checked>();
        }
    }
    for (setting, mut dropdown) in &mut choices {
        dropdown.set_if_neq(CarbonDropdown {
            options: (setting.options().into_iter())
                .map(|option| strings.plain(option, &[]))
                .collect(),
            selected: setting.selected(&settings),
        });
    }
}

/// Corrects number inputs whose text is not their setting, which the
/// projection above cannot see: the text is only edited a frame later, and
/// what was typed out of range stays there.
pub(crate) fn number_texts_projection(
    mut settings: Local<PlayerSettings>,
    current: Res<PlayerSettings>,
    focus: Res<InputFocus>,
    numbers: Query<(Entity, &NumberSetting)>,
    children: Query<&Children>,
    mut texts: Query<&mut EditableText>,
) {
    if numbers.is_empty() {
        return;
    }
    settings.clone_from(&current);
    for (entity, setting) in &numbers {
        let decimals = setting.range().2;
        let wanted = round_decimals(*setting.of(&mut settings), decimals);
        let Some((input, mut text)) = (children.iter_descendants(entity))
            .find(|part| texts.contains(*part))
            .and_then(|part| Some((part, texts.get_mut(part).ok()?)))
        else {
            continue;
        };
        if focus.get() == Some(input) || !text.pending_edits.is_empty() {
            continue;
        }
        let shown = text.value().to_string().trim().parse::<f32>().ok();
        if shown.is_none_or(|shown| (shown - wanted).abs() > 0.5 * 10f32.powi(-decimals)) {
            text.clear();
            text.queue_edit(TextEdit::Insert(wanted.to_string().into()));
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
