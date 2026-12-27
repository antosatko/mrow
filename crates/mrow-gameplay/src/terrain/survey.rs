//! Surveying the land around the start while the game loads: working out
//! its rivers, placing its sites and routing its roads, which the first chunks
//! need and which take most of the loading time. Chunks would work these
//! out when they first ask, but one after another, each waiting for the
//! answers the others are working out. Here they are split into small jobs
//! that run side by side, and whose count the loading screen shows.

use std::{
    sync::{Arc, Mutex, OnceLock, PoisonError},
    thread,
};

use bevy::{
    platform::collections::HashSet,
    prelude::*,
    tasks::{Task, TaskPool, TaskPoolBuilder, block_on, poll_once},
};
use mrow_core::state::AppState;

use super::{
    CHUNK_SIZE, ChunkCoord, READY_RADIUS, Terrain, TerrainFocus, TerrainHeight,
    rivers::RiverMap,
    roads::{Placed, RoadMap},
};

/// How far from a tile the roads reach that matter to it, about.
const ROADS_REACH: f32 = 1000.0;
/// How much farther the towns are that the lines there may ask about. Laid
/// out one by one as they ask, those would take longer than all the rest.
const TOWNS_REACH: f32 = 4000.0;

/// The threads that survey: most of the machine's. The pool chunks are built
/// on in play has few, so as not to disturb it, but while loading there is
/// nothing else to do. They sleep once done.
fn surveyors() -> &'static TaskPool {
    static POOL: OnceLock<TaskPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = thread::available_parallelism().map_or(4, |cores| cores.get());
        TaskPoolBuilder::new()
            .num_threads((cores * 3 / 4).max(2))
            .thread_name("Survey".into())
            .build()
    })
}

/// The kinds of job, in order: each needs the results of those before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurveyStage {
    #[default]
    Rivers,
    Sites,
    Roads,
    Done,
}

/// The survey of the world being loaded.
#[derive(Resource, Default)]
pub struct Survey {
    height: Option<Arc<TerrainHeight>>,
    /// Waiting for a race's course, which decides where play starts.
    held: bool,
    /// The cells of the chunks play waits for.
    cells: Vec<IVec2>,
    stage: SurveyStage,
    /// Steps left within the stage, each a batch of jobs.
    steps: Vec<Step>,
    jobs: Vec<Task<()>>,
    /// The sites to join by road, once found.
    pairs: Arc<Mutex<Vec<(Placed, Placed)>>>,
    total: usize,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Trace,
    IndexRivers,
    /// The towns railways join, then the railways, which roads cross.
    JoinTowns,
    LayLines,
    PlaceSites,
    PairSites,
    Route,
    IndexRoads,
}

impl Survey {
    /// The stage under way, and the share of it done.
    pub fn progress(&self) -> (SurveyStage, f32) {
        let batch = 1.0 - self.jobs.len() as f32 / self.total.max(1) as f32;
        // Where each of the stage's steps ends, by how long they take.
        let ends: &[f32] = match self.stage {
            SurveyStage::Rivers => &[0.4, 1.0],
            SurveyStage::Sites => &[0.9, 0.94, 0.96, 1.0],
            SurveyStage::Roads | SurveyStage::Done => &[0.3, 1.0],
        };
        let step = ends.len().saturating_sub(self.steps.len().max(1));
        let start = step.checked_sub(1).map_or(0.0, |before| ends[before]);
        (self.stage, start + batch * (ends[step] - start))
    }

    /// Keeps the survey of the next world from starting until `release`.
    pub(crate) fn hold(&mut self) {
        *self = Self {
            held: true,
            ..default()
        };
    }

    pub(crate) fn release(&mut self) {
        self.held = false;
    }

    pub(crate) fn held(&self) -> bool {
        self.held
    }

    pub(super) fn done(&self) -> bool {
        self.stage == SurveyStage::Done
    }

    fn start(&mut self, height: &Arc<TerrainHeight>, focus: Vec3) {
        let center = ChunkCoord::containing(focus).0;
        let around = -READY_RADIUS..=READY_RADIUS;
        *self = Self {
            height: Some(height.clone()),
            cells: around
                .clone()
                .flat_map(|x| around.clone().map(move |z| center + IVec2::new(x, z)))
                .collect(),
            steps: first_steps(SurveyStage::Rivers),
            ..default()
        };
        self.begin(Step::Trace);
    }

    /// One cell in each road tile the chunks lie in.
    fn road_tiles(&self) -> Vec<IVec2> {
        let mut seen = HashSet::new();
        let tile = |cell: &IVec2| (cell.as_vec2() * CHUNK_SIZE / super::roads::TILE).floor();
        self.cells
            .iter()
            .filter(|cell| seen.insert(tile(cell).as_ivec2()))
            .copied()
            .collect()
    }

    /// The square whose railways the roads around the chunks may meet.
    fn rail_square(&self) -> Option<(Vec2, Vec2)> {
        let low = self.cells.iter().copied().reduce(IVec2::min)?;
        let high = self.cells.iter().copied().reduce(IVec2::max)? + 1;
        let tile = |cell: IVec2| cell.as_vec2() * CHUNK_SIZE / super::roads::TILE;
        Some((
            tile(low).floor() * super::roads::TILE - ROADS_REACH,
            tile(high).ceil() * super::roads::TILE + ROADS_REACH,
        ))
    }

    fn regions(&self) -> HashSet<IVec2> {
        let tiles = self.road_tiles();
        tiles.into_iter().flat_map(RoadMap::regions).collect()
    }

