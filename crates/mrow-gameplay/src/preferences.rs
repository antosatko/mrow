//! Saves `PlayerSettings` to `settings.txt` whenever they change and loads
//! them at startup. The file has one `name=value` line per setting; missing,
//! unknown, or invalid lines keep the default, and values are clamped to
//! their allowed ranges, so a hand-edited or older file still loads.

use std::ops::RangeInclusive;

use bevy::{prelude::*, render::renderer::RenderAdapterInfo};
use wgpu_types::DeviceType;

use mrow_core::storage::{DataFile, Storage};

use crate::{
    graphics::{
        AntiAliasing, BRIGHTNESS_RANGE, CONTRAST_RANGE, FIELD_OF_VIEW_RANGE, GAMMA_RANGE,
        GRASS_DENSITY_RANGE, GRASS_DISTANCE_RANGE, MOTION_BLUR_RANGE, Preset, Quality,
        RENDER_SCALE_RANGE, SATURATION_RANGE, SHARPENING_RANGE, VIEW_DISTANCE_RANGE,
    },
    settings::{
        CAMERA_DISTANCE_RANGE, MOUSE_SENSITIVITY_RANGE, PlayerSettings, Pronouns, SpeedUnit,
        UI_SCALE_RANGE, VOLUME_RANGE,
    },
};

const VERSION: u32 = 1;

pub(crate) fn to_text(settings: &PlayerSettings) -> String {
    let graphics = &settings.graphics;
    let lines = [
        ("version", VERSION.to_string()),
        ("ui-scale", settings.ui_scale.to_string()),
        ("camera-distance", settings.camera_distance.to_string()),
        ("mouse-sensitivity", settings.mouse_sensitivity.to_string()),
        ("camera-follow", settings.camera_follow.to_string()),
        ("aim-toggle", settings.aim_toggle.to_string()),
        ("feedback", settings.feedback.to_string()),
        ("reverse-feedback", settings.reverse_feedback.to_string()),
        ("reverse-pedals", settings.reverse_pedals.to_string()),
        ("auto-aim", settings.auto_aim.to_string()),
        ("volume", settings.volume.to_string()),
        ("sounds-volume", settings.sounds_volume.to_string()),
        ("music-volume", settings.music_volume.to_string()),
        ("interface-volume", settings.interface_volume.to_string()),
        ("speed-unit", settings.speed_unit.key().into()),
        ("hit-flash", settings.hit_flash.to_string()),
        ("show-hud", settings.show_hud.to_string()),
        (
            "pronouns",
            settings.pronouns.map_or("", Pronouns::key).into(),
        ),
        ("antialiasing", graphics.antialiasing.key().into()),
        ("ambient-occlusion", graphics.ambient_occlusion.key().into()),
        ("shadows", graphics.shadows.key().into()),
        ("bloom", graphics.bloom.to_string()),
        ("view-distance", graphics.view_distance.to_string()),
        ("grass", graphics.grass.to_string()),
        ("grass-distance", graphics.grass_distance.to_string()),
        ("grass-density", graphics.grass_density.to_string()),
        ("grass-shadows", graphics.grass_shadows.to_string()),
        ("reflections", graphics.reflections.key().into()),
        (
            "screen-reflections",
            graphics.screen_reflections.to_string(),
        ),
        ("cinematic", graphics.cinematic.to_string()),
        ("raindrops", graphics.raindrops.to_string()),
        ("sharpening", graphics.sharpening.to_string()),
        ("motion-blur", graphics.motion_blur.to_string()),
        ("render-scale", graphics.render_scale.to_string()),
        ("field-of-view", graphics.field_of_view.to_string()),
        ("brightness", graphics.brightness.to_string()),
        ("gamma", graphics.gamma.to_string()),
        ("contrast", graphics.contrast.to_string()),
        ("saturation", graphics.saturation.to_string()),
        ("fullscreen", graphics.fullscreen.to_string()),
        ("vsync", graphics.vsync.to_string()),
    ];
    lines
        .iter()
        .map(|(name, value)| format!("{name}={value}\n"))
        .collect()
}

