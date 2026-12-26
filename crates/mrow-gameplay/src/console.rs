//! The developer console's commands. The UI hands a typed line over in
//! `ConsoleRequest`; this parses it (`console/command.rs`), carries it out,
//! and records the result in `ConsoleLog`, which the console window shows.
//! `tp` finds the nearest biome or place of a kind (`console/search.rs`) and
//! holds the car there until the ground under it has loaded. `map` exports
//! the terrain around the car (`terrain/export.rs`) on a background thread.
//! A `tp` line started with `&` finishes its search in the background if it
//! takes long (`console/background.rs`).
//! Enemies are asked for through `EnemyOrders`, since the drive is paused
//! while the console is open.

mod background;
mod command;
mod pace;
mod search;

use std::{
    path::PathBuf,
    sync::{Mutex, mpsc},
};

use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};
use mrow_core::{state::AppState, storage::Storage};

use crate::{
    GameMode, GameStartMode, GameplaySet,
    audio::{Score, SoundCue},
    camera::{Freecam, FreecamRequest},
    car::{Car, CarDamage, heading, swap_car, upright},
    enemies::{Enemy, EnemyOrders},
    fireflies::Gathering,
    particles::Demo,
    ships::{Raft, RaftOrder, RaftTask},
    shops::Scrap,
    swamp::GhostOrders,
    terrain::{
        BIG_RIVER_WIDTH, Biome, MapRequest, SiteKind, Terrain, TerrainChunks, TerrainHeight,
        WATER_LEVEL, export_map,
    },
    tuning,
    utilities::{Utilities, Utility},
    vehicle::VehicleModel,
    weapons::{Armory, Upgrade},
    weather::{Weather, WeatherKind},
    world::ChosenSeed,
};

use background::{BackgroundSearch, run_background_search};
use command::{Command, Heard, parse};
pub use command::{CommandName, ParseError, TeleportTarget};
use pace::Pace;

/// Lines the log keeps.
const LOG_LINES: usize = 40;
/// Height above the ground the car is dropped from after a teleport.
const DROP: f32 = 1.5;

