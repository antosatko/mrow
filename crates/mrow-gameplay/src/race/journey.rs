//! The long race home (`RaceKind::Journey`): the hour and the weather go by
//! with the way, from dusk to dawn.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, course::START_LINE};
use crate::weather::{Weather, WeatherKind};

/// The hour it starts at, and the one it ends at the next day.
pub(super) const LEAVES: f32 = 19.0;
const ARRIVES: f32 = 31.0;
/// Until this share of the way it is night, up to this hour; the sun rises over
/// the rest.
const NIGHT: (f32, f32) = (0.85, 27.5);
/// The weather from each share of the way on.
const SKIES: [(f32, WeatherKind); 5] = [
    (0.0, WeatherKind::Clear),
    (0.22, WeatherKind::Cloudy),
    (0.36, WeatherKind::Rain),
    (0.56, WeatherKind::Fog),
    (0.7, WeatherKind::Clear),
];

pub(super) fn run(
    entry: Res<RaceEntry>,
    race: Res<Race>,
    mut weather: ResMut<Weather>,
    mut sky: Local<Option<WeatherKind>>,
) {
    if entry.0.kind != RaceKind::Journey {
        *sky = None;
        return;
    }
    let finish = race.course.gates.last().map_or(0.0, |gate| gate.along);
    let share = ((race.along - START_LINE) / (finish - START_LINE).max(1.0)).clamp(0.0, 1.0);
    let hour = if share < NIGHT.0 {
        LEAVES.lerp(NIGHT.1, share / NIGHT.0)
    } else {
        NIGHT.1.lerp(ARRIVES, (share - NIGHT.0) / (1.0 - NIGHT.0))
    };
    weather.fixed_hour = Some(hour.rem_euclid(24.0));
    let due = (SKIES.iter().rev())
        .find(|(from, _)| share >= *from)
        .map(|(_, kind)| *kind);
    if *sky != due {
        *sky = due;
        weather.force(due);
    }
}
