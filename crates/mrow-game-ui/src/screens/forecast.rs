//! BSN scene for the forecast window: a row per spell of weather with its
//! name, when it comes, and what it means for driving. `ui/forecast.rs`
//! fills it.

use bevy::prelude::*;
use mrow_ui::{CarbonText, CarbonTheme, WindowSize, WindowSpec};

use super::window::game_window;
use crate::forecast::ForecastText;
use mrow_gameplay::{ui_stack::UiLayer, weather::FORECAST};

pub(crate) fn forecast_panel() -> impl Scene {
    let spec = WindowSpec::new("weather.title", WindowSize::Medium)
        .with_help("weather.title", "weather.help")
        .closable();
    let rows: Vec<_> = (0..FORECAST).map(spell_row).collect();
    bsn! {
        @game_window(32, UiLayer::Forecast, spec, bsn_list! {
            Text("")
            CarbonText("weather.intro")
            TextFont { font_size: px(15) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            --
            {rows}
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
