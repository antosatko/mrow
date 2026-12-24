//! Trains: two to a line, one on each track, going back and forth between
//! its stations with a stop in each. Where a train is depends only on the
//! clock, so one out of sight costs nothing and is where it should be when
//! it comes into view.

use std::{collections::HashMap, sync::Arc};

use avian3d::prelude::*;
use bevy::{
    gltf::{Gltf, GltfMesh},
    prelude::*,
};
use mrow_core::state::AppState;

use super::{Track, track::HEAD};
use crate::{
    car::Car,
    settings::PlayerSettings,
    terrain::{DistanceFade, Line, PropModels, TRACK_SIDE, visible_range},
};

/// Top speed (m/s), and how fast a train reaches it and brakes from it.
const CRUISE: f32 = 30.0;
const PULL: f32 = 0.7;
/// Seconds it stands in a station.
const DWELL: f32 = 25.0;
/// Where the middle of a standing train is from that of the station, on its
/// own line's half: the next line's train stands on the other.
const HALT: f32 = 42.0;
/// The carriages, by how far their middle is from the train's, and whether
/// they are engines.
const MAKE_UP: [(f32, bool); 4] = [(-29.6, true), (-10.25, false), (10.25, false), (29.6, true)];
/// From a carriage's middle to the middle of each bogie, and its body.
const BOGIE: f32 = 6.0;
const ENGINE: Vec3 = Vec3::new(2.86, 3.3, 17.6);
const COACH: Vec3 = Vec3::new(2.86, 3.3, 19.6);
/// Height of the middle of the body over the rails.
const MIDDLE: f32 = 2.15;
/// How much farther than the land is drawn trains run, and are taken away.
const NEAR: f32 = 80.0;
const GONE: f32 = 200.0;
/// A carriage farther than this from its place is put there at once.
const ASTRAY: f32 = 5.0;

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

impl Carriage {
    /// Whether it runs on this track of one of `lines`.
    pub(super) fn runs_on(&self, lines: &[Arc<Line>; 2], side: f32) -> bool {
        self.side == side && lines.iter().any(|line| Arc::ptr_eq(line, &self.line))
    }
}

/// The track kept free for the armoured train: trains out of
/// sight are taken off it, and none comes on until the player cannot see it do so.
#[derive(Resource, Default)]
pub(super) struct Cleared(Option<Block>);

struct Block {
    lines: [Arc<Line>; 2],
    side: f32,
    lifted: bool,
}

impl Cleared {
    pub(super) fn track(lines: [Arc<Line>; 2], side: f32) -> Self {
        Self(Some(Block {
            lines,
            side,
            lifted: false,
        }))
    }

    pub(super) fn lift(&mut self) {
        if let Some(block) = &mut self.0 {
            block.lifted = true;
        }
    }

    fn covers(&self, line: &Arc<Line>, side: f32) -> Option<&Block> {
        (self.0.as_ref())
            .filter(|block| block.side == side)
            .filter(|block| block.lines.iter().any(|other| Arc::ptr_eq(other, line)))
    }
}

#[derive(Resource)]
pub(super) struct TrainAssets {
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

/// Where a carriage stands with its middle `along` metres down the line, on
/// its two bogies.
pub(super) fn pose(line: &Line, side: f32, along: f32) -> (Vec3, Quat) {
    let on_rails = |along: f32| {
        let way = line.at(along + 2.0) - line.at(along - 2.0);
        let right = way.cross(Vec3::Y).normalize_or_zero();
        line.at(along) + right * side * TRACK_SIDE + Vec3::Y * HEAD
    };
    let (back, front) = (on_rails(along - BOGIE), on_rails(along + BOGIE));
    let rotation = Transform::default()
        .looking_to(front - back, Vec3::Y)
        .rotation;
    (back.midpoint(front), rotation)
}

/// Moves the trains on: their speeds take them to where the clock says by
/// the end of the step, so what they hit is hit at that speed.
pub(super) fn run(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut clock: ResMut<Clock>,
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
    for (carriage, mut position, mut rotation, mut velocity, mut spin) in &mut carriages {
        let middle = along(&carriage.line, carriage.side, clock.0);
        let (at, turned) = pose(&carriage.line, carriage.side, middle + carriage.offset);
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
    clock: Res<Clock>,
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
    if !assets.models.iter().all(PropModels::ready) {
        return;
    }
    let seen = visible_range(settings.graphics.view_chunks()).y;
    let away = |line: &Line, side: f32| {
        let middle = line.at(along(line, side, clock.0));
        middle.xz().distance(car.translation.xz())
    };
    let key = |line: &Arc<Line>, side: f32| (Arc::as_ptr(line), side > 0.0);
    let mut running = HashMap::new();
    for (entity, carriage) in &carriages {
        let far = running
            .entry(key(&carriage.line, carriage.side))
            .or_insert_with(|| {
                let (line, side) = (&carriage.line, carriage.side);
                let off = away(line, side);
                let banned = cleared
                    .covers(line, side)
                    .is_some_and(|block| !block.lifted && off > seen);
                banned || off > seen + GONE
            });
        if *far {
            commands.entity(entity).despawn();
        }
    }
    let mut held = false;
    for Track(line) in &tracks {
        for side in [-1.0, 1.0] {
            let key = key(line, side);
            let off = away(line, side);
            if running.contains_key(&key) || off > seen + NEAR {
                continue;
            }
            if let Some(block) = cleared.covers(line, side)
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
                spawn(&mut commands, &assets, carriage, clock.0);
            }
        }
    }
    if !held && cleared.0.as_ref().is_some_and(|block| block.lifted) {
        cleared.0 = None;
    }
}

fn spawn(commands: &mut Commands, assets: &TrainAssets, carriage: Carriage, clock: f64) {
    let engine = carriage.engine;
    let middle = along(&carriage.line, carriage.side, clock);
    let (at, rotation) = pose(&carriage.line, carriage.side, middle + carriage.offset);
    let size = if engine { ENGINE } else { COACH };
    let root = commands
        .spawn((
            Name::new(if engine { "Engine" } else { "Coach" }),
            carriage,
            Transform::from_translation(at).with_rotation(rotation),
            Visibility::default(),
            RigidBody::Kinematic,
            Collider::compound(vec![(
                Vec3::Y * MIDDLE,
                Quat::IDENTITY,
                Collider::cuboid(size.x, size.y, size.z),
            )]),
            TransformInterpolation,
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
}
