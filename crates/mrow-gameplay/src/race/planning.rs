//! Laying out a race's course while its world loads, on the task pool, and
//! putting the player on the grid once it is known.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::{state::AppState, storage::Storage};

use super::{Challenge, Course, NoCourse, Race, RaceEntry, RacePick, RaceWorlds, course};
use crate::{
    car::StartPose,
    terrain::{Survey, TerrainFocus, TerrainHeight},
};

/// The course being laid out, and the last one, for racing it again.
#[derive(Resource, Default)]
pub(crate) struct Planning {
    task: Option<Task<Option<Course>>>,
    /// How far the search has come, in thousandths.
    searched: Arc<AtomicU32>,
    planned: Option<(Challenge, Arc<Course>)>,
}

impl Planning {
    /// Keeps the course of a race that was laid out ahead of it.
    pub(super) fn know(&mut self, challenge: Challenge, course: Arc<Course>) {
        self.planned = Some((challenge, course));
    }

    /// Share of the search for a course that is done.
    pub fn progress(&self) -> f32 {
        self.searched.load(Ordering::Relaxed) as f32 / 1000.0
    }
}

/// What starting a game does about races (`world::begin_loading`).
#[derive(SystemParam)]
pub(crate) struct RaceStart<'w> {
    pub entry: Res<'w, RaceEntry>,
    pub pick: Res<'w, RacePick>,
    planning: ResMut<'w, Planning>,
    race: ResMut<'w, Race>,
    no_course: ResMut<'w, NoCourse>,
    survey: ResMut<'w, Survey>,
}

impl RaceStart<'_> {
    /// Gives the player's pose on the grid if the course is already known.
    /// Otherwise starts laying it out, and loading waits (`await_course`).
    pub(crate) fn begin(&mut self, height: &Arc<TerrainHeight>) -> Option<StartPose> {
        let challenge = self.entry.0;
        self.no_course.0 = false;
        self.planning.task = None;
        if let Some((known, course)) = &self.planning.planned
            && *known == challenge
        {
            *self.race = Race::new(&challenge, course.clone());
            return Some(self.race.player_pose());
        }
        self.survey.hold();
        let height = height.clone();
        let searched = Arc::new(AtomicU32::new(0));
        self.planning.searched = searched.clone();
        self.planning.task = Some(AsyncComputeTaskPool::get().spawn(async move {
            course::plan(&height, &challenge, &|share| {
                searched.fetch_max((share.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
            })
        }));
        None
    }

    /// No race: forgets one still being laid out.
    pub(crate) fn skip(&mut self) {
        self.planning.task = None;
    }
}

/// Puts the car on the grid once the course is laid out. Without one, goes
/// back to the list of races, which says so.
#[allow(clippy::too_many_arguments)]
pub(super) fn await_course(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    mut planning: ResMut<Planning>,
    mut race: ResMut<Race>,
    mut no_course: ResMut<NoCourse>,
    storage: Res<Storage>,
    mut worlds: ResMut<RaceWorlds>,
    mut survey: ResMut<Survey>,
    mut pose: ResMut<StartPose>,
    mut focus: ResMut<TerrainFocus>,
    mut next_state: ResMut<NextState<AppState>>,
    world: Query<(Entity, &DespawnOnExit<AppState>)>,
) {
    let Some(task) = &mut planning.task else {
        return;
    };
    let Some(course) = block_on(poll_once(task)) else {
        return;
    };
    planning.task = None;
    let Some(course) = course else {
        warn!("No course for {:?} in world {}", entry.0.id, entry.0.seed);
        no_course.0 = true;
        // What loading set up for play would otherwise stay behind.
        for (entity, despawn) in &world {
            if despawn.0 == AppState::InGame {
                commands.entity(entity).try_despawn();
            }
        }
        next_state.set(AppState::RaceSelect);
        return;
    };
    info!(
        "Laid out {:?}: {:.0} m with {} gates",
        entry.0.id,
        course.length(),
        course.gates.len()
    );
    let course = Arc::new(course);
    planning.planned = Some((entry.0, course.clone()));
    if entry.0.is_custom() {
        worlds.enter(&storage, entry.0.seed);
    }
    *race = Race::new(&entry.0, course);
    *pose = race.player_pose();
    focus.0 = pose.position;
    survey.release();
}