pub struct ConsolePlugin;

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConsoleRequest>()
            .init_resource::<ConsoleLog>()
            .init_resource::<TeleportHold>()
            .init_resource::<MapExport>()
            .init_resource::<BackgroundSearch>()
            .init_resource::<Cheats>()
            .add_systems(OnExit(AppState::InGame), reset_time_scale)
            .add_systems(OnEnter(AppState::Loading), reset_console)
            .add_systems(
                Update,
                (
                    run_console_command,
                    run_background_search,
                    hold_teleported_car,
                    finish_map_export,
                )
                    .chain()
                    .in_set(GameplaySet::Input)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// A line the player entered in the console, waiting to be run.
#[derive(Resource, Debug, Default)]
pub struct ConsoleRequest(pub Option<String>);

/// Runs `line` at once, for scripts. `None` if it leaves nothing to say.
pub fn run_line(world: &mut World, line: &str) -> Option<ConsoleOutcome> {
    let request = Some(line.to_owned());
    let waiting = std::mem::replace(&mut world.resource_mut::<ConsoleRequest>().0, request);
    if let Err(error) = world.run_system_cached(run_console_command) {
        error!("Could not run a console line: {error}");
        return None;
    }
    world.resource_mut::<ConsoleRequest>().0 = waiting;
    let (ran, outcome) = world.resource::<ConsoleLog>().entries.last()?;
    (ran == line.trim()).then(|| outcome.clone())
}

/// What running a line did, for the UI to word.
#[derive(Clone, Debug, PartialEq)]
pub enum ConsoleOutcome {
    /// Every command, or what one does.
    Help(Option<CommandName>),
    Error(ParseError),
    /// There is no car to do that with.
    NoCar,
    /// The car moved `distance` metres to `target`.
    Teleported {
        target: TeleportTarget,
        distance: f32,
    },
    /// The car moved `distance` metres to this point.
    TeleportedTo {
        at: Vec2,
        distance: f32,
    },
    /// No `target` within the search range.
    NotFound(TeleportTarget),
    /// The search for `target` goes on in the background; the car is taken
    /// there when it is found.
    Searching(TeleportTarget),
    /// This line, running in the background, was stopped; `None` if nothing
    /// was running.
    Stopped(Option<String>),
    Position {
        at: Vec3,
        seed: u32,
        biome: Biome,
    },
    /// A map export of a `span`-metre square started.
    MapStarted {
        span: f32,
    },
    /// An export is still being written.
    MapBusy,
    /// The export was written to this folder.
    MapSaved(PathBuf),
    /// The export failed; holds why.
    MapFailed(String),
    /// This world's seed.
    Seed(u32),
    /// A new drive in this seed's world is starting.
    NewWorld(u32),
    /// The car's new speed, in km/h.
    Speed(f32),
    Time(f32),
    Repaired,
    /// The car driven now.
    Swapped(VehicleModel),
    /// Whether the car can now be damaged.
    God(bool),
    /// Whether enemies now arrive by themselves.
    Enemies(bool),
    /// `count` of each of so many upgrades went into the stash; `upgrade` is
    /// set when it was only one.
    Given {
        upgrade: Option<Upgrade>,
        count: usize,
    },
    /// A utility, or all of them, now belongs to the player.
    Utility(Option<Utility>),
    /// Scrap the player has now.
    Scrap(u32),
    Spawning(usize),
    /// Raiders attack this town once the console closes.
    Siege,
    /// The car is in no town.
    NoTown,
    /// So many enemies are about to be wrecked.
    Killed(usize),
    /// This mode has no enemies.
    NoEnemies,
    /// The command would decide the race.
    NotInRace,
    /// Whether the camera now flies free.
    Freecam(bool),
    /// Renderer numbers and what they are now.
    Tuned(Vec<(String, f32)>),
    /// The weather that will stay, or that it changes by itself again.
    Weather(Option<WeatherKind>),
    /// The hour that will stay, or that the day goes by again.
    Hour(Option<f32>),
    /// A sound was played, or the score changed.
    Heard,
    /// An effect plays ahead of the car once the console closes.
    Effect,
    /// Fireflies gather `distance` metres from the car, `turn` degrees to the
    /// right of where it faces.
    Fireflies {
        at: Vec3,
        distance: f32,
        turn: f32,
    },
    /// The ghost of the swamp was moved on.
    Ghost,
    /// Fireflies gather in Survival only.
    NoGathering,
    /// No spot near the car where they would.
    NoSwamp,
    /// Whether a raft goes out, or comes back, once the console closes.
    Raft(bool),
    /// No ship with a raft is near.
    NoRaft,
}

/// What the console has switched on for this drive.
#[derive(Resource, Debug, Default)]
pub(crate) struct Cheats {
    /// Nothing damages the car.
    pub god: bool,
}

/// The map export being written, if any.
#[derive(Resource, Default)]
struct MapExport(Option<Mutex<mpsc::Receiver<Result<PathBuf, String>>>>);

/// Lines run and their outcomes, oldest first.
#[derive(Resource, Debug, Default)]
pub struct ConsoleLog {
    pub entries: Vec<(String, ConsoleOutcome)>,
    /// The line still running in the background, if any.
    pub running: Option<String>,
}

impl ConsoleLog {
    fn push(&mut self, line: String, outcome: ConsoleOutcome) {
        self.entries.push((line, outcome));
        let excess = self.entries.len().saturating_sub(LOG_LINES);
        self.entries.drain(..excess);
    }
}

/// Where a teleported car is held until the chunks around it have loaded,
/// so it does not fall through ground that has no collider yet.
#[derive(Resource, Debug, Default)]
pub struct TeleportHold(Option<Transform>);

impl TeleportHold {
    /// Whether a car is still held for its destination to load.
    pub fn waiting(&self) -> bool {
        self.0.is_some()
    }

    /// Holds the car at `place` until the land there has loaded.
    pub fn hold_at(&mut self, place: Transform) {
        self.0 = Some(place);
    }
}

fn reset_console(
    mut log: ResMut<ConsoleLog>,
    mut request: ResMut<ConsoleRequest>,
    mut hold: ResMut<TeleportHold>,
    mut export: ResMut<MapExport>,
    mut cheats: ResMut<Cheats>,
    mut search: ResMut<BackgroundSearch>,
) {
    export.0 = None;
    search.stop();
    log.entries.clear();
    log.running = None;
    request.0 = None;
    hold.0 = None;
    *cheats = Cheats::default();
}

/// The menus and the next drive run at normal speed.
fn reset_time_scale(mut time: ResMut<Time<Virtual>>) {
    time.set_relative_speed(1.0);
}

/// Everything the commands read and change.
#[derive(SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    terrain: Res<'w, Terrain>,
    storage: Res<'w, Storage>,
    mode: ResMut<'w, GameMode>,
    hold: ResMut<'w, TeleportHold>,
    export: ResMut<'w, MapExport>,
    search: ResMut<'w, BackgroundSearch>,
    cheats: ResMut<'w, Cheats>,
    damage: ResMut<'w, CarDamage>,
    armory: ResMut<'w, Armory>,
    utilities: ResMut<'w, Utilities>,
    scrap: ResMut<'w, Scrap>,
    orders: ResMut<'w, EnemyOrders>,
    weather: ResMut<'w, Weather>,
    score: ResMut<'w, Score>,
    cues: MessageWriter<'w, SoundCue>,
    demo: ResMut<'w, Demo>,
    gathering: ResMut<'w, Gathering>,
    ghost: ResMut<'w, GhostOrders>,
    freecam: Res<'w, Freecam>,
    freecam_request: ResMut<'w, FreecamRequest>,
    time: ResMut<'w, Time<Virtual>>,
    start_mode: ResMut<'w, GameStartMode>,
    chosen_seed: ResMut<'w, ChosenSeed>,
    next_state: ResMut<'w, NextState<AppState>>,
    car: Query<'w, 's, (&'static Transform, &'static mut LinearVelocity), With<Car>>,
    enemies: Query<'w, 's, (), With<Enemy>>,
    rafts: Query<'w, 's, (), With<Raft>>,
    raft_orders: MessageWriter<'w, RaftOrder>,
}