/// Settings from `text`, starting from `defaults` for what it leaves out.
fn from_text(text: &str, defaults: PlayerSettings) -> PlayerSettings {
    fn set<T>(setting: &mut T, value: Option<T>) {
        if let Some(value) = value {
            *setting = value;
        }
    }
    let mut settings = defaults;
    let graphics = &mut settings.graphics;
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let number = |range: RangeInclusive<f32>| {
            let number = value.parse::<f32>().ok().filter(|n| n.is_finite())?;
            Some(number.clamp(*range.start(), *range.end()))
        };
        let flag = value.parse::<bool>().ok();
        let quality = Quality::ALL.into_iter().find(|q| q.key() == value);
        match name.trim() {
            "ui-scale" => set(&mut settings.ui_scale, number(UI_SCALE_RANGE)),
            "camera-distance" => {
                set(&mut settings.camera_distance, number(CAMERA_DISTANCE_RANGE));
            }
            "mouse-sensitivity" => {
                let sensitivity = number(MOUSE_SENSITIVITY_RANGE);
                set(&mut settings.mouse_sensitivity, sensitivity);
            }
            "camera-follow" => set(&mut settings.camera_follow, flag),
            "aim-toggle" => set(&mut settings.aim_toggle, flag),
            "feedback" => set(&mut settings.feedback, number(VOLUME_RANGE)),
            "reverse-feedback" => set(&mut settings.reverse_feedback, flag),
            "reverse-pedals" => set(&mut settings.reverse_pedals, flag),
            "auto-aim" => set(&mut settings.auto_aim, flag),
            "volume" => set(&mut settings.volume, number(VOLUME_RANGE)),
            "sounds-volume" => set(&mut settings.sounds_volume, number(VOLUME_RANGE)),
            "music-volume" => set(&mut settings.music_volume, number(VOLUME_RANGE)),
            "interface-volume" => set(&mut settings.interface_volume, number(VOLUME_RANGE)),
            "speed-unit" => set(&mut settings.speed_unit, SpeedUnit::from_key(value)),
            "hit-flash" => set(&mut settings.hit_flash, number(VOLUME_RANGE)),
            "show-hud" => set(&mut settings.show_hud, flag),
            "pronouns" => settings.pronouns = Pronouns::from_key(value),
            "antialiasing" => {
                let kind = AntiAliasing::ALL.into_iter().find(|k| k.key() == value);
                set(&mut graphics.antialiasing, kind);
            }
            "ambient-occlusion" => set(&mut graphics.ambient_occlusion, quality),
            "shadows" => set(&mut graphics.shadows, quality),
            "bloom" => set(&mut graphics.bloom, flag),
            "view-distance" => {
                let chunks = number(VIEW_DISTANCE_RANGE).map(f32::round);
                set(&mut graphics.view_distance, chunks);
            }
            "grass" => set(&mut graphics.grass, flag),
            "grass-distance" => set(&mut graphics.grass_distance, number(GRASS_DISTANCE_RANGE)),
            "grass-density" => set(&mut graphics.grass_density, number(GRASS_DENSITY_RANGE)),
            "grass-shadows" => set(&mut graphics.grass_shadows, flag),
            "reflections" => set(
                &mut graphics.reflections,
                quality.filter(|quality| *quality != Quality::Off),
            ),
            "screen-reflections" => set(&mut graphics.screen_reflections, flag),
            "cinematic" => set(&mut graphics.cinematic, flag),
            "raindrops" => set(&mut graphics.raindrops, flag),
            "sharpening" => set(&mut graphics.sharpening, number(SHARPENING_RANGE)),
            "motion-blur" => set(&mut graphics.motion_blur, number(MOTION_BLUR_RANGE)),
            "render-scale" => set(&mut graphics.render_scale, number(RENDER_SCALE_RANGE)),
            "field-of-view" => set(&mut graphics.field_of_view, number(FIELD_OF_VIEW_RANGE)),
            "brightness" => set(&mut graphics.brightness, number(BRIGHTNESS_RANGE)),
            "gamma" => set(&mut graphics.gamma, number(GAMMA_RANGE)),
            "contrast" => set(&mut graphics.contrast, number(CONTRAST_RANGE)),
            "saturation" => set(&mut graphics.saturation, number(SATURATION_RANGE)),
            "fullscreen" => set(&mut graphics.fullscreen, flag),
            "vsync" => set(&mut graphics.vsync, flag),
            _ => {}
        }
    }
    settings
}

/// Loads saved settings at startup; a missing or unreadable file keeps the
/// defaults.
pub(super) fn load_settings(
    mut settings: ResMut<PlayerSettings>,
    storage: Res<Storage>,
    gpu: Option<Res<RenderAdapterInfo>>,
) {
    let mut defaults = PlayerSettings::default();
    // Integrated GPUs share memory and power with the CPU; the usual
    // defaults leave them in single-digit frame rates.
    if gpu.is_some_and(|gpu| gpu.device_type == DeviceType::IntegratedGpu) {
        defaults.graphics = defaults.graphics.with_preset(Preset::Low);
    }
    match storage.read(DataFile::Settings) {
        Ok(Some(text)) => *settings = from_text(&text, defaults),
        Ok(None) => *settings = defaults,
        Err(error) => warn!(
            "Could not read {}: {error}",
            storage.path(DataFile::Settings).display()
        ),
    }
}

/// Saves settings whenever they change after startup.
pub(super) fn save_settings(settings: Res<PlayerSettings>, storage: Res<Storage>) {
    if !settings.is_changed() || settings.is_added() {
        return;
    }
    if let Err(error) = storage.write(DataFile::Settings, &to_text(&settings)) {
        warn!(
            "Could not save {}: {error}",
            storage.path(DataFile::Settings).display()
        );
    }
}
