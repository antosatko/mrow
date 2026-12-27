//! Trains: two to a line, one on each track, going back and forth between
//! its stations with a stop in each. Where a train is depends only on the
//! clock, so one out of sight costs nothing and is where it should be when
//! it comes into view. Only trains fleeing the armoured train (`Cleared`) and
//! those of a race (`Timetable`) go their own way.

use std::{collections::HashMap, sync::Arc};

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{Track, route::Route, track::HEAD};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    settings::PlayerSettings,
    terrain::{DistanceFade, Line, PropModels, TRACK_SIDE, visible_range},
    tuning::tune,
};

/// Top speed (m/s), and how fast a train reaches it and brakes from it.
const CRUISE: f32 = 30.0;
const PULL: f32 = 0.7;
/// Seconds it stands in a station.
const DWELL: f32 = 25.0;
/// Where the middle of a standing train is from that of the station, on its
/// own line's half: the next line's train stands on the other.
pub(crate) const HALT: f32 = 42.0;
/// From its middle to its front.
pub(crate) const NOSE: f32 = 38.4;
/// How close to its last stop it has arrived.
const ARRIVED: f32 = 4.0;
/// The carriages, by how far their middle is from the train's, and whether
/// they are engines.
const MAKE_UP: [(f32, bool); 4] = [(-29.6, true), (-10.25, false), (10.25, false), (29.6, true)];
/// From a carriage's middle to the middle of each bogie, and its body.
const BOGIE: f32 = 6.0;
const ENGINE: Vec3 = Vec3::new(2.86, 3.3, 17.6);
const COACH: Vec3 = Vec3::new(2.86, 3.3, 19.6);
/// Height of the middle of the body over the rails.
const MIDDLE: f32 = 2.15;
/// How near where the armoured train comes on no other may be.
const CLEAR: f32 = 90.0;
/// How much farther than the land is drawn trains run, and are taken away.
const NEAR: f32 = 80.0;
const GONE: f32 = 200.0;
/// A carriage farther than this from its place is put there at once.
const ASTRAY: f32 = 5.0;

/// How fast a train flees (m/s), how hard it pulls and brakes then, and the
/// seconds between two blasts of its whistle.
const PANIC: f32 = 42.0;
const PANIC_PULL: f32 = 2.6;
const BLAST: f32 = 3.2;

/// Seconds the trains have run.
#[derive(Resource, Default)]
pub(super) struct Clock(f64);

/// One carriage of the train on one track of a line.
#[derive(Component)]
pub(crate) struct Carriage {
    line: Arc<Line>,
    /// The track: -1 on the left of the line, 1 on the right.
    side: f32,
    /// Metres from the train's middle to its own.
    offset: f32,
    pub(crate) engine: bool,
}

/// The lines cleared for the armoured train. Every train on them panics and
/// flees; none comes on until the player cannot see it do so.
#[derive(Resource, Default)]
pub(super) struct Cleared(Option<Block>);

struct Block {
    route: Route,
    /// The armoured train's track, where on the route it comes from, and the
    /// way it goes along it: 1 or -1.
    side: f32,
    from: f32,
    way: f32,
    lifted: bool,
    fled: Vec<Fled>,
}

/// A train in panic.
struct Fled {
    line: Arc<Line>,
    side: f32,
    /// Where on the route its middle is, its speed along it, and the way it
    /// flees.
    x: f32,
    speed: f32,
    way: f32,
    /// Seconds until it whistles again.
    blast: f32,
}

impl Cleared {
    pub(super) fn track(route: Route, side: f32, from: f32, way: f32) -> Self {
        Self(Some(Block {
            route,
            side,
            from,
            way,
            lifted: false,
            fled: Vec::new(),
        }))
    }

    pub(super) fn lift(&mut self) {
        if let Some(block) = &mut self.0 {
            block.lifted = true;
        }
    }

    /// Whether a train still stands in the armoured one's way: about where it
    /// comes from, or running toward there on its track.
    pub(super) fn blocked(&self) -> bool {
        self.0.as_ref().is_some_and(|block| {
            block.fled.iter().any(|train| {
                let ahead = (train.x - block.from) * block.way;
                train.side == block.side
                    && (ahead.abs() < CLEAR || (ahead > 0.0 && train.way != block.way))
            })
        })
    }

