//! Saves `PlayerSettings` to `settings.txt` whenever they change and loads
//! them at startup. The file has one `name=value` line per setting; missing,
//! unknown, or invalid lines keep the default, and values are clamped to
//! their allowed ranges, so a hand-edited or older file still loads.

use bevy::prelude::*;

use mrow_core::storage::{DataFile, Storage};

use crate::settings::{
    CAMERA_DISTANCE_RANGE, MOUSE_SENSITIVITY_RANGE, PlayerSettings, Pronouns, SpeedUnit,
    UI_SCALE_RANGE, VIEW_DISTANCE_RANGE, VOLUME_RANGE,
};

const VERSION: u32 = 1;

fn to_text(settings: &PlayerSettings) -> String {
    format!(
        "version={VERSION}\n\
         ui-scale={}\n\
         camera-distance={}\n\
         mouse-sensitivity={}\n\
         camera-follow={}\n\
         view-distance={}\n\
         volume={}\n\
         speed-unit={}\n\
         pronouns={}\n",
        settings.ui_scale,
        settings.camera_distance,
        settings.mouse_sensitivity,
        settings.camera_follow,
        settings.view_distance,
        settings.volume,
        settings.speed_unit.key(),
        settings.pronouns.map_or("", Pronouns::key),
    )
}

fn from_text(text: &str) -> PlayerSettings {
    let mut settings = PlayerSettings::default();
    let number = |value: &str, range: &std::ops::RangeInclusive<f32>| {
        value
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(*range.start(), *range.end()))
    };
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match name.trim() {
            "ui-scale" => {
                if let Some(value) = number(value, &UI_SCALE_RANGE) {
                    settings.ui_scale = value;
                }
            }
            "camera-distance" => {
                if let Some(value) = number(value, &CAMERA_DISTANCE_RANGE) {
                    settings.camera_distance = value;
                }
            }
            "volume" => {
                if let Some(value) = number(value, &VOLUME_RANGE) {
                    settings.volume = value;
                }
            }
            "mouse-sensitivity" => {
                if let Some(value) = number(value, &MOUSE_SENSITIVITY_RANGE) {
                    settings.mouse_sensitivity = value;
                }
            }
            "view-distance" => {
                if let Ok(value) = value.parse::<u32>() {
                    settings.view_distance =
                        value.clamp(*VIEW_DISTANCE_RANGE.start(), *VIEW_DISTANCE_RANGE.end());
                }
            }
            "camera-follow" => {
                if let Ok(value) = value.parse::<bool>() {
                    settings.camera_follow = value;
                }
            }
            "pronouns" => settings.pronouns = Pronouns::from_key(value),
            "speed-unit" => {
                if let Some(unit) = SpeedUnit::from_key(value) {
                    settings.speed_unit = unit;
                }
            }
            _ => {}
        }
    }
    settings
}

/// Loads saved settings at startup; a missing or unreadable file keeps the
/// defaults.
pub(super) fn load_settings(mut settings: ResMut<PlayerSettings>, storage: Res<Storage>) {
    match storage.read(DataFile::Settings) {
        Ok(Some(text)) => *settings = from_text(&text),
        Ok(None) => {}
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
