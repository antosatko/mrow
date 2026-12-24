//! BSN scene for the forecast window: a row per spell of weather with its
//! name, when it comes, and what it means for driving, under buttons that
//! have the station change the time and the weather. `ui/forecast.rs` fills it.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_ui::{CarbonButtonTone, CarbonText, CarbonTheme, WindowSize, WindowSpec, action_button};

use super::{races::weather_label, window::game_window};
use crate::forecast::ForecastText;
use mrow_gameplay::{
    ui_stack::UiLayer,
    weather::{FORECAST, SkyRequest, SkyRequests, WeatherKind},
};

/// The hours the station offers, all of them turning points of the light.
const HOURS: [(&str, f32); 4] = [
    ("weather.hour.dawn", 6.5),
    ("weather.hour.noon", 12.0),
    ("weather.hour.dusk", 19.0),
    ("weather.hour.midnight", 0.0),
];

pub(crate) fn forecast_panel() -> impl Scene {
    let spec = WindowSpec::new("weather.title", WindowSize::Medium)
        .with_help("weather.title", "weather.help")
        .closable();
    let rows: Vec<_> = (0..FORECAST).map(spell_row).collect();
    let hours: Vec<_> = (HOURS.into_iter())
        .map(|(label, hour)| sky_button(label, SkyRequest::Hour(hour)))
        .collect();
    let kinds: Vec<_> = (WeatherKind::ALL.into_iter())
        .map(|kind| sky_button(weather_label(kind), SkyRequest::Weather(kind)))
        .collect();
    bsn! {
        @game_window(32, UiLayer::Forecast, spec, bsn_list! {
            @forecast_text(ForecastText::Clock, 18.0, false)
            --
            @heading("weather.set_time")
            --
            @button_row(hours)
            --
            @heading("weather.set_weather")
            --
            @button_row(kinds)
            --
            @heading("weather.intro")
            --
            {rows}
        })
    }
}

fn heading(label: &'static str) -> impl Scene {
    bsn! {
        Text("")
        CarbonText(label)
        TextFont { font_size: px(15) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
    }
}

fn button_row(buttons: Vec<impl Scene>) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(8),
            row_gap: px(8),
        }
        Children [ {buttons} ]
    }
}

fn sky_button(label: &'static str, request: SkyRequest) -> impl Scene {
    bsn! {
        @action_button(label, CarbonButtonTone::Secondary)
        on(move |_activate: On<Activate>, mut requests: ResMut<SkyRequests>| {
            requests.0.push(request);
        })
    }
}

fn forecast_text(text: ForecastText, size: f32, muted: bool) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(text))
        TextFont { font_size: px(size) }
        template(move |ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(TextColor(if muted { theme.muted } else { theme.ink }))
        })
    }
}

fn spell_row(index: usize) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            padding: UiRect::all(px(12)),
            align_items: AlignItems::Center,
            column_gap: px(16),
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
            }
            Children [
                @forecast_text(ForecastText::Name(index), 16.0, false)
                --
                @forecast_text(ForecastText::Advice(index), 13.0, true)
            ]
            --
            @forecast_text(ForecastText::When(index), 14.0, false)
            Node { flex_shrink: 0.0 }
        ]
    }
}
