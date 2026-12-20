//! Console lines started with `&` (`PREFIX`): `tp` searches that are tried
//! at once but, past `BUDGET`, carry on on their own thread while the drive
//! goes on, and teleport the car when they finish.

use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use bevy::prelude::*;

use super::{ConsoleLog, ConsoleOutcome, TeleportHold, TeleportTarget, dropped_at, find};
use crate::terrain::{Terrain, TerrainHeight};

/// Marks a line that may finish in the background.
pub(super) const PREFIX: char = '&';
/// How long a line waits for its search before leaving it to finish in the
/// background.
const BUDGET: Duration = Duration::from_millis(100);

/// The search still running for a line, if any. A newer teleport replaces
/// it; the old thread's answer is then dropped.
#[derive(Resource, Default)]
pub(super) struct BackgroundSearch(Option<Search>);

struct Search {
    line: String,
    target: TeleportTarget,
    from: Vec2,
    answer: Mutex<mpsc::Receiver<Option<(Vec2, f32)>>>,
}

impl BackgroundSearch {
    /// Forgets the search running, if any.
    pub fn cancel(&mut self) {
        self.0 = None;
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
        let height: Arc<TerrainHeight> = terrain.height.clone();
        let (sender, answer) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(find(target, &height, from, yaw));
        });
        match answer.recv_timeout(BUDGET) {
            Ok(found) => {
                self.0 = None;
                arrive(target, from, found, terrain, hold)
            }
            Err(_) => {
                self.0 = Some(Search {
                    line: line.to_owned(),
                    target,
                    from,
                    answer: Mutex::new(answer),
                });
                ConsoleOutcome::Searching(target)
            }
        }
    }
}

/// Teleports to what a search found, or says nothing was.
fn arrive(
    target: TeleportTarget,
    from: Vec2,
    found: Option<(Vec2, f32)>,
    terrain: &Terrain,
    hold: &mut TeleportHold,
) -> ConsoleOutcome {
    let Some((at, yaw)) = found else {
        return ConsoleOutcome::NotFound(target);
    };
    hold.0 = Some(dropped_at(terrain, at, yaw));
    ConsoleOutcome::Teleported {
        target,
        distance: from.distance(at),
    }
}

/// Teleports when a background search finishes, and logs it under the line
/// that started it.
pub(super) fn finish_background_search(
    mut search: ResMut<BackgroundSearch>,
    mut log: ResMut<ConsoleLog>,
    mut hold: ResMut<TeleportHold>,
    terrain: Res<Terrain>,
) {
    let Some(running) = &search.0 else {
        return;
    };
    let found = match running.answer.lock().map(|answer| answer.try_recv()) {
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
    let outcome = arrive(target, from, found, &terrain, &mut hold);
    log.push(line, outcome);
}
