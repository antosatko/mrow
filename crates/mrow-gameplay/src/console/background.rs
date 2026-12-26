//! Console lines started with `&` (`PREFIX`): `tp` searches that are tried
//! at once but, past `BUDGET`, carry on on their own thread while the drive
//! goes on, at a small share of each frame (`pace.rs`), and teleport the car
//! when they finish. `stop`, or the console's Stop button, ends them. A `tp`
//! to a point goes the same way with or without `&`, as far as finding the
//! ground there goes.

use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use bevy::prelude::*;

use super::{
    ConsoleLog, ConsoleOutcome, TeleportHold, TeleportTarget,
    pace::{Pace, Shared},
    teleport::{dropped_at, find},
};
use crate::terrain::{Terrain, TerrainHeight};

/// Marks a line that may finish in the background.
pub(super) const PREFIX: char = '&';
/// How long a line waits for its search before leaving it to finish in the
/// background.
const BUDGET: Duration = Duration::from_millis(100);

/// The search still running for a line, if any. A newer teleport replaces
/// it, and the old one stops.
#[derive(Resource, Default)]
pub(super) struct BackgroundSearch(Option<Search>);

struct Search {
    line: String,
    /// What is looked for; `None` on the way to a point, which is logged
    /// already.
    target: Option<TeleportTarget>,
    from: Vec2,
    pace: Arc<Shared>,
    answer: Mutex<mpsc::Receiver<Option<Transform>>>,
}

impl BackgroundSearch {
    /// Stops the search running, if any, and gives its line.
    pub fn stop(&mut self) -> Option<String> {
        let search = self.0.take()?;
        search.pace.stop();
        Some(search.line)
    }

    /// Looks for `target` from `from` on a thread of its own: teleports at
    /// once if it is found within `BUDGET`, else leaves it running.
    pub fn start(
        &mut self,
        line: &str,
        target: TeleportTarget,
        (from, yaw): (Vec2, f32),
        terrain: &Terrain,
        hold: &mut TeleportHold,
    ) -> ConsoleOutcome {
        self.stop();
        let height: Arc<TerrainHeight> = terrain.height.clone();
        let shared = Arc::new(Shared::default());
        let pace = shared.clone();
        let (sender, answer) = mpsc::channel();
        std::thread::spawn(move || {
            let pace = Pace::shared(pace, BUDGET);
            // The first height in a new region lays out its rivers, towns and
            // roads, which takes seconds.
            let found = find(target, &height, from, yaw, &pace)
                .map(|(at, yaw)| dropped_at(&height, at, yaw));
            let _ = sender.send(found);
        });
        match answer.recv_timeout(BUDGET) {
            Ok(found) => arrive(target, from, found, hold),
            Err(_) => {
                self.0 = Some(Search {
                    line: line.to_owned(),
                    target: Some(target),
                    from,
                    pace: shared,
                    answer: Mutex::new(answer),
                });
                ConsoleOutcome::Searching(target)
            }
        }
    }

    /// Takes the car to `at` once the ground there is known, which in a new
    /// region takes seconds, as above.
    pub fn go_to(
        &mut self,
        line: &str,
        at: Vec2,
        yaw: f32,
        terrain: &Terrain,
        hold: &mut TeleportHold,
    ) {
        self.stop();
        let height: Arc<TerrainHeight> = terrain.height.clone();
        let (sender, answer) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(Some(dropped_at(&height, at, yaw)));
        });
        match answer.recv_timeout(BUDGET) {
            Ok(place) => hold.0 = place,
            Err(_) => {
                self.0 = Some(Search {
                    line: line.to_owned(),
                    target: None,
                    from: at,
                    pace: Arc::default(),
                    answer: Mutex::new(answer),
                });
            }
        }
    }
}

/// Teleports to what a search found, or says nothing was.
fn arrive(
    target: TeleportTarget,
    from: Vec2,
    found: Option<Transform>,
    hold: &mut TeleportHold,
) -> ConsoleOutcome {
    let Some(place) = found else {
        return ConsoleOutcome::NotFound(target);
    };
    hold.0 = Some(place);
    ConsoleOutcome::Teleported {
        target,
        distance: from.distance(place.translation.xz()),
    }
}

/// Hands the running search this frame's share of work, and when it has
/// finished, teleports and logs it under the line that started it.
pub(super) fn run_background_search(
    mut search: ResMut<BackgroundSearch>,
    mut log: ResMut<ConsoleLog>,
    mut hold: ResMut<TeleportHold>,
) {
    let running = search.0.as_ref().map(|search| search.line.clone());
    if log.running != running {
        log.running = running;
    }
    let Some(current) = &search.0 else {
        return;
    };
    current.pace.refill();
    let found = match current.answer.lock().map(|answer| answer.try_recv()) {
        Ok(Err(mpsc::TryRecvError::Empty)) => return,
        Ok(Ok(found)) => found,
        _ => None,
    };
    let Some(Search {
        line, target, from, ..
    }) = search.0.take()
    else {
        return;
    };
    log.running = None;
    match target {
        Some(target) => {
            let outcome = arrive(target, from, found, &mut hold);
            log.push(line, outcome);
        }
        None => hold.0 = found,
    }
}
