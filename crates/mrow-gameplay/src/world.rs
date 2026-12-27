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
    DriveRules, GameMode, GameSetup, GameStartMode,
    assets::asset_exists,
    camp::Camp,
    car::{CarDamage, CarTelemetry, StartPose},
    deliveries::Deliveries,
    persistence::{SaveData, load_game},
    pickups::FoundPickups,
    race::{RaceCar, RaceStart},
    railways::Returning,
    shops::{Scrap, SoldWares},
    swamp::Story,
    terrain::{ChunkCoord, READY_RADIUS, Terrain, TerrainChunk, TerrainChunks, TerrainFocus},
    transmitter::Transmitter,
    utilities::{StarterUtility, Utilities},
    vehicle::VehicleBuild,
    visits::Visits,
    weapons::Armory,
    weather::Weather,
};
use mrow_core::{state::AppState, storage::Storage};

/// The optional Blender-authored start area, placed on the ground at the
/// world origin.
pub const START_AREA_PATH: &str = "worlds/start.glb";

/// Place this component on a Blender Empty in `worlds/start.glb` to choose
/// where a new game's car starts and which way it faces (the Empty's -Y in
/// Blender, -Z in Bevy).
#[derive(Component, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Component, Default)]
#[type_path = "mrow::gameplay::world"]
pub struct CarSpawn;

/// The seed the next new game uses instead of a random one, then forgets.
#[derive(Resource, Debug, Default)]
pub(crate) struct ChosenSeed(pub Option<u32>);

/// Whether loading need not wait for the start area: it has finished
/// spawning, or it is not where the game starts.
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
    visits: ResMut<'w, Visits>,
    train: ResMut<'w, Returning>,
    deliveries: ResMut<'w, Deliveries>,
    transmitter: ResMut<'w, Transmitter>,
    story: ResMut<'w, Story>,
    weather: ResMut<'w, Weather>,
}

/// The kind of game being started.
struct Setup {
    mode: GameMode,
    rules: DriveRules,
    /// In a race, the car it is driven with.
    race_car: Option<RaceCar>,
}

impl Belongings<'_> {
    /// Sets everything for a drive: as `saved`, or a new run's.
    fn start(&mut self, saved: Option<&SaveData>, game: &Setup, seed: u32) {
        let mode = game.mode;
        // For trying builds out: `MROW_ALL_UPGRADES=1` starts a new run with
        // three of every upgrade.
        let all = std::env::var_os("MROW_ALL_UPGRADES").is_some_and(|value| value == "1");
        *self.armory = match saved {
            Some(save) => save.armory.clone(),
            None if all => Armory::copies(3),
            None => Armory::starter(),
        };
        let starter = self.starter.for_mode(mode);
        *self.utilities = match saved {
            Some(save) => save.utilities.clone(),
            None => match game.race_car {
                Some(RaceCar::Given { utilities, .. }) => {
                    let mut given = Utilities::default();
                    for utility in utilities {
                        given.add(*utility);
                    }
                    given
                }
                Some(RaceCar::Own { utility: false }) => Utilities::default(),
                _ => Utilities::starting(starter),
            },
        };
        if mode.is_zen() {
            // Zen saves from before utilities get them too.
            self.utilities.own_everything_peaceful();
            if saved.is_none() {
                self.utilities.add(crate::utilities::Utility::FloatRing);
                self.utilities.add(crate::utilities::Utility::RocketBoost);
            }
        }
        *self.found = saved.map(|save| save.found.clone()).unwrap_or_default();
        *self.scrap = saved.map(|save| save.scrap).unwrap_or_default();
        *self.sold = saved.map(|save| save.sold.clone()).unwrap_or_default();
        *self.visits = saved.map(|save| save.visits.clone()).unwrap_or_default();
        *self.deliveries = saved
            .map(|save| save.deliveries.clone())
            .unwrap_or_default();
        *self.transmitter = saved
            .map(|save| save.transmitter.clone())
            .unwrap_or_default();
        *self.story = saved.map(|save| save.story).unwrap_or_default();
        self.train.0 = saved.and_then(|save| save.raid);
        let clock = saved.map(|save| save.weather).unwrap_or_default();
        *self.weather = Weather::start(clock, seed, game.rules.weather);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn begin_loading(
    mut commands: Commands,
    storage: Res<Storage>,
    mut start_mode: ResMut<GameStartMode>,
    mut focus: ResMut<TerrainFocus>,
    mut telemetry: ResMut<CarTelemetry>,
    mut build: ResMut<VehicleBuild>,
    mut damage: ResMut<CarDamage>,
    mut loadout: ResMut<crate::weapons::Loadout>,
    mut belongings: Belongings,
    setup: Res<GameSetup>,
    mut race: RaceStart,
    mut mode: ResMut<GameMode>,
    mut rules: ResMut<DriveRules>,
    mut chosen_seed: ResMut<ChosenSeed>,
) {
    let saved = match *start_mode {
        GameStartMode::Load(slot) => load_game(&storage, slot),
        GameStartMode::NewGame => None,
    };
    // A save that broke since it was picked leaves a new game to start. Its
    // file may still be of use to someone, so it is set aside.
    if let GameStartMode::Load(slot) = *start_mode
        && saved.is_none()
    {
        warn!("{slot:?} cannot be loaded; starting a new game");
        storage.set_aside(slot.file());
        *start_mode = GameStartMode::NewGame;
    }
    // A new game drives the garage's build and loadout; a save brings its
    // own, and some races theirs.
    let mut durability = 1.0;
    if let Some(save) = &saved {
        *build = save.build;
        durability = save.durability;
        loadout.clone_from(&save.loadout);
        *mode = save.mode;
        *rules = save.rules;
    } else {
        *build = *setup.build(*mode);
        *rules = setup.rules;
    }
    let entry = mode.is_race().then_some(race.entry.0);
    let race_car = entry.map(|entry| entry.car.with(race.pick.0));
    if let Some(RaceCar::Given { build: given, .. }) = race_car {
        *build = given;
    }
    if let Some(entry) = entry {
        chosen_seed.0 = Some(entry.seed);
        *rules = DriveRules {
            weather: Some(entry.weather),
            ..default()
        };
    }
    // Zen drives with everything at the top, whatever was spent in the
    // garage (saves keep the budgeted build, so this applies on load too).
    if mode.is_zen() {
        *build = build.maxed();
    }
    *damage = CarDamage::new(build.tuning().durability);
    damage.current = damage.max * durability.max(0.05);
    let (seed, mut pose, odometer) = match &saved {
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
            chosen_seed.0.unwrap_or_else(new_seed),
            StartPose::default(),
            0.0,
        ),
    };
    chosen_seed.0 = None;
    let game = Setup {
        mode: *mode,
        rules: *rules,
        race_car,
    };
    belongings.start(saved.as_ref(), &game, seed);
    if let Some(hour) = entry.and_then(|entry| entry.hour) {
        belongings.weather.fixed_hour = Some(hour);
    }
    let terrain = entry.map_or_else(|| Terrain::new(seed), |entry| Terrain::new(entry.world()));
    if mode.is_race() {
        pose = race.begin(&terrain.height).unwrap_or(pose);
    } else {
        race.skip();
    }
    info!("Starting world {seed} at {:?}", pose.position);
    commands.insert_resource(terrain);
    commands.insert_resource(pose);
    *telemetry = CarTelemetry {
        odometer,
        ..default()
    };
    focus.0 = pose.position;

    let waits = *start_mode == GameStartMode::NewGame && !mode.is_race();
    commands.insert_resource(StartAreaReady(!waits));
}

