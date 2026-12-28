//! Races (`GameMode::Race`): laying out the chosen challenge's course while
//! the world loads, setting out the field, the countdown, the gates and the
//! clock, and the outcome. Challenges are in `race/challenges.rs`, courses in
//! `race/course.rs` laid out by `race/planning.rs`, rivals in `race/rivals.rs`, the look of gates in
//! `race/gates.rs`, where players are pointed in `race/way.rs`, the reset key in
//! `race/trail.rs`, the minimap's picture in `race/map.rs`, best results in
//! `race/records.rs`, and worlds raced in `race/worlds.rs`.

mod armed;
mod challenges;
mod chase;
mod course;
mod designs;
mod duel;
mod facts;
mod gates;
mod harvest;
mod hounds;
mod journey;
mod kinds;
mod ledger;
mod levers;
mod map;
mod no_brakes;
mod outcome;
mod planning;
mod rails;
mod records;
mod relay;
mod rivals;
mod shelled;
mod shove;
mod signal;
mod sketch;
mod skips;
mod soldier;
mod spotlight;
mod summit;
mod switchback;
mod trail;
mod way;
mod worlds;
mod wreck;

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::{state::AppState, storage::Storage};

pub use challenges::{
    CHALLENGES, CUSTOM, CUT, Challenge, Land, MAX_RIVALS, RaceCar, custom, custom_of, provided,
    race_seed,
};
pub use course::{Course, Gate};
pub use facts::RaceFacts;
pub use kinds::RaceKind;
pub use map::RaceMap;
pub use outcome::{Loss, Medal, RaceNote, RaceOutcome};
use outcome::{Verdict, end};
pub(crate) use planning::{Planning, RaceStart};
pub use records::{RaceRecord, RaceRecords};
pub use sketch::{RaceSketch, SIDE as SKETCH_SIDE, SeekWorld, picture, shipped, sketch};
pub use worlds::RaceWorlds;

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    car::{Car, CarControls, StartPose, upright},
    mode::racing,
    navigation::Guide,
    railways::Timetable,
    reefs::ReefRocks,
    spires::SpiresShown,
    terrain::{Regrow, Terrain, TerrainChunks, WATER_LEVEL},
    utilities::UtilitySlots,
    warmup::PipelinesIdle,
    weapons::{Turret, WeaponEnergy},
    weather::Weather,
};
use course::START_LINE;

/// Seconds from the lights to the start.
const COUNTDOWN: f32 = 3.5;
/// The countdown waits on the grid until this many frames in a row came
/// quickly with nothing left to compile, so that the interface and the field
/// are there to see, but at most so many seconds.
const STEADY_FRAMES: u32 = 12;
const QUICK_FRAME: f32 = 0.08;
const LONGEST_WAIT: f32 = 6.0;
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
/// A car this far under its place on the grid has fallen through.
const FALLEN: f32 = 0.5;
/// How deep in the sea (m) and for how long (s) until it is put back.
const SUBMERGED: f32 = 0.3;
const DROWNED: f32 = 1.2;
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

/// The model the player takes to races that let them pick.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RacePick(pub crate::vehicle::VehicleModel);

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
    /// Seconds until the last car is out, where it is.
    pub cut: Option<f32>,
    /// Cars still in the race, and how many metres the last of them is
    /// behind the player.
    pub running: usize,
    pub last_behind: f32,
    pub note: Option<RaceNote>,
    verdict: Option<Verdict>,
    /// Seconds on the train's roof, and where trains are, for the map.
    aboard: f32,
    /// Seconds off the tracks.
    astray: f32,
    /// How far along the course the searchlight is.
    light: f32,
    trains: Vec<Vec2>,
    /// Seconds in the sea, and that it has just cost something.
    sunk: f32,
    washed: bool,
    /// How whole the car is, from 0 to 1.
    whole: f32,
    /// How far along the course the player is.
    along: f32,
    /// Gold, silver and bronze times, in a race without rivals.
    pub targets: Option<[f32; 3]>,
    /// Whether places count.
    pub ranked: bool,
    /// The rivals and gates have been set out.
    staged: bool,
    /// Quick frames in a row on the grid, and seconds waited for them.
    steady: u32,
    waited: f32,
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
            cut: None,
            running: 1,
            last_behind: 0.0,
            note: None,
            verdict: None,
            aboard: 0.0,
            astray: 0.0,
            light: 0.0,
            trains: Vec::new(),
            sunk: 0.0,
            washed: false,
            whole: 1.0,
            along: 0.0,
            targets: None,
            ranked: false,
            staged: false,
            steady: 0,
            waited: 0.0,
        }
    }
}

