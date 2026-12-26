//! Application startup and plugin composition.

mod memory;
#[cfg(not(feature = "tools"))]
mod player_build;
#[cfg(windows)]
mod wine;

use bevy::{
    feathers::{FeathersPlugins, dark_theme::create_dark_theme, theme::UiTheme},
    gilrs::GilrsPlugin,
    log::LogPlugin,
    prelude::*,
    tasks::{IoTaskPool, TaskPoolBuilder, available_parallelism},
    window::PrimaryWindow,
};
use bevy_skein::SkeinPlugin;
#[cfg(feature = "tools")]
use mrow_core::benchmark::{BenchmarkPlugin, system_timing_layer};
use mrow_core::{state::AppState, storage};
use mrow_game_ui::UiPlugin;
use mrow_gameplay::{GameplayPlugin, camera::SKY_COLOR};
use mrow_ui::CarbonPlugin;

/// Stack of each thread that loads assets, in bytes. Only what is used takes
/// memory.
const LOADER_STACK: usize = 64 * 1024 * 1024;

/// Makes the threads that load assets as Bevy would, but with more stack:
/// while a glTF file waits for its textures, its thread starts on the next
/// file inside the same call, and with enough files waiting that overflows
/// the usual 2 MB.
fn start_loader_threads() {
    let threads = (available_parallelism() as f32 * 0.25).round() as usize;
    IoTaskPool::get_or_init(|| {
        TaskPoolBuilder::new()
            .num_threads(threads.clamp(1, 4))
            .stack_size(LOADER_STACK)
            .thread_name("IO Task Pool".to_owned())
            .build()
    });
}

/// Builds and runs the Bevy application.
pub fn run() {
    #[cfg(feature = "tools")]
    if let Some(reason) = mrow_script::refusal() {
        eprintln!("{reason}");
        std::process::exit(2);
    }
    memory::return_freed_memory();
    start_loader_threads();
    let mut app = App::new();
    #[cfg(feature = "raytracing")]
    mrow_gameplay::graphics::prepare_raytracing(&mut app);
    app
        // Closing the window during play saves first
        // (`mrow_gameplay::systems::exit_on_window_close`).
        .add_plugins(
            DefaultPlugins
                .build()
                // SDL reads controllers and wheels (`controls/pad.rs`).
                .disable::<GilrsPlugin>()
                .set(memory::render_plugin())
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
        .add_plugins(skein())
        .insert_resource(ClearColor(SKY_COLOR))
        // In-game ambient light comes from the sky (`environment`).
        .insert_resource(GlobalAmbientLight::NONE)
        .init_state::<AppState>()
        .insert_resource(UiTheme(create_dark_theme()))
        .add_plugins((FeathersPlugins, CarbonPlugin, UiPlugin, GameplayPlugin));
    #[cfg(windows)]
    app.add_systems(PreStartup, wine::silence_accessibility);
    // Writes `benchmark.txt` in the data folder when the game closes.
    #[cfg(feature = "tools")]
    app.add_plugins(BenchmarkPlugin);
    // Visits `MROW_SHOTS` targets and saves screenshots, then quits.
    #[cfg(feature = "tools")]
    app.add_plugins(mrow_gameplay::screenshots::ScreenshotTourPlugin);
    // Records each drive, or plays the one `MROW_REPLAY` names.
    #[cfg(feature = "tools")]
    app.add_plugins(mrow_gameplay::replay::ReplayPlugin);
    // Lets scripts in on the port `MROW_PORT` names.
    #[cfg(feature = "tools")]
    app.add_plugins(mrow_script::ScriptPlugin);
    #[cfg(all(windows, not(feature = "tools")))]
    app.add_systems(PostStartup, player_build::set_window_icon);
    app.run();
}

/// In dev builds Skein opens the port Blender talks to. A scripted run opens
/// its own instead, so that several games can run at once.
fn skein() -> SkeinPlugin {
    #[cfg(feature = "tools")]
    if mrow_script::port().is_some() {
        return SkeinPlugin { handle_brp: false };
    }
    SkeinPlugin::default()
}

fn maximize_primary_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    // Maximising would bring a screenshot or scripted run to the front.
    #[cfg(feature = "tools")]
    if mrow_gameplay::screenshots::touring() || mrow_script::port().is_some() {
        return;
    }
    window.set_maximized(true);
}
