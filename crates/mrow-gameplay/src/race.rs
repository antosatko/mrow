//! Races (`GameMode::Race`): laying out the chosen challenge's course while
//! the world loads, setting out the field, the countdown, the gates and the
//! clock, and the outcome. Challenges are in `race/challenges.rs`, courses in
//! `race/course.rs`, rivals in `race/rivals.rs`, the look of gates in
//! `race/gates.rs`, and best results in `race/records.rs`.

mod challenges;
mod course;
mod gates;
mod records;
mod rivals;

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::{state::AppState, storage::Storage};

pub use challenges::{
    CHALLENGES, CUSTOM, Challenge, Land, MAX_RIVALS, RaceCar, RaceKind, custom, race_seed,
};
pub use course::{Course, Gate};
pub use records::{RaceRecord, RaceRecords};

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    car::{Car, CarControls, CarTuning, StartPose, reset_car, upright},
    controls::{ActionInput, InputAction},
    mode::racing,
    navigation::Guide,
    notifications::GameNotice,
    terrain::{Survey, Terrain, TerrainChunks, TerrainFocus, TerrainHeight},
    ui_stack::UiStack,
    utilities::UtilitySlots,
    weather::Weather,
};
use course::START_LINE;

/// Seconds from the lights to the start.
const COUNTDOWN: f32 = 3.5;
/// Between rows of the grid on a road, from its middle to a car, and between
/// cars standing abreast across country, in metres.
const ROW: f32 = 9.0;
const LANE: f32 = 1.75;
const ABREAST: f32 = 5.0;
/// Time a timed run's clock allows, as a multiple of a clean drive's, with
/// a little extra to get going.
const ALLOWANCE: f32 = 1.45;
const HEAD_START: f32 = 6.0;
/// Gold, silver and bronze times, in the same way.
const MEDAL_TIMES: [f32; 3] = [1.1, 1.25, 1.45];
/// How far over or under a gate still counts as passing it.
const GATE_HEIGHT: f32 = 15.0;
/// Chunks around the grid that must be loaded before the countdown.
const GRID_CHUNKS: i32 = 1;

/// The race to run next, chosen in the menus.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RaceEntry(pub Challenge);

impl Default for RaceEntry {
    fn default() -> Self {
        Self(CHALLENGES[0])
    }
}

/// The race the player has set up themself, kept while others are chosen.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct CustomRace(pub Challenge);

impl Default for CustomRace {
    fn default() -> Self {
        Self(custom())
    }
}

/// The last race asked for could not be laid out in its world.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoCourse(pub bool);

/// Set to run the race again from the grid.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RaceRestart(pub bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Bronze, Self::Silver, Self::Gold]
            .into_iter()
            .find(|medal| medal.key() == key)
    }
}

/// How a race ended for the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceOutcome {
    /// Seconds taken, or `None` if the clock ran out first.
    pub time: Option<f32>,
    /// Place among `field` cars.
    pub place: usize,
    pub field: usize,
    pub medal: Option<Medal>,
    /// The best time before this race, and whether this one beat it.
    pub best: Option<f32>,
    pub record: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RacePhase {
    /// Waiting on the grid, with this many seconds to go.
    Grid(f32),
    Running,
    Over(RaceOutcome),
}

/// The race under way.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Race {
    course: Arc<Course>,
    pub phase: RacePhase,
    /// Seconds since the start.
    pub clock: f32,
    /// Seconds left to reach the next gate, in a timed run.
    pub left: Option<f32>,
    /// Index of the next gate.
    pub next: usize,
    /// The player's place and how many cars race.
    pub place: usize,
    pub field: usize,
    /// How far along the course the player is.
    along: f32,
    /// Gold, silver and bronze times, in a race without rivals.
    pub targets: Option<[f32; 3]>,
    /// The rivals and gates have been set out.
    staged: bool,
}

impl Default for Race {
    fn default() -> Self {
        Self {
            course: Arc::default(),
            phase: RacePhase::Grid(COUNTDOWN),
            clock: 0.0,
            left: None,
            next: 0,
            place: 1,
            field: 1,
            along: 0.0,
            targets: None,
            staged: false,
        }
    }
}