impl Race {
    pub fn gates(&self) -> &[Gate] {
        &self.course.gates
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    /// How far along the course the player is.
    pub fn along(&self) -> f32 {
        self.along
    }

    /// Whether it is on: neither before the start nor over.
    pub(crate) fn is_running(&self) -> bool {
        self.phase == RacePhase::Running
    }

    /// The lap the player is on and how many there are, round a loop.
    pub fn lap(&self) -> Option<(usize, usize)> {
        self.course.lap(self.next)
    }

    /// The course's middle this many metres past the player.
    pub fn ahead(&self, metres: f32) -> Vec3 {
        self.course.at(self.along + metres)
    }

    /// How far ahead of the player the spotlight is, in metres.
    pub fn light_ahead(&self) -> f32 {
        self.light - self.along
    }

    /// Cars are held on the grid, and their utilities with them.
    pub fn waiting(&self) -> bool {
        matches!(self.phase, RacePhase::Grid(_))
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
        let rails = rails::times(challenge.kind, &course);
        let left = rails.map_or(left, |(left, _)| left);
        let (left, targets) = match challenge.kind {
            RaceKind::Duel => {
                let (takes, medals) = duel::times(par);
                (Some(takes), Some(medals))
            }
            // Medals go by the state of the car.
            RaceKind::Harvest => (None, None),
            RaceKind::Glide | RaceKind::Coast => (
                None,
                Some(summit::medals(challenge.kind, finish - START_LINE)),
            ),
            RaceKind::Skips => (None, Some(skips::medals(finish - START_LINE))),
            RaceKind::Spotlight => (Some(spotlight::DARK), Some(spotlight::MEDALS)),
            _ => (left, rails.map(|(_, targets)| targets)),
        };
        // Whoever gets there at all has been fast.
        let hurry = if challenge.kind == RaceKind::NoBrakes {
            no_brakes::HURRY
        } else {
            1.0
        };
        let field = usize::from(challenge.rivals.min(MAX_RIVALS)) + 1;
        Self {
            left,
            running: usize::from(challenge.rivals) + 1,
            last_behind: 0.0,
            cut: (challenge.kind == RaceKind::LastCar).then_some(CUT),
            targets: targets.or_else(|| {
                (!challenge.ranked() && challenge.kind != RaceKind::Harvest)
                    .then(|| MEDAL_TIMES.map(|share| par * share * hurry))
            }),
            place: field,
            ranked: challenge.ranked(),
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

pub struct RacePlugin;

impl Plugin for RacePlugin {
    fn build(&self, app: &mut App) {
        let running = |time: Res<Time<Physics>>| !time.is_paused();
        app.init_resource::<RaceEntry>()
            .init_resource::<RaceSketch>()
            .init_resource::<RacePick>()
            .add_systems(
                Update,
                sketch::follow_choice.run_if(in_state(AppState::RaceSelect)),
            )
            .init_resource::<CustomRace>()
            .init_resource::<SeekWorld>()
            .init_resource::<NoCourse>()
            .init_resource::<RaceRestart>()
            .init_resource::<Race>()
            .init_resource::<Planning>()
            .init_resource::<RaceRecords>()
            .init_resource::<RaceMap>()
            .init_resource::<RaceWorlds>()
            .init_resource::<trail::Trail>()
            .init_resource::<duel::Shadow>()
            .init_resource::<chase::Runaway>()
            .add_message::<RaceEnded>()
            .add_systems(
                Startup,
                (
                    gates::setup_gate_assets,
                    levers::load,
                    records::load_records,
                    worlds::load_worlds,
                    duel::load,
                ),
            )
            .add_systems(
                Update,
                map::draw_map
                    .after(GameplaySet::Simulation)
                    .run_if(racing)
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    }),
            )
            .add_systems(
                Update,
                planning::await_course
                    .run_if(racing)
                    .run_if(in_state(AppState::Loading)),
            )
            .add_systems(
                Update,
                (
                    (restart, trail::back_to_course)
                        .chain()
                        .in_set(GameplaySet::Input),
                    (
                        stage_race,
                        (
                            chase::lay_out,
                            rails::watch,
                            levers::ram,
                            chase::run,
                            chase::fling,
                            (
                                duel::run,
                                spotlight::run,
                                (soldier::run, soldier::wreck_others, shelled::run).chain(),
                                signal::run,
                                no_brakes::run,
                                no_brakes::load,
                                harvest::run,
                                summit::run,
                                skips::run,
                                relay::run,
                                journey::run,
                            ),
                            (hounds::loose, hounds::hunt).chain(),
                            run_race,
                            trail::mark_trail,
                            rivals::drive_rivals,
                            rivals::change_cars,
                            armed::run,
                            rivals::rank,
                            ledger::keep,
                            shove::shove,
                            wreck::blow_up,
                            wreck::smoulder,
                            crate::enemies::knock_props::<With<crate::car::AiCar>>,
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

/// Takes the race away, to be set out anew with everyone on the grid.
fn restart(
    mut commands: Commands,
    entry: Res<RaceEntry>,
    mut request: ResMut<RaceRestart>,
    mut race: ResMut<Race>,
    mut weather: ResMut<Weather>,
    mut slots: ResMut<UtilitySlots>,
    mut energy: ResMut<WeaponEnergy>,
    mut turrets: Query<&mut Turret>,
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
    // Nothing stays smashed for the next attempt.
    commands.write_message(Regrow);
    let course = race.course.clone();
    *race = Race::new(&entry.0, course);
    *slots = default();
    energy.current = energy.max;
    for mut turret in &mut turrets {
        turret.rest();
    }
    weather.restart();
}

/// Sets out the rivals, the gates, and the arrows along a road.
fn stage_race(
    mut commands: Commands,
    mut race: ResMut<Race>,
    mut guide: ResMut<Guide>,
    entry: Res<RaceEntry>,
    mut timetable: ResMut<Timetable>,
    assets: Res<gates::GateAssets>,
) {
    if race.staged {
        return;
    }
    race.staged = true;
    *timetable = rails::timetable(entry.0.kind, &race.course);
    for number in 0..race.field - 1 {
        let (along, side) = race.grid(number);
        commands.spawn((
            Name::new("Rival"),
            RacePart,
            rivals::Rival::new(number, along, side, entry.0.rival_build(number)),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
    gates::spawn_gates(&mut commands, &race, &assets);
    if race.course.on_road && !race.course.hidden {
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
    (chunks, pipelines): (Res<TerrainChunks>, Res<PipelinesIdle>),
    (terrain, spires, reefs): (Res<Terrain>, Res<SpiresShown>, Res<ReefRocks>),
    mut race: ResMut<Race>,
    mut controls: ResMut<CarControls>,
    mut guide: ResMut<Guide>,
    mut records: ResMut<RaceRecords>,
    mut ended: MessageWriter<RaceEnded>,
    mut cars: Query<CarPose, With<Car>>,
    mut rivals: Query<&mut rivals::Rival>,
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
            let at = transform.translation;
            let away =
                at.xz().distance(pose.position.xz()) > 3.0 || at.y < pose.position.y - FALLEN;
            // The road there may be one of the Spires' or the Reefs' own.
            let ready = chunks.ready_around(pose.position, GRID_CHUNKS)
                && spires.ready_around(pose.position, &terrain)
                && reefs.ready_around(pose.position, &terrain);
            if away || !ready {
                race.steady = 0;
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
            if race.steady < STEADY_FRAMES && race.waited < LONGEST_WAIT {
                let quick = dt < QUICK_FRAME && pipelines.idle();
                race.steady = if quick { race.steady + 1 } else { 0 };
                race.waited += dt;
                return;
            }
            let next = left - dt.min(QUICK_FRAME);
            if next <= 0.0 {
                commands.write_message(SoundCue::flat(Sfx::Go));
                race.phase = RacePhase::Running;
            } else {
                if next.ceil() < left.ceil() {
                    commands.write_message(SoundCue::flat(Sfx::Countdown));
                }
                race.phase = RacePhase::Grid(next);
            }
            return;
        }
        RacePhase::Over(_) => return,
        RacePhase::Running => {}
    }
    race.clock += dt;
    // This kind runs it by rules of its own.
    if let Some(left) = &mut race.left
        && entry.0.kind != RaceKind::Spotlight
    {
        *left -= dt;
    }
    let Some(gate) = race.next_gate().copied() else {
        return;
    };
    let at = transform.translation;
    let (along, _) = race.nearest(at.xz());
    // A gate driven round still has to be passed.
    race.along = along.min(gate.along);
    // The sea gives the car back, on the road it fell off.
    race.sunk = if race.course.on_road && at.y < WATER_LEVEL - SUBMERGED {
        race.sunk + dt
    } else {
        0.0
    };
    if race.sunk > DROWNED {
        race.sunk = 0.0;
        race.washed = true;
        let pose = race.pose((race.along - 4.0).max(0.0), 0.0);
        position.0 = pose.position + Vec3::Y * 1.0;
        rotation.0 = upright(pose.yaw);
        transform.translation = position.0;
        transform.rotation = rotation.0;
        linear.0 = Vec3::ZERO;
        angular.0 = Vec3::ZERO;
        return;
    }
    guide.follow(at.xz());
    if let Some(cut) = &mut race.cut {
        *cut -= dt;
        if *cut <= 0.0 {
            *cut += CUT;
            let left = race.remaining(at.xz(), race.along);
            let out = rivals::cut_last(&mut rivals, left);
            let running = rivals.iter().filter(|rival| !rival.out).count();
            if out || running == 0 {
                let place = running + 1;
                let sfx = if out { Sfx::Checkpoint } else { Sfx::Finish };
                commands.write_message(SoundCue::flat(sfx));
                let time = (!out).then_some(race.clock);
                end(
                    &mut race,
                    &entry.0,
                    &storage,
                    &mut records,
                    time.ok_or(Loss::Last),
                    place,
                );
                ended.write(RaceEnded);
                return;
            }
            commands.write_message(SoundCue::flat(Sfx::Countdown));
        }
    }
    if let Some(verdict) = race.verdict.take() {
        let (sfx, time) = match verdict {
            Verdict::Won(time) => (Sfx::Finish, Ok(time)),
            Verdict::Lost(loss) => (Sfx::Checkpoint, Err(loss)),
        };
        commands.write_message(SoundCue::flat(sfx));
        end(&mut race, &entry.0, &storage, &mut records, time, 1);
        ended.write(RaceEnded);
        return;
    }
    let passed =
        gate.at.xz().distance(at.xz()) < gate.radius && (at.y - gate.at.y).abs() < GATE_HEIGHT;
    let out_of_time = race.left.is_some_and(|left| left <= 0.0);
    if passed {
        let last = race.next + 1 >= race.course.gates.len();
        let sfx = if last { Sfx::Finish } else { Sfx::Checkpoint };
        commands.write_message(SoundCue::flat(sfx));
        race.next += 1;
        race.along = gate.along;
        let top = entry.0.reference_speed();
        if let Some(next) = race.next_gate().copied() {
            let bonus = race.course.par(gate.along, next.along, top) * ALLOWANCE;
            if let Some(left) = &mut race.left
                && entry.0.kind == RaceKind::TimedRun
            {
                *left += bonus;
            }
            return;
        }
    } else if !out_of_time {
        return;
    }
    let finished = rivals.iter().filter(|rival| rival.finished).count();
    let place = if passed { finished + 1 } else { race.field };
    let loss = match entry.0.kind {
        RaceKind::Train => Loss::Train,
        RaceKind::Duel => Loss::Ghost,
        _ => Loss::Clock,
    };
    let time = passed.then_some(race.clock).ok_or(loss);
    end(&mut race, &entry.0, &storage, &mut records, time, place);
    ended.write(RaceEnded);
}