/// Builds the start area with the chunk at the origin, so that it stands on
/// the ground there and streams with it. Races do without: their course may
/// lead over it.
pub(crate) fn spawn_start_area(
    mut commands: Commands,
    chunks: Query<(Entity, &TerrainChunk), Added<TerrainChunk>>,
    terrain: Res<Terrain>,
    mode: Res<GameMode>,
    asset_server: Res<AssetServer>,
    mut ready: ResMut<StartAreaReady>,
) {
    let home = ChunkCoord::containing(Vec3::ZERO);
    let Some((chunk, _)) = chunks.iter().find(|(_, chunk)| chunk.0 == home) else {
        return;
    };
    if mode.is_race() || !asset_exists(START_AREA_PATH) || !terrain.height.camp_stands() {
        ready.0 = true;
        return;
    }
    let center = home.center();
    let ground = terrain.height.height(0.0, 0.0);
    commands
        .spawn((
            Name::new("Start area"),
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(START_AREA_PATH))),
            Transform::from_xyz(-center.x, ground, -center.y),
            ChildOf(chunk),
        ))
        .insert(Camp)
        .observe(start_area_ready);
}

/// Uses an authored `CarSpawn` for a new game once the start area exists.
fn start_area_ready(
    _event: On<WorldInstanceReady>,
    mut ready: ResMut<StartAreaReady>,
    start_mode: Res<GameStartMode>,
    mode: Res<GameMode>,
    spawns: Query<Entity, With<CarSpawn>>,
    places: TransformHelper,
    mut pose: ResMut<StartPose>,
) {
    ready.0 = true;
    if *start_mode != GameStartMode::NewGame || mode.is_race() {
        return;
    }
    // Its `GlobalTransform` is not worked out yet.
    let spawn = spawns.iter().next();
    if let Some(Ok(spawn)) = spawn.map(|spawn| places.compute_global_transform(spawn)) {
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
    (spires, reefs, terrain): (
        Res<crate::spires::SpiresShown>,
        Res<crate::reefs::ReefRocks>,
        Res<Terrain>,
    ),
    mut next_state: ResMut<NextState<AppState>>,
) {
    if ready.0
        && chunks.ready_around(focus.0, READY_RADIUS)
        && spires.ready_around(focus.0, &terrain)
        && reefs.ready_around(focus.0, &terrain)
        && warmth.ready()
    {
        info!(
            "Terrain is ready ({} chunks); entering play",
            chunks.loaded_count()
        );
        next_state.set(AppState::InGame);
    }
}

pub(crate) fn new_seed() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    (nanos ^ (nanos >> 32)) as u32
}
