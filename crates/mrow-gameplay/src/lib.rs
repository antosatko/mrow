//! Gameplay plugin composition and system ordering.

mod assets;
pub mod audio;
mod bridges;
pub mod camera;
pub mod car;
pub mod console;
pub mod controls;
mod enemies;
mod environment;
pub mod layers;
pub mod loading;
pub mod navigation;
pub mod notifications;
mod persistence;
pub mod pickups;
mod places;
mod praise;
mod preferences;
mod railings;
mod ramp_trucks;
pub mod settings;
pub mod shops;
mod systems;
pub mod terrain;
pub mod ui_stack;
pub mod utilities;
pub mod vehicle;
mod warmup;
pub mod weapons;
pub mod weather;
pub mod world;

use avian3d::prelude::*;
use bevy::prelude::*;

use mrow_core::{UiSet, state::AppState};

pub use persistence::{
    MAX_SAVE_NAME_CHARS, SaveAction, SaveRequest, SaveSlot, SaveSlots, SaveSummary, has_saved_game,
};
pub use systems::{ExitRequest, ExitTarget};

/// Selects whether a new gameplay session restores a save slot or starts a
/// new world.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStartMode {
    Load(SaveSlot),
    NewGame,
}

/// How a drive plays. Picked from the main menu for a new game and saved
/// with it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    /// Enemies, damage, collisions, and a build within the vehicle's budget.
    #[default]
    Standard,
    /// Free exploration: every stat at the top level, a stash of every
    /// upgrade, no enemies, no damage, and the car passes through trees,
    /// rocks, and buildings without being slowed or knocked.
    Zen,
}

impl GameMode {
    pub fn is_zen(self) -> bool {
        self == Self::Zen
    }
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
            terrain::TerrainPlugin,
            car::CarPlugin,
            camera::CameraPlugin,
            praise::PraisePlugin,
            environment::EnvironmentPlugin,
            (warmup::WarmupPlugin, loading::LoadingPlugin),
            weapons::WeaponsPlugin,
            pickups::PickupsPlugin,
            (
                navigation::NavigationPlugin,
                shops::ShopsPlugin,
                utilities::UtilitiesPlugin,
                weather::WeatherPlugin,
            ),
            places::PlacesPlugin,
            (
                bridges::BridgesPlugin,
                railings::RailingsPlugin,
                ramp_trucks::RampTrucksPlugin,
            ),
            console::ConsolePlugin,
            enemies::EnemiesPlugin,
            audio::AudioPlugin,
        ))
        .register_type::<world::CarSpawn>()
        .insert_resource(GameStartMode::NewGame)
        .init_resource::<GameMode>()
        .init_resource::<world::ChosenSeed>()
        .init_resource::<ui_stack::UiStack>()
        .init_resource::<settings::PlayerSettings>()
        .init_resource::<controls::Keybinds>()
        .init_resource::<ExitRequest>()
        .init_resource::<SaveRequest>()
        .init_resource::<SaveSlots>()
        .init_resource::<car::CarControls>()
        .init_resource::<vehicle::VehicleBuild>()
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
            world::finish_loading.run_if(in_state(AppState::Loading)),
        )
        .add_systems(
            OnEnter(AppState::InGame),
            (
                persistence::refresh_save_slots,
                persistence::reset_new_drive_saved,
            ),
        )
        .init_resource::<persistence::NewDriveSaved>()
        .add_systems(First, systems::exit_on_window_close)
        .add_systems(
            Update,
            (persistence::apply_save_request, systems::sync_physics_pause),
        )
        .add_systems(
            Update,
            (
                systems::save_and_quit_key.in_set(GameplaySet::Input),
                persistence::autosave_new_drive.after(GameplaySet::Simulation),
                systems::exit_game.after(GameplaySet::Simulation),
            )
                .run_if(in_state(AppState::InGame)),
        );
    }
}
