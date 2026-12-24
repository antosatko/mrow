//! The Legion's armoured train. Shooting out the clock of a station with a
//! line on to both sides calls it up: it comes in off one line, creeps past
//! the platforms with every gun on the player (`armoured/guns.rs`) and leaves
//! by the other. Its wagons are broken one by one; without its engine it
//! stands still. The other trains keep off its track meanwhile
//! (`trains::Cleared`).

mod guns;

use std::{f32::consts::PI, sync::Arc};

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};
use mrow_core::state::AppState;

use super::{
    Carriage,
    trains::{self, Cleared, pose},
};
use crate::{
    GameplaySet,
    audio::{Drone, Movement, Score, Sfx, SoundCue},
    bosses::{Boss, BossFight, Plated, PlatedDamage},
    camera::CameraShake,
    car::Car,
    mode::with_enemies,
    notifications::GameNotice,
    particles::{self, Burst as _, Particles},
    places::ClockBroken,
    shops::Scrap,
    terrain::{Line, RailStop, Terrain},
    weapons::{Armory, ShotRng, Upgrade, WeaponAssets, explosion},
};

/// Seconds from the alarm to the train at the least.
const WARNING: f32 = 9.0;
/// How far before the station it starts, and how far past it is gone (m).
const REACH: f32 = 430.0;
/// How near the station, on its track, no other train may be when it comes.
const ROOM: f32 = 560.0;
/// Its speed on the way, and past the station (m/s); and how far to each side
/// of the station's middle it creeps.
const FAST: f32 = 17.0;
const SLOW: f32 = 3.0;
const CREEP: f32 = 105.0;
/// How it picks up speed and brakes (m/s²).
const PULL: f32 = 0.9;
/// Farther than this from it the player has got away (m).
const LEASH: f32 = 480.0;
/// How much more a hit on the engine does while its vents stand open.
const BARED: f32 = 2.5;
/// Scrap for each wagon, and for the whole train.
const SCRAP: (u32, u32) = (25, 200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Flat,
    /// With the turret of a T-34, and of a KV-1.
    Turret,
    HeavyTurret,
    Engine,
    Assault,
}

impl Kind {
    const fn model(self) -> &'static str {
        match self {
            Self::Flat => "trains/armoured-flat-wagon.glb",
            Self::Turret => "trains/armoured-turret-car.glb",
            Self::HeavyTurret => "trains/armoured-turret-car-kv.glb",
            Self::Engine => "trains/armoured-engine.glb",
            Self::Assault => "trains/armoured-assault-car.glb",
        }
    }

    const fn health(self) -> f32 {
        match self {
            Self::Flat => 320.0,
            Self::Turret => 720.0,
            Self::HeavyTurret => 880.0,
            Self::Engine => 1_250.0,
            Self::Assault => 700.0,
        }
    }

    /// Its body, standing on the rails.
    const fn size(self) -> Vec3 {
        match self {
            Self::Flat => Vec3::new(2.9, 1.9, 8.4),
            Self::Turret | Self::HeavyTurret => Vec3::new(2.9, 3.4, 14.0),
            Self::Engine => Vec3::new(3.0, 3.8, 16.2),
            Self::Assault => Vec3::new(2.9, 3.4, 14.0),
        }
    }
}

/// The wagons: how far ahead of the train's middle each is, and whether it is
/// turned to look back.
const MAKE_UP: [(Kind, f32, bool); 6] = [
    (Kind::Flat, 33.75, false),
    (Kind::Turret, 22.4, false),
    (Kind::Engine, 7.1, false),
    (Kind::Assault, -8.2, false),
    (Kind::HeavyTurret, -22.4, true),
    (Kind::Flat, -33.75, true),
];

/// One of them.
#[derive(Component)]
struct Wagon {
    kind: Kind,
    index: usize,
    ahead: f32,
    turned: bool,
    broken: bool,
    /// Seconds until the next puff of smoke.
    smoke: f32,
}

#[derive(Resource, Default)]
struct Raid(Option<Run>);

/// A train on its way.
struct Run {
    stop: RailStop,
    /// The line that ends at the station, and the one on from it.
    lines: [Arc<Line>; 2],
    side: f32,
    /// 1 if it goes the way the lines do, or -1.
    way: f32,
    stage: Stage,
    /// Seconds since the alarm.
    clock: f32,
    /// Metres its middle is past the station's, and its speed.
    past: f32,
    speed: f32,
    braked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Called,
    Running,
    /// It is broken, all of it.
    Won,
}

impl Run {
    /// Where a wagon that far ahead of the middle stands.
    fn pose(&self, wagon: &Wagon) -> (Vec3, Quat) {
        let along = (self.past + wagon.ahead) * self.way;
        let (at, rotation) = if along < 0.0 {
            pose(&self.lines[0], self.side, self.lines[0].length() + along)
        } else {
            pose(&self.lines[1], self.side, along)
        };
        let back = (self.way < 0.0) != wagon.turned;
        let turn = if back { PI } else { 0.0 };
        (at, rotation * Quat::from_rotation_y(turn))
    }

