//! The forecast window's ViewModel and projection: the weather now and the
//! spells after it, as a station on a peak tells them. Also the wording of a
//! time ahead, which the HUD's weather line shares. The scene lives in
//! `screens/forecast.rs`.

use bevy::prelude::*;
use mrow_ui::CarbonStrings;

use crate::{
    hud_look::{INK, IconParts, show_icon},
    strings::number,
};
use mrow_gameplay::{
    terrain::Terrain,
    ui_stack::{UiLayer, UiStack},
    weather::{FORECAST, Weather, WeatherKind},
};

#[derive(Clone, Debug, Default, PartialEq)]
struct ForecastRow {
    kind: WeatherKind,
    name: String,
    when: String,
    advice: String,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct ForecastViewModel {
    rows: [ForecastRow; FORECAST],
    /// The time of day, to a few minutes.
    clock: String,
}

/// The icon of a spell of the forecast.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ForecastIcon(pub usize);

/// Text the projection writes, each for one spell of the forecast.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ForecastText {
    Name(usize),
    When(usize),
    Advice(usize),
    Clock,
}

pub(crate) fn weather_name(strings: &CarbonStrings, kind: WeatherKind) -> String {
    strings.text(&format!("weather.{}.name", kind.key()))
}

/// A length of time in minutes, or tens of seconds when it is short.
pub(crate) fn duration(strings: &CarbonStrings, seconds: f32) -> String {
    let (key, count) = if seconds >= 55.0 {
        ("weather.minutes", (seconds / 60.0).round() as u32)
    } else {
        (
            "weather.seconds",
            (seconds / 10.0).ceil().max(1.0) as u32 * 10,
        )
    };
    strings.plain(key, &[("count", number(count))])
}

pub(crate) fn sync_forecast_view_model(
    ui: Res<UiStack>,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<ForecastViewModel>,
) {
    if !ui.contains(UiLayer::Forecast) {
        return;
    }
    let mut rows: [ForecastRow; FORECAST] = default();
    for (index, (row, spell)) in rows
        .iter_mut()
        .zip(weather.forecast(terrain.seed))
        .enumerate()
    {
        let (key, seconds) = if index == 0 {
            ("weather.now", spell.end - weather.clock.now)
        } else {
            ("weather.later", spell.start - weather.clock.now)
        };
        let time = mrow_ui::CarbonInline::text(duration(&strings, seconds));
        *row = ForecastRow {
            kind: spell.kind,
            name: weather_name(&strings, spell.kind),
            when: strings.plain(key, &[("time", time)]),
            advice: strings.text(&format!("weather.{}.advice", spell.kind.key())),
        };
    }
    // Steps of five minutes, the resolution a glance needs.
    let steps = (weather.hour() * 12.0) as u32;
    let time = format!("{}:{:02}", steps / 12 % 24, steps % 12 * 5);
    let clock = strings.plain(
        "weather.clock",
        &[("time", mrow_ui::CarbonInline::text(time))],
    );
    view_model.set_if_neq(ForecastViewModel { rows, clock });
}

pub(crate) fn forecast_projection(
    view_model: Res<ForecastViewModel>,
    added: Query<(), Added<ForecastText>>,
    mut texts: Query<(&ForecastText, &mut Text)>,
    mut icons: Query<(&ForecastIcon, IconParts)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (icon, mut image) in &mut icons {
        show_icon(&mut image, view_model.rows[icon.0].kind.into(), INK);
    }
    for (part, mut text) in &mut texts {
        let next = match *part {
            ForecastText::Name(row) => &view_model.rows[row].name,
            ForecastText::When(row) => &view_model.rows[row].when,
            ForecastText::Advice(row) => &view_model.rows[row].advice,
            ForecastText::Clock => &view_model.clock,
        };
        if text.0 != *next {
            text.0.clone_from(next);
        }
    }
}