fn run_console_command(
    mut request: ResMut<ConsoleRequest>,
    mut log: ResMut<ConsoleLog>,
    mut game: Game,
) {
    let Some(line) = request.0.take() else {
        return;
    };
    let line = line.trim().trim_matches('`').trim().to_string();
    if line.is_empty() {
        return;
    }
    let (background, rest) = match line.strip_prefix(background::PREFIX) {
        Some(rest) => (true, rest.trim()),
        None => (false, line.as_str()),
    };
    let outcome = match parse(rest) {
        Err(error) => ConsoleOutcome::Error(error),
        Ok(Command::Clear) => {
            log.entries.clear();
            return;
        }
        Ok(Command::Teleport(target)) if background => game.teleport_later(&line, target),
        // Other commands finish at once, or already in the background.
        Ok(command) => game.run(command),
    };
    log.push(line, outcome);
}

impl Game<'_, '_> {
    fn run(&mut self, command: Command) -> ConsoleOutcome {
        let cheats = matches!(
            command,
            Command::Teleport(_)
                | Command::TeleportTo(_)
                | Command::Speed(_)
                | Command::Car(_)
                | Command::Raft(_)
                | Command::Time(_)
                | Command::Util(_)
                | Command::Weather(_)
                | Command::Hour(_)
        );
        if cheats && self.mode.is_race() {
            return ConsoleOutcome::NotInRace;
        }
        // A new destination replaces one still being looked for.
        if matches!(command, Command::Teleport(_) | Command::TeleportTo(_)) {
            self.search.stop();
        }
        match command {
            Command::Help(name) => ConsoleOutcome::Help(name),
            Command::Stop => ConsoleOutcome::Stopped(self.search.stop()),
            // Handled by the caller, which owns the log.
            Command::Clear => ConsoleOutcome::Help(Some(CommandName::Clear)),
            Command::Teleport(target) => {
                let Ok((car, _)) = self.car.single() else {
                    return ConsoleOutcome::NoCar;
                };
                teleport(target, car, &self.terrain, &mut self.hold)
            }
            Command::TeleportTo(at) => {
                let Ok((car, _)) = self.car.single() else {
                    return ConsoleOutcome::NoCar;
                };
                self.hold.0 = Some(dropped_at(&self.terrain.height, at, heading(car.rotation)));
                ConsoleOutcome::TeleportedTo {
                    at,
                    distance: car.translation.xz().distance(at),
                }
            }
            Command::Position => {
                let Ok((car, _)) = self.car.single() else {
                    return ConsoleOutcome::NoCar;
                };
                let at = car.translation;
                ConsoleOutcome::Position {
                    at,
                    seed: self.terrain.seed,
                    biome: self.terrain.height.biomes.dominant(at.x, at.z),
                }
            }
            Command::Raft(_) if self.rafts.is_empty() => ConsoleOutcome::NoRaft,
            Command::Raft(task) => {
                self.raft_orders.write(RaftOrder { ship: None, task });
                ConsoleOutcome::Raft(task != RaftTask::Home)
            }
            Command::Map(span) => self.export_map(span),
            Command::Seed(None) => ConsoleOutcome::Seed(self.terrain.seed),
            Command::Seed(Some(seed)) => {
                self.chosen_seed.0 = Some(seed);
                // A race is run in its own world.
                if self.mode.is_race() {
                    *self.mode = GameMode::default();
                }
                *self.start_mode = GameStartMode::NewGame;
                self.next_state.set(AppState::Loading);
                ConsoleOutcome::NewWorld(seed)
            }
            Command::Speed(speed) => {
                let Ok((car, mut velocity)) = self.car.single_mut() else {
                    return ConsoleOutcome::NoCar;
                };
                velocity.0 = car.forward() * speed / 3.6;
                ConsoleOutcome::Speed(speed)
            }
            Command::Time(scale) => {
                self.time.set_relative_speed(scale);
                ConsoleOutcome::Time(scale)
            }
            Command::Repair(share) => {
                self.damage.current = self.damage.max * share;
                ConsoleOutcome::Repaired
            }
            Command::Car(_) if self.car.is_empty() => ConsoleOutcome::NoCar,
            Command::Car(model) => {
                self.commands.run_system_cached_with(swap_car, model);
                ConsoleOutcome::Swapped(model)
            }
            Command::God(on) => {
                self.cheats.god = on.unwrap_or(!self.cheats.god);
                ConsoleOutcome::God(self.cheats.god)
            }
            Command::Give(upgrades, count) => {
                for upgrade in &upgrades {
                    let copies = std::iter::repeat_n(*upgrade, count);
                    self.armory.stash.extend(copies);
                }
                ConsoleOutcome::Given {
                    upgrade: (upgrades.len() == 1).then(|| upgrades[0]),
                    count,
                }
            }
            Command::Util(Some(utility)) => {
                self.utilities.add(utility);
                self.utilities.fit(utility);
                ConsoleOutcome::Utility(Some(utility))
            }
            Command::Util(None) => {
                self.utilities.own_everything();
                ConsoleOutcome::Utility(None)
            }
            Command::Scrap(amount) => {
                self.scrap.0 = self.scrap.0.saturating_add(amount);
                ConsoleOutcome::Scrap(self.scrap.0)
            }
            Command::Enemies(_)
            | Command::Spawn(_)
            | Command::SpawnTank
            | Command::SpawnHeli(_)
            | Command::Siege
            | Command::Kill(_)
                if !self.mode.has_enemies() =>
            {
                ConsoleOutcome::NoEnemies
            }
            Command::Enemies(on) => {
                let on = on.unwrap_or(self.orders.stay_away);
                self.orders.stay_away = !on;
                ConsoleOutcome::Enemies(on)
            }
            Command::Spawn(count) => {
                self.orders.spawn = count;
                ConsoleOutcome::Spawning(count)
            }
            Command::Siege => {
                let Ok((car, _)) = self.car.single() else {
                    return ConsoleOutcome::NoCar;
                };
                let town = self.terrain.height.town_near(car.translation.xz());
                if town.is_none() {
                    return ConsoleOutcome::NoTown;
                }
                self.orders.siege = true;
                ConsoleOutcome::Siege
            }
            Command::SpawnTank => {
                self.orders.tank = true;
                ConsoleOutcome::Spawning(1)
            }
            Command::SpawnHeli(caller) => {
                self.orders.called = Some(caller);
                ConsoleOutcome::Spawning(1)
            }
            Command::Weather(kind) => {
                self.weather.force(kind);
                ConsoleOutcome::Weather(kind)
            }
            Command::Hour(hour) => {
                self.weather.fixed_hour = hour;
                ConsoleOutcome::Hour(hour)
            }
            Command::Hear(heard) => {
                match heard {
                    Heard::Sound(sfx) => {
                        self.cues.write(SoundCue::flat(sfx));
                    }
                    Heard::Score(movement) => self.score.0 = movement,
                }
                ConsoleOutcome::Heard
            }
            Command::Fx(show) => {
                self.demo.start(show);
                ConsoleOutcome::Effect
            }
            Command::Fireflies | Command::Ghost(_) if !self.mode.has_enemies() => {
                ConsoleOutcome::NoGathering
            }
            Command::Fireflies => {
                let Ok((car, _)) = self.car.single() else {
                    return ConsoleOutcome::NoCar;
                };
                let from = car.translation.xz();
                let Some(at) = self.gathering.call(&self.terrain, from) else {
                    return ConsoleOutcome::NoSwamp;
                };
                let way = at.xz() - from;
                ConsoleOutcome::Fireflies {
                    at,
                    distance: way.length(),
                    turn: car.forward().xz().angle_to(way).to_degrees(),
                }
            }
            Command::Ghost(order) => {
                self.ghost.0 = Some(order);
                ConsoleOutcome::Ghost
            }
            Command::Tune(values) => {
                for (name, value) in &values {
                    tuning::set(name, *value);
                }
                ConsoleOutcome::Tuned(if values.is_empty() {
                    tuning::list()
                } else {
                    values
                })
            }
            Command::Freecam(on) => {
                let on = on.unwrap_or(!self.freecam.flying());
                self.freecam_request.0 = Some(on);
                ConsoleOutcome::Freecam(on)
            }
            Command::Kill(damage) => {
                self.orders.kill = Some(damage.unwrap_or(f32::INFINITY));
                self.orders.spawn = 0;
                self.orders.scouts = 0;
                (self.orders.tank, self.orders.called) = (false, None);
                ConsoleOutcome::Killed(self.enemies.iter().count())
            }
        }
    }

