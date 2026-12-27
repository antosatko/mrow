//! Gameplay plugin composition and system ordering.

mod assets;
pub mod audio;
pub mod bosses;
mod bridges;
pub mod camera;
mod camp;
pub mod car;
pub mod console;
pub mod controls;
mod day;
pub mod deliveries;
mod draw_order;
mod enemies;
mod environment;
mod fireflies;
pub mod graphics;
mod hunters;
pub mod journal;
mod lamps;
pub mod layers;
pub mod loading;
mod mode;
pub mod navigation;
pub mod notifications;
mod particles;
pub mod parts;
mod persistence;
pub mod pickups;
mod places;
mod praise;
mod preferences;
pub mod race;
mod railings;
pub mod railways;
mod ramp_trucks;
mod random;
pub mod reefs;
mod render_scale;
pub mod replay;
pub mod screenshots;
pub mod settings;
mod sheet;
mod ships;
pub mod shops;
mod spires;
mod swamp;
mod systems;
pub mod terrain;
mod textures;
pub mod threats;
pub mod transmitter;
mod tuning;
mod tunnels;
pub mod ui_stack;
pub mod utilities;
pub mod vehicle;
pub mod visits;
mod warmup;
pub mod weapons;
pub mod weather;
pub mod world;

use avian3d::prelude::*;
use bevy::prelude::*;

use mrow_core::{UiSet, state::AppState};

pub use enemies::{Front, Siege};
pub use fireflies::Gathering;
pub use mode::{DriveRules, GameMode, GameSetup, Threat};
pub use persistence::{
    MAX_SAVE_NAME_CHARS, SaveAction, SaveRequest, SaveSlot, SaveSlots, SaveSummary, has_saved_game,
};
pub use swamp::{
    Act, BodyPrompt, Errand, Event as SwampEvent, Fate, Grudge, Line as GhostLine, LostPart, Story,
};
pub use systems::{ExitRequest, ExitTarget};

/// Selects whether a new gameplay session restores a save slot or starts a
/// new world.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStartMode {
    Load(SaveSlot),
    NewGame,
}

/// Gameplay work in `Update`: reading driver input, then simulation-side
/// bookkeeping. Both run after UI input and before UI projection.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplaySet {
    Input,
    Simulation,
}

pub struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            PhysicsPlugins::default().with_collision_hooks::<car::CarContactHooks>(),
            (textures::TexturesPlugin, terrain::TerrainPlugin),
            car::CarPlugin,
            camera::CameraPlugin,
            praise::PraisePlugin,
            environment::EnvironmentPlugin,
            (
                particles::ParticlesPlugin,
                warmup::WarmupPlugin,
                loading::LoadingPlugin,
            ),
            weapons::WeaponsPlugin,
            pickups::PickupsPlugin,
            (
                navigation::NavigationPlugin,
                shops::ShopsPlugin,
                utilities::UtilitiesPlugin,
                weather::WeatherPlugin,
            ),
            (
                places::PlacesPlugin,
                transmitter::plugin,
                deliveries::plugin,
                fireflies::plugin,
                swamp::plugin,
            ),
            (
                (graphics::plugin, render_scale::plugin, lamps::plugin),
                bridges::BridgesPlugin,
                tunnels::TunnelsPlugin,
                railings::RailingsPlugin,
                ramp_trucks::RampTrucksPlugin,
                railways::RailwaysPlugin,
                spires::SpiresPlugin,
                reefs::ReefsPlugin,
                ships::ShipsPlugin,
            ),
            (
                console::ConsolePlugin,
                controls::pad::plugin,
                journal::plugin,
            ),
            (
                enemies::EnemiesPlugin,
                hunters::HuntersPlugin,
                race::RacePlugin,
                bosses::plugin,
                threats::plugin,
            ),
            audio::AudioPlugin,
        ))
        .register_type::<world::CarSpawn>()
        .insert_resource(GameStartMode::NewGame)
        .init_resource::<GameMode>()
        .init_resource::<DriveRules>()
        .init_resource::<world::ChosenSeed>()
        .init_resource::<ui_stack::UiStack>()
        .init_resource::<settings::PlayerSettings>()
        .init_resource::<controls::Keybinds>()
        .init_resource::<ExitRequest>()
        .init_resource::<SaveRequest>()
        .init_resource::<SaveSlots>()
        .init_resource::<car::CarControls>()
        .init_resource::<car::EngineCut>()
        .init_resource::<vehicle::VehicleBuild>()
        .init_resource::<GameSetup>()
        .add_message::<notifications::GameNotice>()
        .configure_sets(
            Update,
            (
                UiSet::Input,
                GameplaySet::Input,
                GameplaySet::Simulation,
                UiSet::Projection,
            )
                .chain(),
        )
        .add_systems(
            Startup,
            (
                controls::load_keybinds,
                preferences::load_settings,
                persistence::refresh_save_slots,
            ),
        )
        .add_systems(Last, (controls::save_keybinds, preferences::save_settings))
        .add_systems(OnEnter(AppState::Load), persistence::refresh_save_slots)
        // Overlays never carry over into the next game (as after loading a
        // save from the in-game load window).
        .add_systems(
            OnEnter(AppState::Loading),
            (
                |mut ui: ResMut<ui_stack::UiStack>| ui.reset(),
                world::begin_loading,
            ),
        )
        .add_systems(
            Update,
            (
                world::spawn_start_area.run_if(|state: Res<State<AppState>>| {
                    matches!(state.get(), AppState::Loading | AppState::InGame)
                }),
                world::finish_loading.run_if(in_state(AppState::Loading)),
                camp::set_out,
            )
                .chain(),
        )
        .add_systems(
            OnEnter(AppState::InGame),
            (persistence::refresh_save_slots, persistence::reset_autosave),
        )
        .init_resource::<persistence::Autosave>()
        .add_systems(First, systems::exit_on_window_close)
        .add_systems(
            Update,
            (persistence::apply_save_request, systems::sync_physics_pause),
        )
        .add_systems(
            Update,
            (
                systems::save_and_quit_key.in_set(GameplaySet::Input),
                persistence::autosave.after(GameplaySet::Simulation),
                systems::exit_game.after(GameplaySet::Simulation),
            )
                .run_if(in_state(AppState::InGame)),
        );
    }
}