    fn middle(&self) -> Vec3 {
        let along = self.past * self.way;
        if along < 0.0 {
            self.lines[0].at(self.lines[0].length() + along)
        } else {
            self.lines[1].at(along)
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Raid>()
        .add_systems(OnEnter(AppState::InGame), |mut raid: ResMut<Raid>| {
            raid.0 = None;
        })
        .add_systems(
            Update,
            (
                call,
                conduct,
                hurt,
                burn,
                guns::aim,
                guns::shoot,
                guns::flap,
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(|time: Res<Time<Physics>>| !time.is_paused())
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(FixedUpdate, run.run_if(in_state(AppState::InGame)));
}

/// Raises the alarm when a clock breaks where a line goes on to both sides.
fn call(
    mut broken: MessageReader<ClockBroken>,
    mut raid: ResMut<Raid>,
    mut cleared: ResMut<Cleared>,
    terrain: Res<Terrain>,
    carriages: Query<&Carriage>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
) {
    for ClockBroken(stop) in broken.read() {
        if raid.0.is_some() {
            continue;
        }
        let at = stop.middle.xz();
        let lines = terrain.height.railways.lines_near(at, at, &terrain.height);
        let with = |end: usize| lines.iter().find(|line| line.stops[end] == *stop).cloned();
        let (Some(into), Some(on)) = (with(1), with(0)) else {
            info!("No line on to both sides of {at}: no train");
            continue;
        };
        let lines = [into, on];
        // The track with fewer trains about.
        let busy = |side: f32| {
            (carriages.iter())
                .filter(|carriage| carriage.runs_on(&lines, side))
                .count()
        };
        let side = if busy(1.0) <= busy(-1.0) { 1.0 } else { -1.0 };
        let way = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        *cleared = Cleared::track(lines.clone(), side);
        notices.write(GameNotice::Alarm);
        info!("An armoured train is called to {at}");
        raid.0 = Some(Run {
            stop: *stop,
            lines,
            side,
            way,
            stage: Stage::Called,
            clock: 0.0,
            past: -REACH,
            speed: FAST,
            braked: false,
        });
    }
}

/// Brings the train on, says when it brakes, and when it is over.
#[allow(clippy::too_many_arguments)]
fn conduct(
    time: Res<Time>,
    mut raid: ResMut<Raid>,
    mut cleared: ResMut<Cleared>,
    mut score: ResMut<Score>,
    mut boss: ResMut<BossFight>,
    server: Res<AssetServer>,
    cars: Query<&Transform, With<Car>>,
    carriages: Query<(&Carriage, &GlobalTransform)>,
    wagons: Query<(Entity, &Wagon, Option<&Plated>)>,
    mut armory: ResMut<Armory>,
    mut scrap: ResMut<Scrap>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let (Some(run), Ok(car)) = (raid.0.as_mut(), cars.single()) else {
        return;
    };
    let before = run.clock;
    run.clock += time.delta_secs();
    let away = run.middle().distance(car.translation);
    let mut over = false;
    match run.stage {
        Stage::Called => {
            if (before..run.clock).contains(&3.0) {
                let far = run.middle();
                cues.write(SoundCue::at(Sfx::TrainWhistle, far).gain(1.0));
            }
            over = run.stop.middle.distance(car.translation) > LEASH;
            let taken = carriages.iter().any(|(carriage, at)| {
                carriage.runs_on(&run.lines, run.side)
                    && at.translation().distance(run.stop.middle) < ROOM
            });
            if !over && !taken && run.clock > WARNING {
                run.stage = Stage::Running;
                score.0 = Movement::Legion;
                for (index, (kind, ahead, turned)) in MAKE_UP.into_iter().enumerate() {
                    let wagon = Wagon {
                        kind,
                        index,
                        ahead,
                        turned,
                        broken: false,
                        smoke: 0.0,
                    };
                    spawn(&mut commands, &server, run, wagon);
                }
                cues.write(SoundCue::at(Sfx::TrainWhistle, run.middle()));
            }
        }
        Stage::Running if !wagons.is_empty() => {
            let left: f32 = wagons
                .iter()
                .filter_map(|(.., hull)| Some(hull?.health))
                .sum();
            let whole: f32 = MAKE_UP.iter().map(|(kind, ..)| kind.health()).sum();
            boss.0 = Some((Boss::Legion, left / whole));
            if !run.braked && run.past > -CREEP - 110.0 {
                run.braked = true;
                cues.write(SoundCue::at(Sfx::TrainBrake, run.middle()));
            }
            if wagons.iter().all(|(_, wagon, _)| wagon.broken) {
                run.stage = Stage::Won;
                score.0 = Movement::Calm;
                boss.0 = None;
                cues.write(SoundCue::flat(Sfx::ScoreWon));
                scrap.0 += SCRAP.1;
                notices.write(GameNotice::Salvaged { scrap: SCRAP.1 });
                for _ in 0..2 {
                    let found = Upgrade::drawn((rng.next() * 1.0e6) as u32);
                    armory.stash.push(found);
                    notices.write(GameNotice::Found(found));
                }
                info!("The armoured train is broken");
            }
            over = run.past > REACH || away > LEASH;
        }
        Stage::Running => {}
        Stage::Won => over = away > LEASH,
    }
    if over {
        if run.stage != Stage::Won {
            score.0 = Movement::Calm;
            boss.0 = None;
        }
        for (wagon, ..) in &wagons {
            commands.entity(wagon).despawn();
        }
        cleared.lift();
        raid.0 = None;
    }
}

fn spawn(commands: &mut Commands, server: &AssetServer, run: &Run, wagon: Wagon) {
    let kind = wagon.kind;
    let (at, rotation) = run.pose(&wagon);
    let size = kind.size();
    let scene = GltfAssetLabel::Scene(0).from_asset(kind.model());
    let mut root = commands.spawn((
        Name::new("Armoured wagon"),
        wagon,
        Plated {
            health: kind.health(),
        },
        Transform::from_translation(at).with_rotation(rotation),
        Visibility::default(),
        RigidBody::Kinematic,
        Collider::compound(vec![(
            Vec3::Y * (size.y / 2.0 + 0.1),
            Quat::IDENTITY,
            Collider::cuboid(size.x, size.y, size.z),
        )]),
        TransformInterpolation,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
    if kind == Kind::Engine {
        root.insert(Drone {
            sfx: Sfx::EngineSteam,
            reach: 45.0,
            speed: 1.0,
            level: 1.0,
        });
    }
    root.with_children(|root| {
        root.spawn((
            guns::Look,
            WorldAssetRoot(server.load(scene)),
            Transform::default(),
        ))
        .observe(guns::fit);
    });
}

/// Takes the train on: fast, then creeping past the station while it can.
fn run(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut raid: ResMut<Raid>,
    mut wagons: Query<(
        &Wagon,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    let dt = time.delta_secs();
    let Some(run) = raid.0.as_mut().filter(|run| run.stage != Stage::Called) else {
        return;
    };
    if dt <= 0.0 || physics.is_paused() || wagons.is_empty() {
        return;
    }
    let drawn = (wagons.iter()).any(|(wagon, ..)| wagon.kind == Kind::Engine && !wagon.broken);
    let wanted = if !drawn {
        0.0
    } else if run.past < CREEP {
        // Braking so that it creeps by the time it is there.
        let ahead = (-CREEP - run.past).max(0.0);
        (SLOW * SLOW + 2.0 * PULL * ahead).sqrt().min(FAST)
    } else {
        FAST
    };
    run.speed += (wanted - run.speed).clamp(-1.6 * PULL * dt, PULL * dt);
    run.past += run.speed * dt;
    for (wagon, mut position, mut rotation, mut velocity, mut spin) in &mut wagons {
        let to = run.pose(wagon);
        trains::shove(
            to,
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}

/// Takes weapon damage off the wagons, and breaks them.
#[allow(clippy::too_many_arguments)]
fn hurt(
    mut damage: MessageReader<PlatedDamage>,
    mut wagons: Query<(&mut Wagon, &mut Plated, &GlobalTransform)>,
    vents: Query<&guns::Flap>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut scrap: ResMut<Scrap>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    for hit in damage.read() {
        let Ok((mut wagon, mut hull, place)) = wagons.get_mut(hit.body) else {
            continue;
        };
        if wagon.broken {
            continue;
        }
        let bared = wagon.kind == Kind::Engine && vents.iter().any(guns::Flap::bares);
        hull.health -= hit.amount * if bared { BARED } else { 1.0 };
        if hull.health > 0.0 {
            continue;
        }
        wagon.broken = true;
        scrap.0 += SCRAP.0;
        shake.add(0.5);
        let at = place.translation();
        cues.write(SoundCue::at(Sfx::TrainBlown, at));
        let long = wagon.kind.size().z;
        for along in [-0.3, 0.25] {
            let at = place.transform_point(Vec3::new(0.0, 2.2, long * along));
            explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 4.5);
        }
        commands.entity(hit.body).remove::<(Plated, Drone)>();
    }
}

/// Smoke from the engine, and fire on what is broken.
fn burn(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut wagons: Query<(
        &mut Wagon,
        Option<&Plated>,
        &GlobalTransform,
        &LinearVelocity,
    )>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (mut wagon, hull, place, velocity) in &mut wagons {
        let left = hull.map_or(0.0, |hull| hull.health / wagon.kind.health());
        if wagon.kind == Kind::Engine && !wagon.broken {
            let chimney = place.transform_point(Vec3::new(0.0, 4.2, -5.6));
            particles::failing_engine(&mut particles, chimney, velocity.0, 0.8, dt);
        }
        wagon.smoke -= dt;
        if left > 0.45 || wagon.smoke > 0.0 {
            continue;
        }
        wagon.smoke = 0.14;
        let long = wagon.kind.size().z;
        let spots: &[f32] = if wagon.broken { &[-0.28, 0.22] } else { &[0.1] };
        for along in spots {
            let at = place.transform_point(Vec3::new(0.0, wagon.kind.size().y, long * along));
            commands.burst(move |p| particles::flames(p, at, 1.3));
        }
    }
}