    /// Looks for `target`, finishing in the background if it takes long.
    fn teleport_later(&mut self, line: &str, target: TeleportTarget) -> ConsoleOutcome {
        if self.mode.is_race() {
            return ConsoleOutcome::NotInRace;
        }
        let Ok((car, _)) = self.car.single() else {
            return ConsoleOutcome::NoCar;
        };
        let from = (car.translation.xz(), heading(car.rotation));
        (self.search).start(line, target, from, &self.terrain, &mut self.hold)
    }

    /// Starts exporting the map around the car on its own thread.
    fn export_map(&mut self, span: f32) -> ConsoleOutcome {
        if self.export.0.is_some() {
            return ConsoleOutcome::MapBusy;
        }
        let Ok((car, _)) = self.car.single() else {
            return ConsoleOutcome::NoCar;
        };
        let request = MapRequest {
            seed: self.terrain.seed,
            center: car.translation.xz(),
            span,
            car: (car.translation, heading(car.rotation)),
            folder: self.storage.maps_folder(),
        };
        let height = self.terrain.height.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(export_map(&height, &request));
        });
        self.export.0 = Some(Mutex::new(receiver));
        ConsoleOutcome::MapStarted { span }
    }
}

/// Logs a finished map export.
fn finish_map_export(mut export: ResMut<MapExport>, mut log: ResMut<ConsoleLog>) {
    let Some(receiver) = &export.0 else {
        return;
    };
    let result = match receiver.lock().map(|receiver| receiver.try_recv()) {
        Ok(Err(mpsc::TryRecvError::Empty)) => return,
        Ok(Ok(result)) => result,
        _ => Err("the export stopped".into()),
    };
    export.0 = None;
    let outcome = match result {
        Ok(folder) => {
            info!("Map exported to {}", folder.display());
            ConsoleOutcome::MapSaved(folder)
        }
        Err(error) => ConsoleOutcome::MapFailed(error),
    };
    log.push("map".into(), outcome);
}