    fn covers(&self, line: &Arc<Line>) -> Option<&Block> {
        (self.0.as_ref()).filter(|block| block.route.place(line, 0.0).is_some())
    }

    fn fled(&self, line: &Arc<Line>, side: f32) -> Option<(&Block, &Fled)> {
        let block = self.0.as_ref()?;
        let fled = (block.fled.iter())
            .find(|train| train.side == side && Arc::ptr_eq(&train.line, line))?;
        Some((block, fled))
    }
}

impl Block {
    /// Sets a train in panic, that was at `along` on its line at `speed`.
    fn alarm(&mut self, line: &Arc<Line>, side: f32, along: f32, speed: f32) {
        let Some(x) = self.route.place(line, along) else {
            return;
        };
        // On the armoured train's own track it runs before it, if the line
        // goes on; every other runs from the station.
        let ahead = (x - self.from) * self.way > 0.0;
        let way = if side != self.side || !self.route.goes_on() {
            if x < 0.0 { -1.0 } else { 1.0 }
        } else if ahead {
            self.way
        } else {
            -self.way
        };
        self.fled.push(Fled {
            line: line.clone(),
            side,
            x,
            speed,
            way,
            blast: 0.3 + (x.abs() % 1.0) * 1.5,
        });
    }

    fn flee(&mut self, dt: f32, cues: &mut MessageWriter<SoundCue>) {
        let [back, front] = self.route.ends();
        for train in &mut self.fled {
            // It stops at the last station rather than run off the rails.
            let room = if train.way > 0.0 {
                front - HALT - train.x
            } else {
                train.x - back - HALT
            };
            let most = (2.0 * PANIC_PULL * room.max(0.0)).sqrt().min(PANIC);
            let pull = PANIC_PULL * 1.3 * dt;
            train.speed += (train.way * most - train.speed).clamp(-pull, pull);
            train.x += train.speed * dt;
            train.blast -= dt;
            if train.blast <= 0.0 && !self.lifted {
                train.blast = BLAST;
                cues.write(SoundCue::at(Sfx::TrainWhistle, self.route.at(train.x)).gain(0.7));
            }
        }
    }
}

impl TrainAssets {
    pub fn ready(&self) -> bool {
        self.models.iter().all(PropModels::ready)
    }
}

/// A train that goes when a race says so, once, from where it stands to
/// `end`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Special {
    pub go: bool,
    /// Where its middle is, in metres along the line.
    pub x: f32,
    pub(crate) speed: f32,
    /// Where it stops.
    pub(crate) end: f32,
    pub most: f32,
    pub pull: f32,
}

impl Special {
    /// An ordinary train from `x` to `end`.
    pub fn new(x: f32, end: f32) -> Self {
        Self {
            go: false,
            x,
            speed: 0.0,
            end,
            most: CRUISE,
            pull: PULL,
        }
    }

    /// Seconds it takes from standing here to standing at its end.
    pub fn trip(&self) -> f32 {
        let run = (self.end - self.x).abs();
        let peak = self.most.min((run * self.pull).sqrt()).max(0.1);
        run / peak + peak / self.pull
    }

    pub fn arrived(&self) -> bool {
        (self.end - self.x).abs() < ARRIVED
    }

    fn step(&mut self, dt: f32) {
        if !self.go {
            return;
        }
        let room = self.end - self.x;
        let most = (2.0 * self.pull * room.abs()).sqrt().min(self.most);
        self.speed += (most - self.speed).clamp(-self.pull * 1.5 * dt, self.pull * dt);
        self.x += room.signum() * (self.speed * dt).min(room.abs());
    }
}

/// The trains of a race: on its line only they run.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct Timetable {
    /// The line, by the middles of its stations.
    line: Option<[Vec3; 2]>,
    /// On its left track and its right.
    pub trains: [Option<Special>; 2],
}

impl Timetable {
    pub fn of(line: &Line, trains: [Option<Special>; 2]) -> Self {
        Self {
            line: Some(line.stops.map(|stop| stop.middle)),
            trains,
        }
    }

    /// Metres along `line` the middle of the train on track `side` is, if one
    /// runs there.
    fn along(&self, line: &Line, side: f32, clock: f64) -> Option<f32> {
        if self.line != Some(line.stops.map(|stop| stop.middle)) {
            return Some(along(line, side, clock));
        }
        self.trains[usize::from(side > 0.0)].map(|train| train.x)
    }
}