impl Race {
    pub fn gates(&self) -> &[Gate] {
        &self.course.gates
    }

    /// The gate to head for, while there is one.
    pub fn next_gate(&self) -> Option<&Gate> {
        self.course.gates.get(self.next)
    }

    fn new(challenge: &Challenge, course: Arc<Course>) -> Self {
        let top = challenge.reference_speed();
        let finish = course.gates.last().map_or(0.0, |gate| gate.along);
        let par = course.par(START_LINE, finish, top);
        let timed = challenge.kind == RaceKind::TimedRun;
        let first = course.gates.first().map_or(0.0, |gate| gate.along);
        let left = timed.then(|| course.par(START_LINE, first, top) * ALLOWANCE + HEAD_START);
        let field = usize::from(challenge.rivals.min(MAX_RIVALS)) + 1;
        Self {
            left,
            targets: (challenge.rivals == 0).then(|| MEDAL_TIMES.map(|share| par * share)),
            place: field,
            field,
            along: START_LINE,
            course,
            ..default()
        }
    }

    /// Where car `number` (0 starts in front) stands on the grid: its place
    /// along the course and to the right of it.
    fn grid(&self, number: usize) -> (f32, f32) {
        if self.course.on_road {
            let side = if number.is_multiple_of(2) {
                -LANE
            } else {
                LANE
            };
            (START_LINE - 6.0 - (number / 2) as f32 * ROW, side)
        } else {
            let middle = (self.field - 1) as f32 * 0.5;
            (START_LINE - 6.0, (number as f32 - middle) * ABREAST)
        }
    }

    /// The pose of a car `along` the course and `side` metres right of it.
    fn pose(&self, along: f32, side: f32) -> StartPose {
        let forward = self.course.direction(along);
        let right = Vec3::new(-forward.z, 0.0, forward.x);
        StartPose {
            position: self.course.at(along) + right * side,
            yaw: (-forward.x).atan2(-forward.z),
            exact: true,
        }
    }

    /// The player starts at the back, with the field to pass.
    fn player_pose(&self) -> StartPose {
        let (along, side) = self.grid(self.field - 1);
        self.pose(along, side)
    }

    /// Metres left to the finish from `at`, which has come `along`.
    fn remaining(&self, at: Vec2, along: f32) -> f32 {
        let Some(finish) = self.course.gates.last() else {
            return 0.0;
        };
        if self.course.on_road {
            finish.along - along
        } else {
            finish.at.xz().distance(at)
        }
    }
}

/// The player finished, or ran out of time.
#[derive(Message, Clone, Copy, Debug)]
pub struct RaceEnded;

/// What a race set out, taken away when it starts over.
#[derive(Component)]
struct RacePart;

/// The course being laid out, and the last one, for racing it again.
#[derive(Resource, Default)]
struct Planning {
    task: Option<Task<Option<Course>>>,
    planned: Option<(Challenge, Arc<Course>)>,
}

/// What starting a game does about races (`world::begin_loading`).
#[derive(SystemParam)]
pub(crate) struct RaceStart<'w> {
    pub entry: Res<'w, RaceEntry>,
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
        self.planning.task = Some(
            AsyncComputeTaskPool::get().spawn(async move { course::plan(&height, &challenge) }),
        );
        None
    }

    /// No race: forgets one still being laid out.
    pub(crate) fn skip(&mut self) {
        self.planning.task = None;
    }
}

pub struct RacePlugin;

