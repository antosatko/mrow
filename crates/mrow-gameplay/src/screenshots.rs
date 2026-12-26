//! The screenshot tour, a developer tool: with `MROW_SHOTS` set to
//! comma-separated `tp` targets (`meadow,farmland,forest`), the game
//! continues the autosave, teleports to each in turn, waits for the land to
//! load and the grass to settle, saves a screenshot of the window to
//! `screenshots/<unix time>/` in the data folder, and quits.
//!
//! `target@forward:height:yaw:pitch` puts the camera that many metres from the
//! car and turns it by those degrees from the car's heading; `.` as the target
//! stays put for another look. A target after `!` is a console line to run
//! instead, such as `!speed 90` to drive into something.
//!
//! With `MROW_ORDERS` set to a file, the tour does not quit: it goes on with
//! what is written there, in the same form, whenever the file is there, and
//! deletes it. `quit` ends it. The car is held where its last teleport put it,
//! so pictures can be compared, and waits are short.

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use avian3d::prelude::{AngularVelocity, LinearVelocity};
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        diagnostic::RenderDiagnosticsPlugin,
        view::screenshot::{Screenshot, save_to_disk},
    },
};
use mrow_core::{state::AppState, storage::Storage};

use crate::{
    GameStartMode, SaveSlot,
    camera::{GameplayCamera, follow_car},
    car::Car,
    console::{ConsoleLog, ConsoleRequest, TeleportHold},
    terrain::TerrainChunks,
};

/// Variable naming the tour's `tp` targets.
const TARGETS_VARIABLE: &str = "MROW_SHOTS";
/// Variable naming the file further targets come from.
const ORDERS_VARIABLE: &str = "MROW_ORDERS";
/// Seconds to let everything settle once the land around the car is there,
/// after a teleport and after only turning the camera.
const SETTLE: f32 = 5.0;
const GLANCE: f32 = 1.5;
/// The same for everything but a teleport while orders come from a file.
const QUICK: f32 = 1.0;
/// Chunks around the car that must be there for a picture.
const LAND: i32 = 4;

/// Whether this run is a tour.
pub fn touring() -> bool {
    std::env::var_os(TARGETS_VARIABLE).is_some()
}

/// Adds the tour when `MROW_SHOTS` is set.
pub struct ScreenshotTourPlugin;

impl Plugin for ScreenshotTourPlugin {
    fn build(&self, app: &mut App) {
        let Some(targets) = std::env::var(TARGETS_VARIABLE).ok() else {
            return;
        };
        // It must not take the keyboard from whoever works meanwhile.
        let mut windows = app.world_mut().query::<&mut Window>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.focused = false;
            window.resolution = (1600, 900).into();
        }
        app.insert_resource(Tour {
            stops: stops(&targets).collect(),
            orders: std::env::var_os(ORDERS_VARIABLE).map(PathBuf::from),
            step: 0,
            since: None,
        })
        .add_systems(Update, (start, tour))
        .add_plugins(RenderDiagnosticsPlugin)
        .add_systems(FixedLast, hold)
        .add_systems(
            PostUpdate,
            aim.after(follow_car).before(TransformSystems::Propagate),
        );
    }
}

fn stops(targets: &str) -> impl Iterator<Item = Stop> {
    (targets.split(',').map(str::trim))
        .filter(|stop| !stop.is_empty())
        .map(Stop::new)
}

struct Stop {
    target: String,
    /// Forward, up, and the turns left and up in degrees.
    camera: Option<[f32; 4]>,
}

impl Stop {
    fn new(line: &str) -> Self {
        let (target, camera) = line.split_once('@').unwrap_or((line, ""));
        let numbers: Vec<f32> = (camera.split(':'))
            .filter_map(|number| number.parse().ok())
            .collect();
        Self {
            target: target.to_owned(),
            camera: numbers.try_into().ok(),
        }
    }

    fn stays(&self) -> bool {
        self.target == "."
    }

    /// Whether the car stays where it is.
    fn holds(&self) -> bool {
        self.stays() || self.target.starts_with('!')
    }
}

#[derive(Resource)]
struct Tour {
    stops: Vec<Stop>,
    /// Where further ones come from.
    orders: Option<PathBuf>,
    /// Even steps go to a stop, odd ones photograph it.
    step: usize,
    /// When there was last something to wait for.
    since: Option<f32>,
}

/// Holds the camera where the stop asks for it.
fn aim(
    tour: Res<Tour>,
    cars: Query<&Transform, (With<Car>, Without<GameplayCamera>)>,
    mut cameras: Query<&mut Transform, With<GameplayCamera>>,
) {
    let stop = tour
        .step
        .checked_sub(1)
        .and_then(|step| tour.stops.get(step / 2));
    let Some([forward, up, yaw, pitch]) = stop.and_then(|stop| stop.camera) else {
        return;
    };
    if let (Ok(car), Ok(mut camera)) = (cars.single(), cameras.single_mut()) {
        let (heading, ..) = car.rotation.to_euler(EulerRot::YXZ);
        let level = Quat::from_rotation_y(heading);
        camera.translation = car.translation + level * Vec3::new(0.0, up, -forward);
        camera.rotation = level
            * Quat::from_rotation_y(yaw.to_radians())
            * Quat::from_rotation_x(pitch.to_radians());
    }
}

