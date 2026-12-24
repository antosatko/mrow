//! Application startup and plugin composition.

#[cfg(not(feature = "tools"))]
mod player_build;

use bevy::{
    feathers::{FeathersPlugins, dark_theme::create_dark_theme, theme::UiTheme},
    log::LogPlugin,
    prelude::*,
    window::PrimaryWindow,
};
use bevy_skein::SkeinPlugin;
#[cfg(feature = "tools")]
use mrow_core::benchmark::{BenchmarkPlugin, system_timing_layer};
use mrow_core::{state::AppState, storage};
use mrow_game_ui::UiPlugin;
use mrow_gameplay::{GameplayPlugin, camera::SKY_COLOR};
use mrow_ui::CarbonPlugin;

/// Builds and runs the Bevy application.
pub fn run() {
    let mut app = App::new();
    #[cfg(feature = "raytracing")]
    mrow_gameplay::graphics::prepare_raytracing(&mut app);
    app
        // Closing the window during play saves first
        // (`mrow_gameplay::systems::exit_on_window_close`).
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Mrow".into(),
                        ..default()
                    }),
                    close_when_requested: false,
                    ..default()
                })
                .set(LogPlugin {
                    // Times systems for the benchmark when built with `profile`.
                    #[cfg(feature = "tools")]
                    custom_layer: system_timing_layer,
                    #[cfg(not(feature = "tools"))]
                    custom_layer: player_build::log_file,
                    ..default()
                }),
        )
        // After DefaultPlugins so the choice is logged; before every plugin
        // that reads saved files.
        .insert_resource(storage::setup())
        .add_systems(Startup, maximize_primary_window)
        .add_plugins(SkeinPlugin::default())
        .insert_resource(ClearColor(SKY_COLOR))
        // In-game ambient light comes from the sky (`environment`).
        .insert_resource(GlobalAmbientLight::NONE)
        .init_state::<AppState>()
        .insert_resource(UiTheme(create_dark_theme()))
        .add_plugins((FeathersPlugins, CarbonPlugin, UiPlugin, GameplayPlugin));
    // Writes `benchmark.txt` in the data folder when the game closes.
    #[cfg(feature = "tools")]
    app.add_plugins(BenchmarkPlugin);
    // Visits `MROW_SHOTS` targets and saves screenshots, then quits.
    #[cfg(feature = "tools")]
    app.add_plugins(mrow_gameplay::screenshots::ScreenshotTourPlugin);
    // Records each drive, or plays the one `MROW_REPLAY` names.
    #[cfg(feature = "tools")]
    app.add_plugins(mrow_gameplay::replay::ReplayPlugin);
    #[cfg(all(windows, not(feature = "tools")))]
    app.add_systems(PostStartup, player_build::set_window_icon);
    app.run();
}

fn maximize_primary_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    // Maximising would bring a screenshot run to the front.
    #[cfg(feature = "tools")]
    if mrow_gameplay::screenshots::touring() {
        return;
    }
    window.set_maximized(true);
}
