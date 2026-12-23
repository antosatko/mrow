//! The time of day: where the sun or the moon stands at an hour, how bright
//! it is, and how that colours what is drawn unlit. The hour comes from the
//! clock the weather keeps (`Weather::day`).

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::{terrain::smoothstep, tuning::tune};

/// Seconds of driving an hour takes, and the hour a drive starts at.
const HOUR: f32 = 120.0;
const START: f32 = 15.0;
/// When the sun rises and sets; the moon has the rest.
const SUNRISE: f32 = 5.5;
const SUNSET: f32 = 20.5;
/// Height of either above the horizon, in radians, at least (lower, shadows
/// would have no end) and at most.
const SUN: (f32, f32) = (0.1, 0.77);
const MOON: (f32, f32) = (0.35, 0.75);
/// Moonlight as a share of sunlight. Much more than the real one, as the
/// exposure stays that of the day.
const MOONLIGHT: f32 = 0.05;
/// The moon's share of that when it takes over from the sun, so that it never
/// gets quite black.
const LEAST: f32 = 0.35;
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

/// The hour, 0 to 24, after so many seconds of driving.
pub(crate) fn hour(driven: f32) -> f32 {
    (START + driven / HOUR).rem_euclid(24.0)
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
        if up > 0.0 {
            return Self {
                height: SUN.0 + (SUN.1 - SUN.0) * up,
                bearing: 0.7 + (hour - START) * 0.16,
                light: sun.max(moonlight * LEAST),
                color: MOON_COLOR.lerp(Vec3::ONE, sun.sqrt()),
                night,
                tint,
            };
        }
        let past = (hour - SUNSET).rem_euclid(24.0) / (24.0 - SUNSET + SUNRISE);
        let up = (PI * past).sin().max(0.0);
        Self {
            height: MOON.0 + (MOON.1 - MOON.0) * up,
            bearing: -0.4 + past * 1.6,
            light: moonlight * (LEAST + (1.0 - LEAST) * smoothstep(0.0, 0.3, up)),
            color: MOON_COLOR,
            night,
            tint,
        }
    }
}