/// Every pass the graphics card ran and the milliseconds it took, longest
/// first. Needs the `RenderDiagnosticsPlugin`.
pub fn pass_times(timings: &DiagnosticsStore) -> Vec<(&str, f64)> {
    let mut passes: Vec<_> = (timings.iter())
        .filter_map(|pass| {
            let name = pass.path().as_str().strip_suffix("/elapsed_gpu")?;
            Some((name.trim_start_matches("render/"), pass.average()?))
        })
        .collect();
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    passes
}

/// The passes that took the graphics card longest, in milliseconds.
fn passes(timings: &DiagnosticsStore) -> String {
    let passes: Vec<_> = (pass_times(timings).iter().take(14))
        .map(|(name, time)| format!("{name} {time:.2}"))
        .collect();
    passes.join(", ")
}

/// Holds the car in place between teleports.
fn hold(
    tour: Res<Tour>,
    teleport: Res<TeleportHold>,
    mut place: Local<Option<Transform>>,
    mut cars: Query<(&mut Transform, &mut LinearVelocity, &mut AngularVelocity), With<Car>>,
) {
    let holds = tour.orders.is_some()
        && !teleport.waiting()
        && (tour.stops.get(tour.step / 2)).is_none_or(|stop| stop.holds());
    for (mut car, mut speed, mut spin) in &mut cars {
        if !holds {
            *place = None;
            continue;
        }
        *car = *place.get_or_insert(*car);
        speed.0 = Vec3::ZERO;
        spin.0 = Vec3::ZERO;
    }
}

/// Continues the autosave from the main menu.
fn start(
    state: Res<State<AppState>>,
    time: Res<Time<Real>>,
    mut done: Local<bool>,
    mut mode: ResMut<GameStartMode>,
    mut next: ResMut<NextState<AppState>>,
) {
    if !*done && *state.get() == AppState::MainMenu && time.elapsed_secs() > 3.0 {
        *done = true;
        *mode = GameStartMode::Load(SaveSlot::Autosave);
        next.set(AppState::Loading);
    }
}

fn tour(
    mut commands: Commands,
    state: Res<State<AppState>>,
    time: Res<Time<Real>>,
    storage: Res<Storage>,
    mut tour: ResMut<Tour>,
    mut folder: Local<Option<std::path::PathBuf>>,
    mut request: ResMut<ConsoleRequest>,
    mut exit: MessageWriter<AppExit>,
    (log, hold, chunks, timings): (
        Res<ConsoleLog>,
        Res<TeleportHold>,
        Res<TerrainChunks>,
        Res<DiagnosticsStore>,
    ),
    cars: Query<&Transform, With<Car>>,
    mut frames: Local<Vec<f32>>,
) {
    if *state.get() != AppState::InGame {
        return;
    }
    let now = time.elapsed_secs();
    let index = tour.step / 2;
    let busy = request.0.is_some()
        || log.running.is_some()
        || hold.waiting()
        || !(cars.iter()).all(|car| chunks.ready_around(car.translation, LAND));
    if busy {
        tour.since = Some(now);
        frames.clear();
        return;
    }
    frames.push(time.delta_secs() * 1000.0);
    let stop = tour.stops.get(index);
    let pause = match stop {
        Some(stop) if tour.orders.is_some() && stop.holds() => QUICK,
        Some(stop) if tour.step % 2 == 1 && stop.stays() => GLANCE,
        None if tour.orders.is_some() => 0.0,
        _ => SETTLE,
    };
    if now - *tour.since.get_or_insert(now) < pause {
        return;
    }
    if tour.step % 2 == 1 {
        if let Some(entry) = log.entries.last() {
            info!("Screenshot tour: {entry:?}");
        }
        let folder = folder.get_or_insert_with(|| {
            let seconds = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_secs());
            storage.screenshots_folder().join(seconds.to_string())
        });
        if let Err(error) = std::fs::create_dir_all(&*folder) {
            error!("Could not make {}: {error}", folder.display());
        }
        let name = tour.stops[index].target.replace([' ', '.', '&', '!'], "_");
        let path = folder.join(format!("{index}-{name}.png"));
        frames.sort_by(f32::total_cmp);
        let usual = frames.get(frames.len() / 2).unwrap_or(&0.0);
        info!(
            "Screenshot tour: {}, frames took {usual:.1} ms",
            path.display()
        );
        info!("Screenshot tour: {}", passes(&timings));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    } else if let Some(stop) = tour.stops.get(index) {
        if !stop.stays() {
            request.0 = Some(match stop.target.strip_prefix('!') {
                Some(line) => line.to_owned(),
                None => format!("&tp {}", stop.target),
            });
        }
    } else if let Some(orders) = &tour.orders {
        if let Ok(targets) = std::fs::read_to_string(orders) {
            if let Err(error) = std::fs::remove_file(orders) {
                error!("Could not delete {}: {error}", orders.display());
                exit.write(AppExit::error());
            } else if targets.trim() == "quit" {
                exit.write(AppExit::Success);
            }
            tour.stops.extend(stops(&targets));
        }
        return;
    } else {
        exit.write(AppExit::Success);
    }
    tour.step += 1;
    tour.since = Some(now);
    frames.clear();
}
