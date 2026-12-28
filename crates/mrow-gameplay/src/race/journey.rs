//! The long race home (`RaceKind::Journey`): the hour and the weather go by
//! with the way, from dusk to first light, and it ends at the edge of a town.

use bevy::prelude::*;

use super::{Race, RaceEntry, RaceKind, course::START_LINE};
use crate::weather::{Weather, WeatherKind};

/// The hour it starts at, and the one it ends at the next day, at first light
/// with the lamps of the town still on.
pub(super) const LEAVES: f32 = 19.0;
const ARRIVES: f32 = 29.0;
/// The weather from each share of the way on: clear at the end, where the road
/// heads for the town.
const SKIES: [(f32, WeatherKind); 5] = [
    (0.0, WeatherKind::Clear),
    (0.16, WeatherKind::Cloudy),
    (0.28, WeatherKind::Rain),
    (0.55, WeatherKind::Fog),
    (0.74, WeatherKind::Clear),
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
    let hour = LEAVES.lerp(ARRIVES, share);
    weather.fixed_hour = Some(hour.rem_euclid(24.0));
    let due = (SKIES.iter().rev())
        .find(|(from, _)| share >= *from)
        .map(|(_, kind)| *kind);
    if *sky != due {
        *sky = due;
        weather.force(due);
    }
}
