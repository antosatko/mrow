//! `PlayerSettings`: the player's preferences, edited in the Settings window
//! and saved by `preferences`.

use std::ops::RangeInclusive;

use bevy::prelude::*;

use crate::graphics::GraphicsSettings;

pub const UI_SCALE_RANGE: RangeInclusive<f32> = 0.75..=1.5;
/// Chase camera distance behind the car, in metres.
pub const CAMERA_DISTANCE_RANGE: RangeInclusive<f32> = 4.0..=14.0;
pub const MOUSE_SENSITIVITY_RANGE: RangeInclusive<f32> = 0.1..=3.0;
/// Every volume, in percent.
pub const VOLUME_RANGE: RangeInclusive<f32> = 0.0..=100.0;

/// How the game refers to the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pronouns {
    He,
    She,
    They,
}

impl Pronouns {
    pub const ALL: [Self; 3] = [Self::He, Self::She, Self::They];

    pub const fn key(self) -> &'static str {
        match self {
            Self::He => "he",
            Self::She => "she",
            Self::They => "they",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pronouns| pronouns.key() == key)
    }
}

/// How speeds are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpeedUnit {
    #[default]
    KilometresPerHour,
    MilesPerHour,
}

impl SpeedUnit {
    pub const fn key(self) -> &'static str {
        match self {
            Self::KilometresPerHour => "kmh",
            Self::MilesPerHour => "mph",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "kmh" => Some(Self::KilometresPerHour),
            "mph" => Some(Self::MilesPerHour),
            _ => None,
        }
    }

    /// `metres_per_second` in this unit.
    pub fn convert(self, metres_per_second: f32) -> f32 {
        match self {
            Self::KilometresPerHour => metres_per_second * 3.6,
            Self::MilesPerHour => metres_per_second * 2.236_936,
        }
    }
}

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct PlayerSettings {
    pub ui_scale: f32,
    pub camera_distance: f32,
    /// Multiplier on mouse look speed.
    pub mouse_sensitivity: f32,
    /// The chase camera turns with the car and swings back behind it when
    /// the mouse rests. Off: only the mouse turns it.
    pub camera_follow: bool,
    /// Aiming starts and ends with a press each. Off: it lasts while held.
    pub aim_toggle: bool,
    /// How hard a wheel pushes back and a controller rumbles, in percent.
    pub feedback: f32,
    /// For a wheel whose motor pushes the wrong way.
    pub reverse_feedback: bool,
    /// For pedals that read as pressed while they are up.
    pub reverse_pedals: bool,
    /// Whoever drives with a wheel has their gun aimed for them.
    pub auto_aim: bool,
    pub graphics: GraphicsSettings,
    /// Master volume of every sound, in percent.
    pub volume: f32,
    /// The shares of it that the world, the music, and the interface with its
    /// rewards play at, in percent.
    pub sounds_volume: f32,
    pub music_volume: f32,
    pub interface_volume: f32,
    pub speed_unit: SpeedUnit,
    /// How strongly the picture and the HUD answer blows to the car, in
    /// percent; at 0 they do not.
    pub hit_flash: f32,
    /// The overlay shown while driving, crosshair and all.
    pub show_hud: bool,
    /// Asked on first launch; `None` until the player has answered.
    pub pronouns: Option<Pronouns>,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            camera_distance: 7.0,
            mouse_sensitivity: 1.0,
            camera_follow: false,
            aim_toggle: false,
            feedback: 60.0,
            reverse_feedback: false,
            reverse_pedals: false,
            auto_aim: true,
            graphics: GraphicsSettings::default(),
            volume: 80.0,
            sounds_volume: 100.0,
            music_volume: 100.0,
            interface_volume: 100.0,
            speed_unit: SpeedUnit::default(),
            hit_flash: 100.0,
            show_hud: true,
            pronouns: None,
        }
    }
}