    /// The river tiles whose water the chunks and the sites lie in.
    fn river_tiles(&self, height: &TerrainHeight) -> HashSet<IVec2> {
        let sites = self
            .regions()
            .into_iter()
            .filter_map(|region| height.sites.candidate(region))
            .map(|site| site.center);
        let chunks = self.cells.iter().map(|cell| cell.as_vec2() * CHUNK_SIZE);
        // The start's height is asked for everywhere.
        let start = std::iter::once(Vec2::ZERO);
        sites
            .chain(chunks)
            .chain(start)
            .map(RiverMap::tile_of)
            .collect()
    }

    /// Queues the jobs of `step`.
    fn begin(&mut self, step: Step) {
        let Some(height) = self.height.clone() else {
            return;
        };
        let pool = surveyors();
        let spawn = |job: Box<dyn FnOnce(&TerrainHeight) + Send>| {
            let height = height.clone();
            pool.spawn(async move { job(&height) })
        };
        self.jobs = match step {
            Step::Trace => {
                let range = -RiverMap::range()..=RiverMap::range();
                let tiles: HashSet<IVec2> = self
                    .river_tiles(&height)
                    .into_iter()
                    .flat_map(|tile| {
                        let range = range.clone();
                        range
                            .clone()
                            .flat_map(move |x| range.clone().map(move |z| tile + IVec2::new(x, z)))
                    })
                    .collect();
                tiles
                    .into_iter()
                    .map(|tile| {
                        spawn(Box::new(move |height| {
                            height.prepare_rivers(tile);
                        }))
                    })
                    .collect()
            }
            Step::IndexRivers => {
                let cells_per_tile = (super::RIVER_TILE / CHUNK_SIZE) as i32;
                self.river_tiles(&height)
                    .into_iter()
                    .map(|tile| {
                        spawn(Box::new(move |height| {
                            height.water_features(tile * cells_per_tile);
                        }))
                    })
                    .collect()
            }
            Step::JoinTowns => (self.rail_square())
                .filter(|_| height.features.railways)
                .map(|(low, high)| {
                    let (low, high) = (low - TOWNS_REACH, high + TOWNS_REACH);
                    height.railways.starts_near(low, high).collect()
                })
                .unwrap_or_else(Vec::new)
                .into_iter()
                .map(|cell| {
                    spawn(Box::new(move |height| {
                        height.railways.join(cell, height);
                    }))
                })
                .collect(),
            Step::LayLines => (self.rail_square())
                .map(|(low, high)| height.railways.cells_near(low, high, &height))
                .unwrap_or_default()
                .into_iter()
                .map(|cell| {
                    spawn(Box::new(move |height| {
                        height.railways.line(cell, height);
                    }))
                })
                .collect(),
            Step::PlaceSites => self
                .regions()
                .into_iter()
                .map(|region| {
                    spawn(Box::new(move |height| {
                        height.site_in_region(region);
                    }))
                })
                .collect(),
            // Looks at sites further out than those placed above, so this
            // is a job too.
            Step::PairSites => {
                let cells = self.road_tiles();
                let pairs = self.pairs.clone();
                vec![spawn(Box::new(move |height| {
                    let found = cells
                        .into_iter()
                        .flat_map(|cell| RoadMap::pairs(cell, height))
                        .collect();
                    *pairs.lock().unwrap_or_else(PoisonError::into_inner) = found;
                }))]
            }
            Step::Route => {
                let mut pairs = self.pairs.lock().unwrap_or_else(PoisonError::into_inner);
                let mut seen = HashSet::new();
                std::mem::take(&mut *pairs)
                    .into_iter()
                    .filter(|(a, b)| seen.insert((a.0, b.0)) && seen.insert((b.0, a.0)))
                    .map(|pair| {
                        spawn(Box::new(move |height| {
                            height.roads.prepare(&pair, height);
                        }))
                    })
                    .collect()
            }
            Step::IndexRoads => self
                .road_tiles()
                .into_iter()
                .map(|cell| {
                    spawn(Box::new(move |height| {
                        height.roads.segments(cell, height);
                    }))
                })
                .collect(),
        };
        self.total = self.jobs.len();
    }
}

fn first_steps(stage: SurveyStage) -> Vec<Step> {
    match stage {
        SurveyStage::Rivers => vec![Step::Trace, Step::IndexRivers],
        SurveyStage::Sites => vec![
            Step::JoinTowns,
            Step::LayLines,
            Step::PlaceSites,
            Step::PairSites,
        ],
        SurveyStage::Roads => vec![Step::Route, Step::IndexRoads],
        SurveyStage::Done => Vec::new(),
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Survey>().add_systems(
        OnExit(AppState::Loading),
        |mut survey: ResMut<Survey>| {
            *survey = Survey {
                stage: SurveyStage::Done,
                ..default()
            };
        },
    );
}

/// Starts the survey of a new world and moves it on as its jobs finish.
pub(super) fn run_survey(
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    mut survey: ResMut<Survey>,
) {
    if survey.held {
        return;
    }
    let known = survey.height.as_ref();
    if !known.is_some_and(|height| Arc::ptr_eq(height, &terrain.height)) {
        survey.start(&terrain.height, focus.0);
    }
    survey
        .jobs
        .retain_mut(|job| block_on(poll_once(job)).is_none());
    if !survey.jobs.is_empty() || survey.done() {
        return;
    }
    survey.steps.remove(0);
    if survey.steps.is_empty() {
        survey.stage = match survey.stage {
            SurveyStage::Rivers => SurveyStage::Sites,
            SurveyStage::Sites => SurveyStage::Roads,
            SurveyStage::Roads | SurveyStage::Done => SurveyStage::Done,
        };
        survey.steps = first_steps(survey.stage);
    }
    if let Some(step) = survey.steps.first().copied() {
        survey.begin(step);
    }
}