pub(super) fn clear_timetable(mut timetable: ResMut<Timetable>) {
    *timetable = default();
}

/// Whether a car at `at` is on top of the train on track `side` whose middle
/// is `x` metres along `line`.
pub(crate) fn on_roof(line: &Line, side: f32, x: f32, at: Vec3) -> bool {
    MAKE_UP.iter().any(|(offset, engine)| {
        let (middle, rotation) = pose(line, side, x + offset);
        let size = if *engine { ENGINE } else { COACH };
        let off = rotation.inverse() * (at - middle);
        let top = MIDDLE + size.y * 0.5;
        off.x.abs() < size.x * 0.5 + 0.4
            && off.z.abs() < size.z * 0.5 + 0.8
            && (top..top + 2.2).contains(&off.y)
    })
}

#[derive(Resource)]
pub(crate) struct TrainAssets {
    /// The coach's model and the engine's.
    models: [PropModels; 2],
    /// Boxes where there is none.
    plain: [(Handle<Mesh>, Handle<StandardMaterial>); 2],
}

pub(super) fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut plain = |size: Vec3, color| {
        let body = Mesh::from(Cuboid::from_size(size)).translated_by(Vec3::Y * MIDDLE);
        (meshes.add(body), materials.add(color))
    };
    commands.insert_resource(TrainAssets {
        models: ["train-coach", "train-engine"].map(|name| PropModels::load(Some(name), &server)),
        plain: [
            plain(COACH, Color::srgb(0.6, 0.55, 0.42)),
            plain(ENGINE, Color::srgb(0.13, 0.27, 0.2)),
        ],
    });
}

/// Seconds a train takes over `run` metres, from standing to standing.
fn trip(run: f32) -> f32 {
    let (peak, ramp) = pace(run);
    ramp + run / peak
}

/// The most speed it gets to on the way, and the seconds that takes.
fn pace(run: f32) -> (f32, f32) {
    let peak = CRUISE.min((run * PULL).sqrt()).max(0.1);
    (peak, peak / PULL)
}

/// Metres it has gone `time` seconds after it set off over `run` metres.
fn gone(run: f32, time: f32) -> f32 {
    let (peak, ramp) = pace(run);
    let left = trip(run) - time;
    if time < ramp {
        0.5 * PULL * time * time
    } else if left < ramp {
        run - 0.5 * PULL * left.max(0.0).powi(2)
    } else {
        peak * (time - ramp / 2.0)
    }
}

/// Metres along `line` the middle of the train on track `side` is.
fn along(line: &Line, side: f32, clock: f64) -> f32 {
    let run = (line.length() - 2.0 * HALT).max(0.0);
    let trip = trip(run);
    let round = f64::from(2.0 * (trip + DWELL));
    // Lines out of step with each other; the trains of one meet halfway.
    let late = f64::from(line.stops[0].middle.x.abs() % 200.0);
    let other = if side > 0.0 { round / 2.0 } else { 0.0 };
    let time = (clock + late + other).rem_euclid(round) as f32;
    let back = time - trip - DWELL;
    HALT + if time < trip {
        gone(run, time)
    } else if back < 0.0 {
        run
    } else if back < trip {
        run - gone(run, back)
    } else {
        0.0
    }
}

/// How uneven the track is: the rise and fall of its bed (m), the length of a
/// swell in it, and how far (radians) carriages lean over it. The swells stay
/// where they are, so they run down a passing train as a wave.
const RISE: f32 = 0.16;
const SWELL: f32 = 84.0;
/// A carriage rises as a whole, its front a little first: the share of the
/// swell under each bogie that it follows, rather than that under its middle.
const TILT: f32 = 0.35;
const LEAN: f32 = 0.014;
/// It is even at the platforms, and this far on as uneven as it gets.
const EVEN: f32 = 130.0;

