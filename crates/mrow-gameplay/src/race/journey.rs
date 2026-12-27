//! The long race home (`RaceKind::Journey`): the hour and the weather go by
//! with the way, from dusk to dawn.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, course::START_LINE};
use crate::weather::{Weather, WeatherKind};

/// The hours it starts and ends at, the second one on the next day.
pub(super) const HOURS: (f32, f32) = (19.0, 31.0);
/// The weather from each share of the way on.
const SKIES: [(f32, WeatherKind); 5] = [
    (0.0, WeatherKind::Clear),
    (0.22, WeatherKind::Cloudy),
    (0.36, WeatherKind::Rain),
    (0.62, WeatherKind::Fog),
    (0.76, WeatherKind::Clear),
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
    weather.fixed_hour = Some(HOURS.0.lerp(HOURS.1, share).rem_euclid(24.0));
    let due = (SKIES.iter().rev())
        .find(|(from, _)| share >= *from)
        .map(|(_, kind)| *kind);
    if *sky != due {
        *sky = due;
        weather.force(due);
    }
}
