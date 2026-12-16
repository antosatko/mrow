//! Starting a game: picks the seed and start pose (new or saved), loads the
//! optional Blender start area, waits for the nearby terrain, then enters
//! play.

use bevy::{
    ecs::system::SystemParam,
    gltf::GltfAssetLabel,
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};

use crate::{
    GameMode, GameStartMode,
    assets::asset_exists,
    car::{CarDamage, CarTelemetry, StartPose},
    persistence::{SaveData, load_game},
    pickups::FoundPickups,
    shops::{Scrap, SoldWares},
    terrain::{READY_RADIUS, Terrain, TerrainChunks, TerrainFocus},
    utilities::{StarterUtility, Utilities},
    vehicle::VehicleBuild,
    weapons::{Armory, Upgrade},
    weather::Weather,
};
use mrow_core::{state::AppState, storage::Storage};

/// The optional Blender-authored start area, placed at the world origin.
pub const START_AREA_PATH: &str = "worlds/start.glb";

/// Place this component on a Blender Empty in `worlds/start.glb` to choose
/// where a new game's car starts and which way it faces (the Empty's -Y in
/// Blender, -Z in Bevy).
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component, Default)]
#[type_path = "mrow::gameplay::world"]
pub struct CarSpawn;

/// How many of every upgrade a new zen drive starts with.
const ZEN_UPGRADES: usize = 20;

/// The seed the next new game uses instead of a random one, then forgets.
#[derive(Resource, Debug, Default)]
pub(crate) struct ChosenSeed(pub Option<u32>);

/// Whether the start area has finished spawning (or there is none).
#[derive(Resource, Debug, Default)]
pub(crate) struct StartAreaReady(bool);

/// What the player has gathered on a drive, apart from the gun, and the
/// weather it has come to.
#[derive(SystemParam)]
pub(crate) struct Belongings<'w> {
    armory: ResMut<'w, Armory>,
    found: ResMut<'w, FoundPickups>,
    starter: Res<'w, StarterUtility>,
    utilities: ResMut<'w, Utilities>,
    scrap: ResMut<'w, Scrap>,
    sold: ResMut<'w, SoldWares>,
    weather: ResMut<'w, Weather>,
}

impl Belongings<'_> {
    /// Sets everything for a drive: as `saved`, or a new run's.
    fn start(&mut self, saved: Option<&SaveData>, mode: GameMode, seed: u32) {
        // For trying builds out: `MROW_ALL_UPGRADES=1` starts a new run with
        // three of every upgrade.
        let all = std::env::var_os("MROW_ALL_UPGRADES").is_some_and(|value| value == "1");
        let copies = |count: usize| Armory {
            stash: Upgrade::ALL
                .into_iter()
                .flat_map(|upgrade| std::iter::repeat_n(upgrade, count))
                .collect(),
        };
        *self.armory = match saved {
            Some(save) => save.armory.clone(),
            None if mode.is_zen() => copies(ZEN_UPGRADES),
            None if all => copies(3),
            None => Armory::starter(),
        };
        let starter = self.starter.0;
        *self.utilities = match saved {
            Some(save) => save.utilities.clone(),
            None => Utilities::starting(starter),
        };
        if mode.is_zen() {
            // Zen saves from before utilities get them too.
            self.utilities.own_everything();
        }
        *self.found = saved.map(|save| save.found.clone()).unwrap_or_default();
        *self.scrap = saved.map(|save| save.scrap).unwrap_or_default();
        *self.sold = saved.map(|save| save.sold.clone()).unwrap_or_default();
        let clock = saved.map(|save| save.weather).unwrap_or_default();
        *self.weather = Weather::start(clock, seed);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn begin_loading(
    mut commands: Commands,
    storage: Res<Storage>,
    start_mode: Res<GameStartMode>,
    asset_server: Res<AssetServer>,
    mut focus: ResMut<TerrainFocus>,
    mut telemetry: ResMut<CarTelemetry>,
    mut build: ResMut<VehicleBuild>,
    mut damage: ResMut<CarDamage>,
    mut loadout: ResMut<crate::weapons::Loadout>,
    mut belongings: Belongings,
    mut mode: ResMut<GameMode>,
    mut chosen_seed: ResMut<ChosenSeed>,
) {
    let chosen_seed = chosen_seed.0.take();
    let saved = match *start_mode {
        GameStartMode::Load(slot) => load_game(&storage, slot),
        GameStartMode::NewGame => None,
    };
    // A new game drives the garage's build and loadout; a save brings its
    // own.
    let mut durability = 1.0;
    if let Some(save) = &saved {
        *build = save.build;
        durability = save.durability;
        loadout.clone_from(&save.loadout);
        *mode = save.mode;
    }
    // Zen drives with everything at the top, whatever was spent in the
    // garage (saves keep the budgeted build, so this applies on load too).
    if mode.is_zen() {
        *build = build.maxed();
    }
    *damage = CarDamage::new(build.tuning().durability);
    damage.current = damage.max * durability.max(0.05);
    let (seed, pose, odometer) = match &saved {
        Some(save) => (
            save.seed,
            StartPose {
                position: save.position,
                yaw: save.yaw,
                exact: true,
            },
            save.odometer,
        ),
        None => (
            chosen_seed.unwrap_or_else(new_seed),
            StartPose::default(),
            0.0,
        ),
    };
    belongings.start(saved.as_ref(), *mode, seed);
    info!("Starting world {seed} at {:?}", pose.position);
    commands.insert_resource(Terrain::new(seed));
    commands.insert_resource(pose);
    *telemetry = CarTelemetry {
        odometer,
        ..default()
    };
    focus.0 = pose.position;

    let has_start_area = asset_exists(START_AREA_PATH);
    commands.insert_resource(StartAreaReady(!has_start_area));
    if has_start_area {
        commands
            .spawn((
                Name::new("Start area"),
                WorldAssetRoot(
                    asset_server.load(GltfAssetLabel::Scene(0).from_asset(START_AREA_PATH)),
                ),
                DespawnOnExit::<AppState>(AppState::InGame),
            ))
            .observe(start_area_ready);
    }
}

/// Uses an authored `CarSpawn` for a new game once the start area exists.
fn start_area_ready(
    _event: On<WorldInstanceReady>,
    mut ready: ResMut<StartAreaReady>,
    start_mode: Res<GameStartMode>,
    spawns: Query<&GlobalTransform, With<CarSpawn>>,
    mut pose: ResMut<StartPose>,
) {
    ready.0 = true;
    if *start_mode != GameStartMode::NewGame {
        return;
    }
    if let Some(spawn) = spawns.iter().next() {
        let (_, rotation, translation) = spawn.to_scale_rotation_translation();
        *pose = StartPose {
            position: translation,
            yaw: crate::car::heading(rotation),
            exact: true,
        };
    }
}

pub(crate) fn finish_loading(
    ready: Res<StartAreaReady>,
    warmth: Res<crate::warmup::Warmth>,
    chunks: Res<TerrainChunks>,
    focus: Res<TerrainFocus>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if ready.0 && chunks.ready_around(focus.0, READY_RADIUS) && warmth.ready() {
        info!(
            "Terrain is ready ({} chunks); entering play",
            chunks.loaded_count()
        );
        next_state.set(AppState::InGame);
    }
}

fn new_seed() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    (nanos ^ (nanos >> 32)) as u32
}