/// How much higher the track is `along` metres down the line than it is drawn,
/// and how far it leans.
fn uneven(line: &Line, side: f32, along: f32) -> (f32, f32) {
    let from_stop = (along - HALT).min(line.length() - HALT - along) - NOSE;
    let share = (from_stop / EVEN).clamp(0.0, 1.0);
    if share <= 0.0 {
        return (0.0, 0.0);
    }
    let turn = std::f32::consts::TAU * along / tune("train-swell", SWELL) + side;
    // Swells of two lengths, which never quite repeat.
    let rise = 0.85 * turn.sin() + 0.15 * (turn * 1.87 + 1.3).sin();
    let lean = 0.6 * (turn * 0.71).sin() + 0.4 * (turn * 1.9 + 0.7).sin();
    (
        rise * share * tune("train-rise", RISE),
        lean * share * tune("train-lean", LEAN),
    )
}

/// Where a carriage stands with its middle `along` metres down the line, on
/// its two bogies.
pub(super) fn pose(line: &Line, side: f32, along: f32) -> (Vec3, Quat) {
    let (whole, lean) = uneven(line, side, along);
    let tilt = tune("train-tilt", TILT);
    let on_rails = |along: f32| {
        let way = line.at(along + 2.0) - line.at(along - 2.0);
        let right = way.cross(Vec3::Y).normalize_or_zero();
        let (rise, _) = uneven(line, side, along);
        line.at(along) + right * side * TRACK_SIDE + Vec3::Y * (HEAD + whole.lerp(rise, tilt))
    };
    let (back, front) = (on_rails(along - BOGIE), on_rails(along + BOGIE));
    let rotation = Transform::default()
        .looking_to(front - back, Vec3::Y)
        .rotation;
    let rotation = rotation * Quat::from_rotation_z(lean);
    (back.midpoint(front), rotation)
}

