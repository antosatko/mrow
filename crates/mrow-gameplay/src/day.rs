//! The time of day: where the sun or the moon stands at an hour, how bright
//! it is, and how that colours what is drawn unlit. The hour comes from the
//! clock the weather keeps (`Weather::day`).

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{terrain::smoothstep, tuning::tune};

/// Seconds of driving an hour takes, so a day takes two real hours, and the
/// hour a drive starts at.
pub(crate) const HOUR: f32 = 300.0;
pub(crate) const START: f32 = 15.0;
/// When the sun rises and sets; the moon has the rest.
const SUNRISE: f32 = 5.5;
const SUNSET: f32 = 20.5;
/// Height of either above the horizon, in radians, at least (lower, shadows
/// would have no end) and at most. Both begin equally low and in the same
/// place, so that the one light that is both never jumps.
const SUN: (f32, f32) = (0.14, 0.77);
const MOON: (f32, f32) = (SUN.0, 0.75);
/// Moonlight as a share of sunlight. Much more than the real one, as the
/// exposure stays that of the day.
const MOONLIGHT: f32 = 0.05;
/// The least light on level ground, as a share of the midday sun. A low sun or
/// moon shines brighter for it, and more so for the air its light goes through:
/// so twilight glows, and is never darker than the night.
const LEAST: f32 = 0.032;
/// What night leaves of the colour of unlit things, and dusk.
const NIGHT: Vec3 = Vec3::new(0.035, 0.05, 0.085);
const DUSK: Vec3 = Vec3::new(1.0, 0.74, 0.58);
const MOON_COLOR: Vec3 = Vec3::new(0.62, 0.76, 1.0);

/// The light of one moment of the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Day {
    /// Height and bearing of the sun or the moon, in radians.
    pub height: f32,
    pub bearing: f32,
    /// How bright it is as a share of the midday sun, and its colour.
    pub light: f32,
    pub color: Vec3,
    /// From 0 by day to 1 at night.
    pub night: f32,
    /// What is left of the colour of unlit things, like mist and clouds.
    pub tint: Vec3,
}

impl Day {
    pub(crate) fn at(hour: f32) -> Self {
        let past = (hour - SUNRISE) / (SUNSET - SUNRISE);
        // How far up its arc the sun is, below 0 at night.
        let up = if (0.0..=1.0).contains(&past) {
            (PI * past).sin()
        } else {
            0.0
        };
        let night = 1.0 - smoothstep(0.02, 0.34, up);
        let dusk = 4.0 * night * (1.0 - night);
        let tint = Vec3::ONE.lerp(NIGHT, night) * Vec3::ONE.lerp(DUSK, dusk);
        let sun = smoothstep(0.0, 0.3, up);
        let moonlight = tune("moonlight", MOONLIGHT);
        let least = |height: f32| moonlight / MOONLIGHT * LEAST / height.sin().powf(1.5);
        let bearing = |hour: f32| 0.7 + (hour - START) * 0.16;
        if up > 0.0 {
            let height = SUN.0 + (SUN.1 - SUN.0) * up;
            return Self {
                height,
                bearing: bearing(hour),
                light: sun.max(least(height)),
                color: MOON_COLOR.lerp(Vec3::ONE, sun.sqrt()),
                night,
                tint,
            };
        }
        let past = (hour - SUNSET).rem_euclid(24.0) / (24.0 - SUNSET + SUNRISE);
        let up = (PI * past).sin().max(0.0);
        let height = MOON.0 + (MOON.1 - MOON.0) * up;
        Self {
            height,
            // From where the sun set back to where it will rise.
            bearing: bearing(SUNSET + (SUNRISE - SUNSET) * past),
            light: moonlight.max(least(height)),
            color: MOON_COLOR,
            night,
            tint,
        }
    }
}