impl Plugin for RacePlugin {
    fn build(&self, app: &mut App) {
        let running = |time: Res<Time<Physics>>| !time.is_paused();
        app.init_resource::<RaceEntry>()
            .init_resource::<CustomRace>()
            .init_resource::<NoCourse>()
            .init_resource::<RaceRestart>()
            .init_resource::<Race>()
            .init_resource::<Planning>()
            .init_resource::<RaceRecords>()
            .add_message::<RaceEnded>()
            .add_systems(Startup, (gates::setup_gate_assets, records::load_records))
            .add_systems(
                Update,
                await_course
                    .run_if(racing)
                    .run_if(in_state(AppState::Loading)),
            )
            .add_systems(
                Update,
                (
                    (restart, back_to_course).chain().in_set(GameplaySet::Input),
                    (
                        stage_race,
                        (
                            run_race,
                            rivals::drive_rivals,
                            rivals::rank,
                            crate::enemies::knock_props,
                        )
                            .chain()
                            .run_if(running),
                        gates::show_gates,
                    )
                        .chain()
                        .in_set(GameplaySet::Simulation),
                )
                    .run_if(racing)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Puts the car on the grid once the course is laid out. Without one, goes
/// back to the list of races, which says so.
#[allow(clippy::too_many_arguments)]
fn await_course(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    mut planning: ResMut<Planning>,
    mut race: ResMut<Race>,
    mut no_course: ResMut<NoCourse>,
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
    *race = Race::new(&entry.0, course);
    *pose = race.player_pose();
    focus.0 = pose.position;
    survey.release();
}

/// Takes the race away, to be set out anew with everyone on the grid.
fn restart(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    mut request: ResMut<RaceRestart>,
    mut race: ResMut<Race>,
    mut weather: ResMut<Weather>,
    mut slots: ResMut<UtilitySlots>,
    parts: Query<(Entity, Option<&rivals::Rival>), With<RacePart>>,
) {
    if !std::mem::take(&mut request.bypass_change_detection().0) {
        return;
    }
    for (part, rival) in &parts {
        commands.entity(part).despawn();
        if let Some(body) = rival.and_then(|rival| rival.body) {
            commands.entity(body).try_despawn();
        }
    }
    let course = race.course.clone();
    *race = Race::new(&entry.0, course);
    *slots = default();
    weather.restart();
}

/// Sets out the rivals, the gates, and the arrows along a road.
fn stage_race(
    mut commands: Commands,
    mut race: ResMut<Race>,
    mut guide: ResMut<Guide>,
    assets: Res<gates::GateAssets>,
) {
    if race.staged {
        return;
    }
    race.staged = true;
    for number in 0..race.field - 1 {
        let (along, side) = race.grid(number);
        commands.spawn((
            Name::new("Rival"),
            RacePart,
            rivals::Rival::new(number, along, side),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
    gates::spawn_gates(&mut commands, &race, &assets);
    if race.course.on_road {
        guide.lead(race.course.points.clone());
    }
}

type CarPose = (
    &'static mut Transform,
    &'static mut Position,
    &'static mut Rotation,
    &'static mut LinearVelocity,
    &'static mut AngularVelocity,
);

/// The countdown, the clock, the gates, and the end of the race.
#[allow(clippy::too_many_arguments)]
fn run_race(
    mut commands: Commands,
    time: Res<Time>,
    entry: Res<RaceEntry>,
    storage: Res<Storage>,
    chunks: Res<TerrainChunks>,
    mut race: ResMut<Race>,
    mut controls: ResMut<CarControls>,
    mut guide: ResMut<Guide>,
    mut records: ResMut<RaceRecords>,
    mut ended: MessageWriter<RaceEnded>,
    mut cars: Query<CarPose, With<Car>>,
    rivals: Query<&rivals::Rival>,
) {
    let Ok((mut transform, mut position, mut rotation, mut linear, mut angular)) =
        cars.single_mut()
    else {
        return;
    };
    let dt = time.delta_secs();
    match race.phase {
        RacePhase::Grid(left) => {
            *controls = CarControls {
                brake: 1.0,
                handbrake: true,
                ..default()
            };
            let pose = race.player_pose();
            let away = transform.translation.xz().distance(pose.position.xz()) > 3.0;
            if away || !chunks.ready_around(pose.position, GRID_CHUNKS) {
                // Started over from further on. The land streams around the
                // car's `Transform`, so that is moved along.
                position.0 = pose.position + Vec3::Y * 1.0;
                rotation.0 = upright(pose.yaw);
                transform.translation = position.0;
                transform.rotation = rotation.0;
                linear.0 = Vec3::ZERO;
                angular.0 = Vec3::ZERO;
                return;
            }
            // The car settles on its wheels but goes nowhere.
            linear.x = 0.0;
            linear.z = 0.0;
            let next = left - dt;
            if next <= 0.0 {
                commands.write_message(SoundCue::flat(Sfx::Pickup));
                race.phase = RacePhase::Running;
            } else {
                if next.ceil() < left.ceil() {
                    commands.write_message(SoundCue::flat(Sfx::Rack));
                }
                race.phase = RacePhase::Grid(next);
            }
            return;
        }
        RacePhase::Over(_) => return,
        RacePhase::Running => {}
    }
    race.clock += dt;
    if let Some(left) = &mut race.left {
        *left -= dt;
    }
    let Some(gate) = race.next_gate().copied() else {
        return;
    };
    let at = transform.translation;
    let (along, _) = race.course.nearest(at.xz(), race.along, 80.0, 120.0);
    // A gate driven round still has to be passed.
    race.along = along.min(gate.along);
    guide.follow(at.xz());
    let passed =
        gate.at.xz().distance(at.xz()) < gate.radius && (at.y - gate.at.y).abs() < GATE_HEIGHT;
    let out_of_time = race.left.is_some_and(|left| left <= 0.0);
    if passed {
        commands.write_message(SoundCue::flat(Sfx::Pickup));
        race.next += 1;
        race.along = gate.along;
        let top = entry.0.reference_speed();
        if let Some(next) = race.next_gate().copied() {
            let bonus = race.course.par(gate.along, next.along, top) * ALLOWANCE;
            if let Some(left) = &mut race.left {
                *left += bonus;
            }
            return;
        }
    } else if !out_of_time {
        return;
    }
    let finished = rivals.iter().filter(|rival| rival.finished).count();
    let place = if passed { finished + 1 } else { race.field };
    let time = passed.then_some(race.clock);
    let medal = time.and_then(|time| medal(time, place, race.targets));
    let best = records.get(entry.0.id).map(|record| record.time);
    let record = match time {
        Some(time) if !entry.0.is_custom() => records.enter(&storage, entry.0.id, time, medal),
        _ => false,
    };
    race.place = place;
    race.phase = RacePhase::Over(RaceOutcome {
        time,
        place,
        field: race.field,
        medal,
        best,
        record,
    });
    ended.write(RaceEnded);
}

/// By time in a race against the clock, else by place.
fn medal(time: f32, place: usize, targets: Option<[f32; 3]>) -> Option<Medal> {
    const MEDALS: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];
    let index = match targets {
        Some(targets) => targets.iter().position(|limit| time <= *limit)?,
        None => place - 1,
    };
    MEDALS.get(index).copied()
}

/// The reset key puts the car back on the road where it left it. Across
/// country it only puts it back on its wheels.
fn back_to_course(
    input: ActionInput,
    ui: Res<UiStack>,
    terrain: Res<Terrain>,
    race: Res<Race>,
    tuning: Res<CarTuning>,
    mut cars: Query<
        (
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
    mut notices: MessageWriter<GameNotice>,
) {
    if !ui.is_empty()
        || !input.just_pressed(InputAction::ResetCar)
        || race.phase != RacePhase::Running
    {
        return;
    }
    let Ok((mut position, mut rotation, mut linear, mut angular)) = cars.single_mut() else {
        return;
    };
    if race.course.on_road {
        let pose = race.pose(race.along, 0.0);
        position.0 = pose.position + Vec3::Y * (tuning.wheel_radius + 0.8);
        rotation.0 = upright(pose.yaw);
        linear.0 = Vec3::ZERO;
        angular.0 = Vec3::ZERO;
    } else {
        reset_car(
            &mut position,
            &mut rotation,
            &mut linear,
            &mut angular,
            &terrain,
        );
    }
    notices.write(GameNotice::CarReset);
}