/// Finds `target` near the car and sets the car to be held there.
fn teleport(
    target: TeleportTarget,
    car: &Transform,
    terrain: &Terrain,
    hold: &mut TeleportHold,
) -> ConsoleOutcome {
    let from = car.translation.xz();
    let yaw = heading(car.rotation);
    let Some((at, yaw)) = find(target, &terrain.height, from, yaw, &Pace::free()) else {
        return ConsoleOutcome::NotFound(target);
    };
    hold.0 = Some(dropped_at(&terrain.height, at, yaw));
    ConsoleOutcome::Teleported {
        target,
        distance: from.distance(at),
    }
}

/// Where `target` nearest `from` is, and the heading to face there; `yaw`
/// is kept where the target has no way in. `None` also when `pace` stops
/// the search.
fn find(
    target: TeleportTarget,
    height: &TerrainHeight,
    from: Vec2,
    yaw: f32,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    match target {
        TeleportTarget::Biome(Biome::Spires) => search::spires_shore(height, from),
        TeleportTarget::Biome(Biome::Reefs) => search::reefs(height, from),
        TeleportTarget::Lighthouse => search::lighthouse(height, from),
        TeleportTarget::Harpoon => search::harpoon(height, from),
        TeleportTarget::Biome(biome) => {
            search::biome_center(height, from, biome, pace).map(|at| (at, yaw))
        }
        TeleportTarget::Place(SiteKind::Station) => search::station(height, from, pace),
        TeleportTarget::Place(kind) => search::place_entrance(height, from, kind, None, pace),
        TeleportTarget::Town(kind) => {
            search::place_entrance(height, from, SiteKind::Town, Some(kind), pace)
        }
        TeleportTarget::Sight(sight) => search::town_sight(height, from, sight, pace),
        TeleportTarget::River => search::river_bank(height, from, 0.0, pace),
        TeleportTarget::BigRiver => search::river_bank(height, from, BIG_RIVER_WIDTH, pace),
        TeleportTarget::Pier => search::pier(height, from),
        TeleportTarget::Ships => search::ships(height, from),
        TeleportTarget::Lake => search::lake_shore(height, from, pace),
        TeleportTarget::Railway => search::rail_station(height, from, false, pace),
        TeleportTarget::Junction => search::rail_station(height, from, true, pace),
        TeleportTarget::Climb => search::climb(height, from, pace),
        TeleportTarget::Mud => search::mud(height, from, pace).map(|at| (at, yaw)),
        TeleportTarget::Landmark(kind) => search::landmark(height, from, kind, pace),
        // One look at the roads around, too big to split.
        TeleportTarget::Road => pace.go_on().then(|| search::road(height, from))?,
        TeleportTarget::Ramp => pace.go_on().then(|| search::ramp(height, from))?,
        TeleportTarget::Rest => pace.go_on().then(|| search::rest(height, from))?,
        TeleportTarget::Tunnel => pace.go_on().then(|| search::tunnel(height, from))?,
    }
}

