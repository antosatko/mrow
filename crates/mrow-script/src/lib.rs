//! Scripting the running game, a developer tool: with `MROW_PORT` set it
//! listens on that local port for the methods in `api.rs`, and runs
//! WebAssembly scripts (`wasm.rs`) that use the same methods.
//! `tools/mrow.py` is the other end; `docs/scripting.md` the manual.

mod api;
mod events;
mod keys;
mod memory;
mod pad;
mod pilot;
mod props;
mod wasm;

use std::time::{Duration, Instant};

use bevy::{
    prelude::*,
    render::{RenderApp, diagnostic::RenderDiagnosticsPlugin},
    window::WindowResolution,
};
use bevy_remote::{
    BrpError, BrpResult, RemotePlugin, error_codes,
    http::{HostPort, RemoteHttpPlugin},
};
use mrow_gameplay::controls::PlayerPresence;
use serde_json::Value;

/// Variable naming the port to listen on.
const PORT_VARIABLE: &str = "MROW_PORT";
/// Variable with the seconds without a request after which the game quits,
/// so that one an agent forgot does not run on. 0 never quits.
const IDLE_VARIABLE: &str = "MROW_IDLE_QUIT";
const IDLE_DEFAULT: u64 = 900;
/// Variable `tools/mrow.py` sets for the games it starts.
const LAUNCHER_VARIABLE: &str = "MROW_LAUNCHER";
/// Variables that, set to `1`, let the player's keyboard, mouse and
/// controllers into the run, and pause it when its window loses focus.
const INPUT_VARIABLE: &str = "MROW_PLAYER_INPUT";
const FOCUS_VARIABLE: &str = "MROW_FOCUS_PAUSE";

/// The port this run is scripted through, if it is.
pub fn port() -> Option<u16> {
    std::env::var(PORT_VARIABLE).ok()?.parse().ok()
}

/// Why this run must not go on, if somebody set it up by hand: such games
/// ignore whose turn it is, how much memory is free and the quiet settings.
/// The screenshot tour and played recordings may choose their data folder.
pub fn refusal() -> Option<&'static str> {
    let set = |variable| std::env::var_os(variable).is_some_and(|value| !value.is_empty());
    let chosen_data = set("MROW_DATA") && !set("MROW_SHOTS") && !set("MROW_REPLAY");
    let by_hand = (set(PORT_VARIABLE) || chosen_data) && !set(LAUNCHER_VARIABLE);
    by_hand.then_some(
        "MROW_PORT and MROW_DATA are for tools/mrow.py. Start a test game with\n    \
         python tools/mrow.py start\n\
         or add a test to the one that runs with `queue FILE`; see docs/scripting.md.\n\
         If the tool fails, repair it rather than launching the game by hand.",
    )
}

fn switched_on(variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|value| value == "1")
}

/// Adds scripting when `MROW_PORT` is set.
pub struct ScriptPlugin;

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        let Some(port) = port() else {
            return;
        };
        let mut remote = RemotePlugin::default();
        for method in api::METHODS {
            remote = remote.with_method_main(
                method.name,
                move |In(params): In<Option<Value>>, world: &mut World| -> BrpResult {
                    world.resource_mut::<LastRequest>().0 = Instant::now();
                    (method.run)(world, &params.unwrap_or_default()).map_err(|message| BrpError {
                        code: error_codes::INVALID_PARAMS,
                        message,
                        data: None,
                    })
                },
            );
        }
        remote = remote.with_watching_method_main("mrow.events+watch", events::watch);
        let idle = (std::env::var(IDLE_VARIABLE).ok())
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or(IDLE_DEFAULT);
        // It must not take the keyboard from whoever works meanwhile.
        let mut windows = app.world_mut().query::<&mut Window>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.focused = false;
            // The same picture on every screen: tiling window managers leave
            // windows that cannot be resized alone.
            window.resolution = WindowResolution::new(1280, 720).with_scale_factor_override(1.0);
            window.resizable = false;
        }
        // Times each pass for `mrow.frames`; the screenshot tour may have it.
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        app.add_plugins((
            remote,
            RemoteHttpPlugin::default().with_port(port),
            events::plugin,
            keys::plugin,
            pad::plugin,
            pilot::plugin,
            wasm::plugin,
        ))
        .insert_resource(LastRequest(Instant::now()))
        .insert_resource(PlayerPresence {
            input: switched_on(INPUT_VARIABLE),
            pads_unfocused: false,
            pauses_unfocused: switched_on(FOCUS_VARIABLE),
        })
        .init_resource::<api::Tuned>()
        .add_systems(
            Last,
            move |mut quit: MessageWriter<AppExit>, last: Res<LastRequest>| {
                if idle > 0 && last.0.elapsed() > Duration::from_secs(idle) {
                    info!("Quitting: no script request for {idle} s");
                    quit.write(AppExit::Success);
                }
            },
        );
        // The render world gets a server too, on one fixed port for every
        // game. Nothing uses it, so it takes any that is free.
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(HostPort(0));
        }
        info!("Scripts may connect to port {port}");
    }
}

/// When something was last asked of the game.
#[derive(Resource)]
struct LastRequest(Instant);
