//! How far loading a world has come, for the loading screen: the step under
//! way and the share of the whole that is done.

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    race::Planning,
    settings::PlayerSettings,
    terrain::{
        ChunkCoord, READY_RADIUS, Survey, SurveyStage, TerrainChunks, TerrainFocus, wanted_chunks,
    },
    warmup::Warmth,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadingStep {
    /// Laying out a race's course.
    Course,
    #[default]
    Rivers,
    Places,
    Roads,
    /// The ground around the start.
    Land,
    /// The land further out, and whatever the graphics card still prepares.
    View,
}

/// Share of the bar laying out a course takes, where there is one; the rest
/// moves up to make room.
const COURSE: f32 = 0.7;
/// Seconds in which the bar goes most of the way to the end of a step that
/// has nothing to count, so it never seems stuck.
const CREEP: f32 = 14.0;

impl LoadingStep {
    /// Where the step starts and ends on the bar, by how long it takes.
    const fn span(self) -> (f32, f32) {
        match self {
            Self::Course => (0.0, 1.0),
            Self::Rivers => (0.0, 0.32),
            Self::Places => (0.32, 0.36),
            Self::Roads => (0.36, 0.42),
            Self::Land => (0.42, 0.5),
            Self::View => (0.5, 1.0),
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadingProgress {
    pub step: LoadingStep,
    /// From 0 to 1; never goes back during one load.
    pub fraction: f32,
}

pub(crate) struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingProgress>()
            .add_systems(
                OnEnter(AppState::Loading),
                |mut progress: ResMut<LoadingProgress>| *progress = LoadingProgress::default(),
            )
            .add_systems(
                Update,
                track_loading
                    .in_set(crate::GameplaySet::Simulation)
                    .run_if(in_state(AppState::Loading)),
            );
    }
}

fn track_loading(
    survey: Res<Survey>,
    chunks: Res<TerrainChunks>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    warmth: Res<Warmth>,
    (time, planning): (Res<Time>, Res<Planning>),
    mut raced: Local<bool>,
    mut progress: ResMut<LoadingProgress>,
) {
    if progress.fraction == 0.0 {
        *raced = survey.held();
    }
    let (stage, surveyed) = survey.progress();
    let (step, share) = match stage {
        _ if survey.held() => (LoadingStep::Course, planning.progress()),
        SurveyStage::Rivers => (LoadingStep::Rivers, surveyed),
        SurveyStage::Sites => (LoadingStep::Places, surveyed),
        SurveyStage::Roads => (LoadingStep::Roads, surveyed),
        SurveyStage::Done => {
            let near = chunks.share_around(focus.0, READY_RADIUS);
            if near < 1.0 {
                (LoadingStep::Land, near)
            } else {
                // Play begins once the view has settled, which can be
                // before its furthest land is in.
                let center = ChunkCoord::containing(focus.0);
                let wanted = wanted_chunks(center, settings.graphics.view_chunks() as i32).len();
                let loaded = chunks.loaded_count() as f32 / wanted.max(1) as f32;
                (LoadingStep::View, loaded.max(warmth.share()).min(1.0))
            }
        }
    };
    let (start, end) = match (step, *raced) {
        (LoadingStep::Course, _) => (0.0, COURSE),
        (_, true) => {
            let (start, end) = step.span();
            let place = |at: f32| COURSE + (1.0 - COURSE) * at;
            (place(start), place(end))
        }
        (_, false) => step.span(),
    };
    let crept = if step == LoadingStep::View {
        progress.fraction
    } else {
        let share = 1.0 - (-time.delta_secs().min(0.1) / CREEP).exp();
        progress.fraction + (end - progress.fraction).max(0.0) * share
    };
    let next = LoadingProgress {
        step,
        fraction: (start + (end - start) * share).max(crept),
    };
    progress.set_if_neq(next);
}