/// The pose of a car dropped at `at`, onto the sea where the ground is under
/// it, or onto the deck of a viaduct over it.
fn dropped_at(height: &TerrainHeight, at: Vec2, yaw: f32) -> Transform {
    let ground = height.height(at.x, at.y).max(WATER_LEVEL);
    let deck = (height.biomes.crossing_near(at, 0.0)).and_then(|spires| spires.deck(at));
    let ground = deck.unwrap_or(ground);
    Transform::from_xyz(at.x, ground + DROP, at.y).with_rotation(upright(yaw))
}

/// Keeps a teleported car still at its destination until the chunks
/// around it exist. The terrain streams around the car's `Transform`, so
/// that is moved along with the physics position.
fn hold_teleported_car(
    mut hold: ResMut<TeleportHold>,
    (spires, reefs, terrain): (
        Res<crate::spires::SpiresShown>,
        Res<crate::reefs::ReefRocks>,
        Res<Terrain>,
    ),
    chunks: Res<TerrainChunks>,
    mut car: Query<
        (
            &mut Transform,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
) {
    let Some(target) = hold.0 else {
        return;
    };
    let Ok((mut transform, mut position, mut rotation, mut linear, mut angular)) = car.single_mut()
    else {
        return;
    };
    *transform = target;
    position.0 = target.translation;
    rotation.0 = target.rotation;
    linear.0 = Vec3::ZERO;
    angular.0 = Vec3::ZERO;
    if chunks.ready_around(target.translation, crate::terrain::READY_RADIUS)
        && spires.ready_around(target.translation, &terrain)
        && reefs.ready_around(target.translation, &terrain)
    {
        hold.0 = None;
    }
}
