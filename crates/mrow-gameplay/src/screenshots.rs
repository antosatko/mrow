//! The screenshot tour, a developer tool: with `MROW_SHOTS` set to
//! comma-separated `tp` targets (`meadow,farmland,forest`), the game
//! continues the autosave, teleports to each in turn, waits for the land and
//! grass to settle, saves a screenshot of the window to
//! `screenshots/<unix time>/` in the data folder, and quits.

use std::time::{SystemTime, UNIX_EPOCH};

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use mrow_core::{state::AppState, storage::Storage};

use crate::{GameStartMode, SaveSlot, console::ConsoleRequest};

/// Variable naming the tour's `tp` targets.
const TARGETS_VARIABLE: &str = "MROW_SHOTS";
/// Seconds to let the land and grass settle after the game starts and after
/// each teleport.
const SETTLE: f32 = 12.0;

/// Adds the tour when `MROW_SHOTS` is set.
pub struct ScreenshotTourPlugin;

impl Plugin for ScreenshotTourPlugin {
    fn build(&self, app: &mut App) {
        let Some(targets) = std::env::var(TARGETS_VARIABLE).ok() else {
            return;
        };
        let targets = targets
            .split(',')
            .map(str::trim)
            .filter(|target| !target.is_empty())
            .map(str::to_owned)
            .collect();
        app.insert_resource(Tour {
            targets,
            step: 0,
            since: None,
        })
        .add_systems(Update, (start, tour));
    }
}

#[derive(Resource)]
struct Tour {
    targets: Vec<String>,
    /// Even steps teleport to a target, odd ones photograph it.
    step: usize,
    /// When the current step began, once in play.
    since: Option<f32>,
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
) {
    if *state.get() != AppState::InGame {
        return;
    }
    let now = time.elapsed_secs();
    if now - *tour.since.get_or_insert(now) < SETTLE {
        return;
    }
    let index = tour.step / 2;
    if tour.step % 2 == 1 {
        let folder = folder.get_or_insert_with(|| {
            let seconds = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_secs());
            storage.screenshots_folder().join(seconds.to_string())
        });
        if let Err(error) = std::fs::create_dir_all(&*folder) {
            error!("Could not make {}: {error}", folder.display());
        }
        let name = tour.targets[index].replace(' ', "_");
        let path = folder.join(format!("{index}-{name}.png"));
        info!("Screenshot tour: {}", path.display());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    } else if let Some(target) = tour.targets.get(index) {
        request.0 = Some(format!("tp {target}"));
    } else {
        exit.write(AppExit::Success);
    }
    tour.step += 1;
    tour.since = Some(now);
}