/// Moves the trains on: their speeds take them to where the clock says by
/// the end of the step, so what they hit is hit at that speed.
pub(super) fn run(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut clock: ResMut<Clock>,
    mut cleared: ResMut<Cleared>,
    mut timetable: ResMut<Timetable>,
    mut cues: MessageWriter<SoundCue>,
    mut carriages: Query<(
        &Carriage,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    clock.0 += f64::from(dt);
    for train in timetable.trains.iter_mut().flatten() {
        train.step(dt);
    }
    if let Some(block) = &mut cleared.0 {
        for (Carriage { line, side, .. }, ..) in &carriages {
            let known = (block.fled.iter())
                .any(|train| train.side == *side && Arc::ptr_eq(&train.line, line));
            if !known && !block.lifted {
                let now = along(line, *side, clock.0);
                let speed = (now - along(line, *side, clock.0 - 0.1)) / 0.1;
                block.alarm(line, *side, now, speed);
            }
        }
        block.flee(dt, &mut cues);
    }
    for (carriage, mut position, mut rotation, mut velocity, mut spin) in &mut carriages {
        let (at, turned) = match cleared.fled(&carriage.line, carriage.side) {
            Some((block, train)) => block.route.pose(train.side, train.x + carriage.offset),
            None => {
                let Some(middle) = timetable.along(&carriage.line, carriage.side, clock.0) else {
                    continue;
                };
                pose(&carriage.line, carriage.side, middle + carriage.offset)
            }
        };
        shove(
            (at, turned),
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}

/// Gives a body that is steered, not pushed, the speeds that take it to its
/// place within `dt` seconds.
pub(crate) fn shove(
    (at, turned): (Vec3, Quat),
    dt: f32,
    position: &mut Position,
    rotation: &mut Rotation,
    velocity: &mut LinearVelocity,
    spin: &mut AngularVelocity,
) {
    if position.distance(at) > ASTRAY {
        position.0 = at;
        rotation.0 = turned;
    }
    velocity.0 = (at - position.0) / dt;
    let turn = turned * rotation.0.inverse();
    // The short way round.
    let turn = if turn.w < 0.0 { -turn } else { turn };
    spin.0 = turn.to_scaled_axis() / dt;
}

/// Brings on the trains of the lines around as they come near, and takes
/// them away once far.
pub(super) fn stream(
    time: Res<Time<Real>>,
    mut wait: Local<f32>,
    (clock, timetable): (Res<Clock>, Res<Timetable>),
    mut cleared: ResMut<Cleared>,
    settings: Res<PlayerSettings>,
    mut assets: ResMut<TrainAssets>,
    (gltfs, gltf_meshes, server): (Res<Assets<Gltf>>, Res<Assets<GltfMesh>>, Res<AssetServer>),
    cars: Query<&Transform, With<Car>>,
    tracks: Query<&Track>,
    carriages: Query<(Entity, &Carriage)>,
    mut commands: Commands,
) {
    *wait -= time.delta_secs();
    let Ok(car) = cars.single() else {
        return;
    };
    if *wait > 0.0 {
        return;
    }
    *wait = 0.4;
    for models in &mut assets.models {
        if !models.ready() {
            models.resolve(&gltfs, &gltf_meshes, &server);
        }
    }
    if !assets.ready() {
        return;
    }
    let seen = visible_range(settings.graphics.view_chunks()).y;
    let away = |line: &Line, side: f32| {
        // Where none runs, it is out of sight.
        (timetable.along(line, side, clock.0)).map_or(f32::INFINITY, |along| {
            line.at(along).xz().distance(car.translation.xz())
        })
    };
    let key = |line: &Arc<Line>, side: f32| (Arc::as_ptr(line), side > 0.0);
    let mut running = HashMap::new();
    for (entity, carriage) in &carriages {
        let far = running
            .entry(key(&carriage.line, carriage.side))
            .or_insert_with(|| {
                let (line, side) = (&carriage.line, carriage.side);
                match cleared.fled(line, side) {
                    Some((block, train)) => {
                        let middle = block.route.at(train.x);
                        middle.xz().distance(car.translation.xz()) > seen
                    }
                    None => away(line, side) > seen + GONE,
                }
            });
        if *far {
            commands.entity(entity).despawn();
        }
    }
    if let Some(block) = &mut cleared.0 {
        // Those gone from sight are gone.
        block
            .fled
            .retain(|train| !(running.get(&key(&train.line, train.side))).is_some_and(|far| *far));
    }
    let mut held = cleared
        .0
        .as_ref()
        .is_some_and(|block| !block.fled.is_empty());
    for Track(line) in &tracks {
        for side in [-1.0, 1.0] {
            let key = key(line, side);
            let off = away(line, side);
            if running.contains_key(&key) || off > seen + NEAR {
                continue;
            }
            if let Some(block) = cleared.covers(line)
                && (!block.lifted || off < seen)
            {
                held = true;
                continue;
            }
            running.insert(key, false);
            for (offset, engine) in MAKE_UP {
                let carriage = Carriage {
                    line: line.clone(),
                    side,
                    offset,
                    engine,
                };
                let Some(middle) = timetable.along(line, side, clock.0) else {
                    continue;
                };
                spawn(&mut commands, &assets, carriage, middle);
            }
        }
    }
    if !held && cleared.0.as_ref().is_some_and(|block| block.lifted) {
        cleared.0 = None;
    }
}

fn spawn(commands: &mut Commands, assets: &TrainAssets, carriage: Carriage, middle: f32) {
    let engine = carriage.engine;
    let (at, rotation) = pose(&carriage.line, carriage.side, middle + carriage.offset);
    let body = body(commands, assets, engine, at, rotation);
    commands
        .entity(body)
        .insert((carriage, RigidBody::Kinematic, TransformInterpolation));
}

/// A coach that belongs to no train and does not move.
pub(crate) fn stand(
    commands: &mut Commands,
    assets: &TrainAssets,
    at: Vec3,
    rotation: Quat,
) -> Entity {
    let coach = body(commands, assets, false, at, rotation);
    commands.entity(coach).insert(RigidBody::Static);
    coach
}

fn body(
    commands: &mut Commands,
    assets: &TrainAssets,
    engine: bool,
    at: Vec3,
    rotation: Quat,
) -> Entity {
    let size = if engine { ENGINE } else { COACH };
    let root = commands
        .spawn((
            Name::new(if engine { "Engine" } else { "Coach" }),
            Transform::from_translation(at).with_rotation(rotation),
            Visibility::default(),
            Collider::compound(vec![(
                Vec3::Y * MIDDLE,
                Quat::IDENTITY,
                Collider::cuboid(size.x, size.y, size.z),
            )]),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    let index = usize::from(engine);
    if let Some(look) = assets.models[index].variants.first() {
        for (mesh, material, at) in look {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                *at,
                DistanceFade,
                ChildOf(root),
            ));
        }
    } else {
        let (mesh, material) = assets.plain[index].clone();
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::default(),
            DistanceFade,
            ChildOf(root),
        ));
    }
    root
}
